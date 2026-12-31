//! Componenti e risorse grafiche di OneEngine: `Camera`, `Projection`, luci dinamiche, ombre CSM,
//! nebbia atmosferica, post-processing HDR (`AgX`, `Bloom`, `GTAO`, `SMAA`, `CAS`), erba GPU e screenshot.

use crate::asset::Handle;
use crate::color::{ClearColorConfig, Color};
use crate::ecs::storage::Entity;
use crate::ecs::{Component, On, Resource, World};
use crate::image::Image;
use crate::math::{Dir3, Mat4, Quat, UVec2, Vec2, Vec3, Vec4};
use crate::physics::Ray3d;
use crate::transform::{
    GlobalTransform, InheritedVisibility, Transform, ViewVisibility, Visibility,
};
use std::ops::Deref;
use std::path::PathBuf;

fn ensure_spatial_and_vis(world: &mut World, entity: Entity) {
    if !world.contains_component::<Transform>(entity) {
        world.insert_component(entity, Transform::IDENTITY);
    }
    if !world.contains_component::<GlobalTransform>(entity) {
        world.insert_component(entity, GlobalTransform::IDENTITY);
    }
    if !world.contains_component::<Visibility>(entity) {
        world.insert_component(entity, Visibility::Inherited);
    }
    if !world.contains_component::<InheritedVisibility>(entity) {
        world.insert_component(entity, InheritedVisibility(true));
    }
    if !world.contains_component::<ViewVisibility>(entity) {
        world.insert_component(entity, ViewVisibility(true));
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Camera3d;
impl Component for Camera3d {
    fn on_insert(world: &mut World, entity: Entity) {
        ensure_spatial_and_vis(world, entity);
        if !world.contains_component::<Camera>(entity) {
            world.insert_component(entity, Camera::default());
        }
        if !world.contains_component::<Projection>(entity) {
            world.insert_component(entity, Projection::default_3d());
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Camera2d;
impl Component for Camera2d {
    fn on_insert(world: &mut World, entity: Entity) {
        ensure_spatial_and_vis(world, entity);
        if !world.contains_component::<Camera>(entity) {
            world.insert_component(entity, Camera::default());
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Msaa {
    Off,
    Sample2,
    #[default]
    Sample4,
    Sample8,
}
impl Component for Msaa {}

#[derive(Clone, Copy, Debug, Default)]
pub struct Hdr;
impl Component for Hdr {}

#[derive(Clone, Copy, Debug, Default)]
pub struct ShadowLodOrigin;
impl Component for ShadowLodOrigin {}

/// Marca un'entità (o la radice di una gerarchia come un personaggio al chiuso) come riparata dalle
/// intemperie: nessuna bagnatura, pozzanghera o goccia di pioggia viene applicata alle sue mesh.
#[derive(Clone, Copy, Debug, Default)]
pub struct Sheltered;
impl Component for Sheltered {}

#[derive(Clone, Debug)]
pub struct ImageRenderTarget {
    pub handle: Handle<Image>,
    pub scale_factor: f32,
}

impl From<Handle<Image>> for ImageRenderTarget {
    fn from(handle: Handle<Image>) -> Self {
        Self {
            handle,
            scale_factor: 1.0,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub enum RenderTarget {
    #[default]
    Window,
    Image(ImageRenderTarget),
}
impl Component for RenderTarget {}

impl RenderTarget {
    pub fn as_image(&self) -> Option<&Handle<Image>> {
        match self {
            Self::Image(irt) => Some(&irt.handle),
            Self::Window => None,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Camera {
    pub order: isize,
    pub is_active: bool,
    pub clear_color: ClearColorConfig,
    pub target: RenderTarget,
    pub hdr: bool,
    pub(crate) logical_size: Vec2,
    pub(crate) physical_size: UVec2,
    pub(crate) proj_matrix: Mat4,
}

impl Component for Camera {
    fn on_insert(world: &mut World, entity: Entity) {
        ensure_spatial_and_vis(world, entity);
        if !world.contains_component::<Projection>(entity) {
            world.insert_component(entity, Projection::default_3d());
        }
    }
}

impl Default for Camera {
    fn default() -> Self {
        let aspect = 1280.0 / 720.0;
        Self {
            order: 0,
            is_active: true,
            clear_color: ClearColorConfig::Default,
            target: RenderTarget::Window,
            hdr: true,
            logical_size: Vec2::new(1280.0, 720.0),
            physical_size: UVec2::new(1280, 720),
            proj_matrix: glam::camera::rh::proj::directx::perspective(
                std::f32::consts::FRAC_PI_4,
                aspect,
                0.1,
                2000.0,
            ),
        }
    }
}

impl Camera {
    #[inline]
    pub fn logical_viewport_size(&self) -> Option<Vec2> {
        Some(self.logical_size)
    }

    #[inline]
    pub fn physical_viewport_size(&self) -> Option<UVec2> {
        Some(self.physical_size)
    }

    #[inline]
    pub fn logical_target_size(&self) -> Option<Vec2> {
        Some(self.logical_size)
    }

    #[inline]
    pub fn physical_target_size(&self) -> Option<UVec2> {
        Some(self.physical_size)
    }

    /// Proietta un punto 3D nello spazio mondo in pixel logici della finestra (`(0,0)` in alto a sinistra).
    #[allow(clippy::result_unit_err)]
    pub fn world_to_viewport(
        &self,
        camera_transform: &GlobalTransform,
        world_position: Vec3,
    ) -> Result<Vec2, ()> {
        let view = camera_transform.to_matrix().inverse();
        let clip = self.proj_matrix * (view * world_position.extend(1.0));
        if clip.w <= 1e-5 {
            return Err(());
        }
        let ndc = clip.truncate() / clip.w;
        if ndc.z < 0.0 || ndc.z > 1.0 || !ndc.is_finite() {
            return Err(());
        }
        let x = (ndc.x * 0.5 + 0.5) * self.logical_size.x;
        let y = (0.5 - ndc.y * 0.5) * self.logical_size.y;
        Ok(Vec2::new(x, y))
    }

    /// Costruisce un raggio 3D nel mondo a partire da coordinate logiche `(x, y)` della finestra.
    #[allow(clippy::result_unit_err)]
    pub fn viewport_to_world(
        &self,
        camera_transform: &GlobalTransform,
        viewport_position: Vec2,
    ) -> Result<Ray3d, ()> {
        if self.logical_size.x <= 1.0 || self.logical_size.y <= 1.0 {
            return Err(());
        }
        let ndc_x = (viewport_position.x / self.logical_size.x) * 2.0 - 1.0;
        let ndc_y = 1.0 - (viewport_position.y / self.logical_size.y) * 2.0;

        let inv_view_proj = camera_transform.to_matrix() * self.proj_matrix.inverse();
        let near4 = inv_view_proj * Vec4::new(ndc_x, ndc_y, 0.0, 1.0);
        let far4 = inv_view_proj * Vec4::new(ndc_x, ndc_y, 1.0, 1.0);
        if near4.w.abs() < 1e-6 || far4.w.abs() < 1e-6 {
            return Err(());
        }
        let near = near4.truncate() / near4.w;
        let far = far4.truncate() / far4.w;
        let dir = Dir3::new(far - near).map_err(|_| ())?;
        Ok(Ray3d::new(near, dir))
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum ScalingMode {
    #[default]
    WindowSize,
    FixedVertical {
        viewport_height: f32,
    },
    FixedHorizontal {
        viewport_width: f32,
    },
    Fixed {
        width: f32,
        height: f32,
    },
}

#[derive(Clone, Copy, Debug)]
pub struct PerspectiveProjection {
    pub fov: f32,
    pub aspect_ratio: f32,
    pub near: f32,
    pub far: f32,
}

impl Default for PerspectiveProjection {
    fn default() -> Self {
        Self {
            fov: std::f32::consts::FRAC_PI_4,
            aspect_ratio: 16.0 / 9.0,
            near: 0.1,
            far: 30000.0,
        }
    }
}

impl PerspectiveProjection {
    pub fn compute_matrix(&self, width: f32, height: f32) -> Mat4 {
        let aspect = (width / height.max(1.0)).max(0.05);
        glam::camera::rh::proj::directx::perspective(
            self.fov,
            aspect,
            self.near.max(0.02),
            self.far.max(10.0),
        )
    }
}

#[derive(Clone, Copy, Debug)]
pub struct OrthographicProjection {
    pub near: f32,
    pub far: f32,
    pub viewport_origin: Vec2,
    pub scaling_mode: ScalingMode,
    pub scale: f32,
    pub area_half: Vec2,
}

impl Default for OrthographicProjection {
    fn default() -> Self {
        Self::default_3d()
    }
}

impl OrthographicProjection {
    pub fn default_3d() -> Self {
        Self {
            near: -1000.0,
            far: 2000.0,
            viewport_origin: Vec2::splat(0.5),
            scaling_mode: ScalingMode::FixedVertical {
                viewport_height: 100.0,
            },
            scale: 1.0,
            area_half: Vec2::splat(50.0),
        }
    }

    pub fn compute_matrix(&self, width: f32, height: f32) -> Mat4 {
        let aspect = (width / height.max(1.0)).max(0.05);
        let (w, h) = match self.scaling_mode {
            ScalingMode::WindowSize => (width, height),
            ScalingMode::FixedVertical { viewport_height } => {
                (viewport_height * aspect, viewport_height)
            }
            ScalingMode::FixedHorizontal { viewport_width } => {
                (viewport_width, viewport_width / aspect)
            }
            ScalingMode::Fixed { width, height } => (width, height),
        };
        let hw = (w * 0.5 * self.scale).max(0.1);
        let hh = (h * 0.5 * self.scale).max(0.1);
        glam::camera::rh::proj::directx::orthographic(-hw, hw, -hh, hh, self.near, self.far)
    }
}

#[derive(Clone, Copy, Debug)]
pub enum Projection {
    Perspective(PerspectiveProjection),
    Orthographic(OrthographicProjection),
}

impl Component for Projection {}

impl Default for Projection {
    fn default() -> Self {
        Self::default_3d()
    }
}

impl Projection {
    pub fn default_3d() -> Self {
        Self::Perspective(PerspectiveProjection::default())
    }

    pub fn compute_matrix(&self, width: f32, height: f32) -> Mat4 {
        match self {
            Self::Perspective(p) => p.compute_matrix(width, height),
            Self::Orthographic(o) => o.compute_matrix(width, height),
        }
    }
}

// --- Luci, ombre e ambiente ---

#[derive(Clone, Copy, Debug, Default)]
pub struct NotShadowCaster;
impl Component for NotShadowCaster {}

#[derive(Clone, Copy, Debug, Default)]
pub struct NotShadowReceiver;
impl Component for NotShadowReceiver {}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ShadowFilteringMethod {
    Hardware2x2,
    #[default]
    Gaussian,
    Temporal,
}
impl Component for ShadowFilteringMethod {}

#[derive(Clone, Debug)]
pub struct DirectionalLight {
    pub color: Color,
    pub illuminance: f32,
    pub shadows_enabled: bool,
    pub shadow_maps_enabled: bool,
    pub contact_shadows_enabled: bool,
    pub shadow_depth_bias: f32,
    pub shadow_normal_bias: f32,
}

impl Component for DirectionalLight {
    fn on_insert(world: &mut World, entity: Entity) {
        ensure_spatial_and_vis(world, entity);
        if !world.contains_component::<CascadeShadowConfig>(entity) {
            world.insert_component(entity, CascadeShadowConfig::default());
        }
    }
}

impl Default for DirectionalLight {
    fn default() -> Self {
        Self {
            color: Color::WHITE,
            illuminance: 10_000.0,
            shadows_enabled: false,
            shadow_maps_enabled: false,
            contact_shadows_enabled: false,
            shadow_depth_bias: 0.02,
            shadow_normal_bias: 1.8,
        }
    }
}

#[derive(Clone, Debug)]
pub struct CascadeShadowConfig {
    pub bounds: Vec<f32>,
    pub overlap_proportion: f32,
    pub minimum_distance: f32,
}

impl Component for CascadeShadowConfig {}

impl Default for CascadeShadowConfig {
    fn default() -> Self {
        CascadeShadowConfigBuilder::default().build()
    }
}

#[derive(Clone, Copy, Debug)]
pub struct CascadeShadowConfigBuilder {
    pub num_cascades: usize,
    pub minimum_distance: f32,
    pub first_cascade_far_bound: f32,
    pub maximum_distance: f32,
    pub overlap_proportion: f32,
}

impl Default for CascadeShadowConfigBuilder {
    fn default() -> Self {
        Self {
            num_cascades: 4,
            minimum_distance: 0.35,
            first_cascade_far_bound: 10.0,
            maximum_distance: 160.0,
            overlap_proportion: 0.2,
        }
    }
}

impl CascadeShadowConfigBuilder {
    pub fn build(&self) -> CascadeShadowConfig {
        let n = self.num_cascades.clamp(1, 4);
        let first = self
            .first_cascade_far_bound
            .max(self.minimum_distance + 0.5);
        let max_d = self.maximum_distance.max(first + 1.0);
        let mut bounds = Vec::with_capacity(n);
        if n == 1 {
            bounds.push(max_d);
        } else {
            let ratio = (max_d / first).powf(1.0 / (n - 1) as f32);
            for i in 0..n {
                bounds.push(first * ratio.powi(i as i32));
            }
        }
        CascadeShadowConfig {
            bounds,
            overlap_proportion: self.overlap_proportion.clamp(0.0, 0.5),
            minimum_distance: self.minimum_distance.max(0.05),
        }
    }
}

impl From<CascadeShadowConfigBuilder> for CascadeShadowConfig {
    fn from(b: CascadeShadowConfigBuilder) -> Self {
        b.build()
    }
}

#[derive(Clone, Copy, Debug)]
pub struct DirectionalLightShadowMap {
    pub size: usize,
}
impl Resource for DirectionalLightShadowMap {}

impl Default for DirectionalLightShadowMap {
    fn default() -> Self {
        Self { size: 4096 }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct PointLightShadowMap {
    pub size: usize,
}
impl Resource for PointLightShadowMap {}

impl Default for PointLightShadowMap {
    fn default() -> Self {
        Self { size: 1024 }
    }
}

#[derive(Clone, Debug)]
pub struct PointLight {
    pub color: Color,
    pub intensity: f32,
    pub range: f32,
    pub radius: f32,
    pub shadows_enabled: bool,
    pub shadow_maps_enabled: bool,
    pub contact_shadows_enabled: bool,
    pub shadow_depth_bias: f32,
    pub shadow_normal_bias: f32,
}

impl Component for PointLight {
    fn on_insert(world: &mut World, entity: Entity) {
        ensure_spatial_and_vis(world, entity);
    }
}

impl Default for PointLight {
    fn default() -> Self {
        Self {
            color: Color::WHITE,
            intensity: 800.0,
            range: 20.0,
            radius: 0.0,
            shadows_enabled: false,
            shadow_maps_enabled: false,
            contact_shadows_enabled: false,
            shadow_depth_bias: 0.02,
            shadow_normal_bias: 0.6,
        }
    }
}

#[derive(Clone, Debug)]
pub struct SpotLight {
    pub color: Color,
    pub intensity: f32,
    pub range: f32,
    pub radius: f32,
    pub shadows_enabled: bool,
    pub shadow_maps_enabled: bool,
    pub shadow_depth_bias: f32,
    pub shadow_normal_bias: f32,
    pub outer_angle: f32,
    pub inner_angle: f32,
}

impl Component for SpotLight {
    fn on_insert(world: &mut World, entity: Entity) {
        ensure_spatial_and_vis(world, entity);
    }
}

impl Default for SpotLight {
    fn default() -> Self {
        Self {
            color: Color::WHITE,
            intensity: 1600.0,
            range: 20.0,
            radius: 0.0,
            shadows_enabled: false,
            shadow_maps_enabled: false,
            shadow_depth_bias: 0.02,
            shadow_normal_bias: 0.6,
            outer_angle: std::f32::consts::FRAC_PI_4,
            inner_angle: 0.0,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct GlobalAmbientLight {
    pub color: Color,
    pub brightness: f32,
    pub affects_lightmapped_meshes: bool,
}
impl Resource for GlobalAmbientLight {}

impl Default for GlobalAmbientLight {
    fn default() -> Self {
        Self {
            color: Color::WHITE,
            brightness: 80.0,
            affects_lightmapped_meshes: true,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Skybox {
    pub image: Option<Handle<Image>>,
    pub brightness: f32,
    pub rotation: Quat,
}
impl Component for Skybox {}

#[derive(Clone, Debug)]
pub struct EnvironmentMapLight {
    pub diffuse_map: Handle<Image>,
    pub specular_map: Handle<Image>,
    pub environment_map: Handle<Image>,
    pub intensity: f32,
    pub rotation: Quat,
    pub affects_lightmapped_mesh_diffuse: bool,
}
impl Component for EnvironmentMapLight {}

impl Default for EnvironmentMapLight {
    fn default() -> Self {
        Self {
            diffuse_map: Handle::default(),
            specular_map: Handle::default(),
            environment_map: Handle::default(),
            intensity: 300.0,
            rotation: Quat::IDENTITY,
            affects_lightmapped_mesh_diffuse: true,
        }
    }
}

#[derive(Clone, Debug)]
pub struct GeneratedEnvironmentMapLight {
    pub environment_map: Handle<Image>,
    pub intensity: f32,
    pub rotation: Quat,
    pub affects_lightmapped_mesh_diffuse: bool,
}
impl Component for GeneratedEnvironmentMapLight {}

impl Default for GeneratedEnvironmentMapLight {
    fn default() -> Self {
        Self {
            environment_map: Handle::default(),
            intensity: 300.0,
            rotation: Quat::IDENTITY,
            affects_lightmapped_mesh_diffuse: true,
        }
    }
}

// --- Nebbia atmosferica ---

#[derive(Clone, Copy, Debug)]
pub enum FogFalloff {
    Linear { start: f32, end: f32 },
    Exponential { density: f32 },
    ExponentialSquared { density: f32 },
}

impl Default for FogFalloff {
    fn default() -> Self {
        Self::Exponential { density: 0.0015 }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct DistanceFog {
    pub color: Color,
    pub directional_light_color: Color,
    pub directional_light_exponent: f32,
    pub falloff: FogFalloff,
}
impl Component for DistanceFog {}

// --- Post-Processing HDR cinematografico ---

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tonemapping {
    None,
    Reinhard,
    AcesFitted,
    #[default]
    AgX,
    TonyMcMapface,
    BlenderFilmic,
}
impl Component for Tonemapping {}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DebandDither {
    Disabled,
    #[default]
    Enabled,
}
impl Component for DebandDither {}

#[derive(Clone, Copy, Debug)]
pub struct Bloom {
    pub intensity: f32,
    pub low_frequency_boost: f32,
    pub low_frequency_boost_curvature: f32,
    pub high_pass_frequency: f32,
}
impl Component for Bloom {}

impl Bloom {
    pub const NATURAL: Self = Self {
        intensity: 0.15,
        low_frequency_boost: 0.7,
        low_frequency_boost_curvature: 0.95,
        high_pass_frequency: 1.0,
    };
}

impl Default for Bloom {
    fn default() -> Self {
        Self::NATURAL
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ScreenSpaceAmbientOcclusionQualityLevel {
    Low,
    Medium,
    #[default]
    High,
    Ultra,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct ScreenSpaceAmbientOcclusion {
    pub quality_level: ScreenSpaceAmbientOcclusionQualityLevel,
    pub radius: f32,
    pub constant_object_thickness: f32,
}
impl Component for ScreenSpaceAmbientOcclusion {}

#[derive(Clone, Copy, Debug)]
pub struct ContactShadows {
    pub linear_steps: u32,
    pub thickness: f32,
    pub length: f32,
}
impl Component for ContactShadows {}

impl Default for ContactShadows {
    fn default() -> Self {
        Self {
            linear_steps: 16,
            thickness: 0.08,
            length: 0.35,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SmaaPreset {
    Low,
    Medium,
    #[default]
    High,
    Ultra,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Smaa {
    pub preset: SmaaPreset,
}
impl Component for Smaa {}

#[derive(Clone, Copy, Debug)]
pub struct ContrastAdaptiveSharpening {
    pub enabled: bool,
    pub sharpening_strength: f32,
    pub denoise: bool,
}
impl Component for ContrastAdaptiveSharpening {}

impl Default for ContrastAdaptiveSharpening {
    fn default() -> Self {
        Self {
            enabled: true,
            sharpening_strength: 0.45,
            denoise: false,
        }
    }
}

// --- Parametri globali atmosfera, nubi volumetriche, terreno splat ed erba GPU ---

/// Configurazione live per atmosfera fisica, nubi volumetriche 3D, ombre delle nuvole,
/// god-rays crepuscolari e bagnato della pioggia nel renderer di OneEngine.
#[derive(Clone, Debug)]
pub struct AtmosphereRenderSettings {
    pub cloud_coverage: f32,
    pub cloud_density: f32,
    pub cloud_speed: f32,
    pub cloud_shadow_strength: f32,
    pub god_rays_strength: f32,
    pub wetness: f32,
    pub rain_intensity: f32,
    pub snow_cover: f32,
    pub wind_dir: Vec2,
    pub wind_strength: f32,
    pub player_world_pos: Vec3,
    pub render_scale: f32,
    /// Direzione astronomica del sole (`sun_dir(day, hour)`): guida il cielo Rayleigh/Mie, le stelle,
    /// la luna opposta (`-sun_dir`) e i god-rays, anche di notte quando la luce attiva è la luna.
    pub astronomical_sun_dir: Option<Vec3>,
}
impl Resource for AtmosphereRenderSettings {}

impl Default for AtmosphereRenderSettings {
    fn default() -> Self {
        Self {
            cloud_coverage: 0.34,
            cloud_density: 0.78,
            cloud_speed: 1.0,
            cloud_shadow_strength: 0.42,
            god_rays_strength: 0.38,
            wetness: 0.0,
            rain_intensity: 0.0,
            snow_cover: 0.0,
            wind_dir: Vec2::new(0.8, 0.6),
            wind_strength: 1.0,
            player_world_pos: Vec3::ZERO,
            render_scale: 1.0,
            astronomical_sun_dir: None,
        }
    }
}

/// Configurazione dell'erba 3D procedurale istanziata su GPU (`120.000+` fili curvi attorno alla camera).
#[derive(Clone, Debug)]
pub struct GpuGrassSettings {
    pub enabled: bool,
    pub world_size: f32,
    pub radius: f32,
    pub blade_count: u32,
    pub base_tint: [f32; 3],
    pub tip_tint: [f32; 3],
    /// Mappa RGBA8 del terreno: `R + G/256` = quota normalizzata, `B` = maschera prato/erba, `A` = fiori/umidità.
    pub terrain_data_map: Option<Handle<Image>>,
    pub height_min: f32,
    pub height_range: f32,
}
impl Resource for GpuGrassSettings {}

impl Default for GpuGrassSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            world_size: 600.0,
            radius: 44.0,
            blade_count: 262_144,
            base_tint: [0.042, 0.088, 0.024],
            tip_tint: [0.115, 0.195, 0.052],
            terrain_data_map: None,
            height_min: -35.0,
            height_range: 140.0,
        }
    }
}

/// Configurazione dello splatting multi-materiale continuo del terreno (Step 5).
#[derive(Clone, Debug, Default)]
pub struct TerrainSplatResources {
    pub enabled: bool,
    /// Mappa RGBA8: `R`=sabbia/spiaggia, `G`=sentiero/terra, `B`=roccia/letto ruscello, `A`=selciato paese.
    pub splat_control_map: Option<Handle<Image>>,
    pub world_size: f32,
    pub grass_albedo: Option<Handle<Image>>,
    pub grass_normal: Option<Handle<Image>>,
    pub dirt_albedo: Option<Handle<Image>>,
    pub dirt_normal: Option<Handle<Image>>,
    pub sand_albedo: Option<Handle<Image>>,
    pub sand_normal: Option<Handle<Image>>,
    pub rock_albedo: Option<Handle<Image>>,
    pub rock_normal: Option<Handle<Image>>,
    pub cobble_albedo: Option<Handle<Image>>,
    pub cobble_normal: Option<Handle<Image>>,
}
impl Resource for TerrainSplatResources {}

// --- Screenshot su finestra o RenderTarget::Image ---

#[derive(Clone, Debug)]
pub enum ScreenshotTarget {
    PrimaryWindow,
    Image(Handle<Image>),
}

#[derive(Clone, Debug)]
pub struct Screenshot(pub ScreenshotTarget);
impl Component for Screenshot {}

impl Screenshot {
    pub fn primary_window() -> Self {
        Self(ScreenshotTarget::PrimaryWindow)
    }

    pub fn image(handle: Handle<Image>) -> Self {
        Self(ScreenshotTarget::Image(handle))
    }
}

#[derive(Clone, Debug)]
pub struct ScreenshotCaptured(pub Image);

impl Deref for ScreenshotCaptured {
    type Target = Image;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

pub fn save_to_disk(path: impl Into<PathBuf>) -> impl FnMut(On<'_, ScreenshotCaptured>) + Clone {
    let target_path = path.into();
    move |captured: On<'_, ScreenshotCaptured>| {
        let img = captured.0.clone();
        let p = target_path.clone();
        if let Some(parent) = p.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        match img.try_into_dynamic() {
            Ok(dyn_img) => {
                if let Err(e) = dyn_img.save(&p) {
                    tracing::warn!("[SCREENSHOT] errore salvataggio {}: {e}", p.display());
                }
            }
            Err(e) => {
                tracing::warn!("[SCREENSHOT] conversione immagine fallita: {e}");
            }
        }
    }
}

// --- Informazioni adattatore GPU e contatori prestazioni [PERF] ---

#[derive(Clone, Debug)]
pub struct RenderAdapterInfo(pub wgpu::AdapterInfo);
impl Resource for RenderAdapterInfo {}

impl Deref for RenderAdapterInfo {
    type Target = wgpu::AdapterInfo;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct RenderFrameStats {
    pub active_views: u32,
    pub shadow_cascades_drawn: u32,
    pub point_shadow_views: u32,
    pub draw_calls: u32,
    pub instanced_entities: u32,
    pub culled_entities: u32,
    pub grass_blades_drawn: u32,
}
impl Resource for RenderFrameStats {}
