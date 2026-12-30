//! Materiali PBR fisici, estensioni shader (`ExtendedMaterial`) e domini di shading realistici
//! (pelle con Subsurface Scattering, stoffa con sheen, capelli anisotropici, cornea, fogliame, acqua 3D).

use crate::asset::{Asset, Handle};
use crate::color::{Color, LinearRgba};
use crate::ecs::{App, Component, Plugin, Reflect};
use crate::image::Image;
use crate::math::Affine2;
use crate::render::AsBindGroup;
use std::marker::PhantomData;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum AlphaMode {
    #[default]
    Opaque,
    Mask(f32),
    Blend,
    Premultiplied,
    Add,
    Multiply,
    AlphaToCoverage,
}

pub use wgpu::Face;

/// Dominio fisico di shading rilevato o assegnato al materiale per attivare modelli BRDF dedicati:
/// - `Standard`: Cook-Torrance GGX microfacet + Fresnel Schlick + multi-scattering energy compensation
/// - `Skin`: Pre-Integrated Subsurface Scattering (curvatura + wrap-diffuse epidermico + doppio lobo speculare)
/// - `Cloth`: Charlie/Ashikhmen micro-velluto sheen + trama tessile ad alta frequenza
/// - `Hair`: Riflesso speculare anisotropico Kajiya-Kay / Marschner doppio shift
/// - `Eye`: Clearcoat corneale bagnato ad alto indice di rifrazione (`IOR 1.376`)
/// - `Foliage`: Traslucenza fogliare controluce + oscillazione vento GPU
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ShadingDomain {
    #[default]
    Standard,
    Skin,
    Cloth,
    Hair,
    Eye,
    Foliage,
}

impl ShadingDomain {
    pub fn from_material_name(name: &str) -> Self {
        let lower = name.to_ascii_lowercase();
        if lower.contains("regular_male")
            || lower.contains("regular_female")
            || lower.contains("superhero")
            || lower.contains("skin")
        {
            Self::Skin
        } else if lower.contains("hair") || lower.contains("beard") || lower.contains("eyebrow") {
            Self::Hair
        } else if lower.contains("eye") {
            Self::Eye
        } else if lower.contains("ranger")
            || lower.contains("peasant")
            || lower.contains("cloth")
            || lower.contains("tunic")
            || lower.contains("cloak")
        {
            Self::Cloth
        } else if lower.contains("leaf") || lower.contains("foliage") || lower.contains("twig") {
            Self::Foliage
        } else {
            Self::Standard
        }
    }
}

/// Shader `.wgsl` esterno o procedurale compilato a runtime da OneEngine.
///
/// Riceve automaticamente i binding globali di scena (`@group(0)`: `frame: FrameUniforms`, `lights`,
/// `csm_shadow_tex`, `point_shadow_tex`, sampler) e del materiale (`@group(1)`: `mat: MaterialUniforms`,
/// `base_color_tex`, `normal_map_tex`, `mr_tex`, `occlusion_tex`, `emissive_tex`), oltre a `VsIn` e `VsOut`.
/// Se `vertex_entry` è `None`, riutilizza automaticamente `vs_pbr` di OneEngine (hardware instancing + skinning).
#[derive(Clone, Debug)]
pub struct WgslShader {
    pub source: String,
    pub vertex_entry: Option<String>,
    pub fragment_entry: String,
}

impl Asset for WgslShader {}

impl WgslShader {
    /// Crea uno shader custom con fragment entry-point `fs_main` e vertex shader standard `vs_pbr`.
    pub fn from_wgsl(source: impl Into<String>) -> Self {
        Self {
            source: source.into(),
            vertex_entry: None,
            fragment_entry: "fs_main".to_string(),
        }
    }

    /// Crea uno shader custom specificando entry-point vertex opzionale ed entry-point fragment.
    pub fn from_wgsl_entries(
        source: impl Into<String>,
        vertex_entry: Option<impl Into<String>>,
        fragment_entry: impl Into<String>,
    ) -> Self {
        Self {
            source: source.into(),
            vertex_entry: vertex_entry.map(Into::into),
            fragment_entry: fragment_entry.into(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct StandardMaterial {
    pub base_color: Color,
    pub base_color_texture: Option<Handle<Image>>,
    pub emissive: LinearRgba,
    pub emissive_texture: Option<Handle<Image>>,
    pub perceptual_roughness: f32,
    pub metallic: f32,
    pub metallic_roughness_texture: Option<Handle<Image>>,
    pub reflectance: f32,
    pub diffuse_transmission: f32,
    pub specular_transmission: f32,
    pub thickness: f32,
    pub ior: f32,
    pub attenuation_distance: f32,
    pub attenuation_color: Color,
    pub normal_map_texture: Option<Handle<Image>>,
    pub flip_normal_map_y: bool,
    pub occlusion_texture: Option<Handle<Image>>,
    pub clearcoat: f32,
    pub clearcoat_perceptual_roughness: f32,
    pub anisotropy_strength: f32,
    pub anisotropy_rotation: f32,
    pub double_sided: bool,
    pub cull_mode: Option<Face>,
    pub unlit: bool,
    pub fog_enabled: bool,
    pub alpha_mode: AlphaMode,
    pub depth_bias: f32,
    pub uv_transform: Affine2,
    pub shading_domain: ShadingDomain,
    pub subsurface_strength: f32,
    pub sheen_strength: f32,
    /// Se `false`, la superficie è riparata al chiuso e non riceve bagnatura, pozzanghere o gocce di pioggia.
    pub weather_exposed: bool,
    pub custom_shader_kind: CustomShaderKind,
    pub custom_shader: Option<Handle<WgslShader>>,
    pub custom_params_a: [f32; 4],
    pub custom_params_b: [f32; 4],
}

impl Asset for StandardMaterial {}
impl AsBindGroup for StandardMaterial {}
impl Reflect for StandardMaterial {}

impl Default for StandardMaterial {
    fn default() -> Self {
        Self {
            base_color: Color::WHITE,
            base_color_texture: None,
            emissive: LinearRgba::BLACK,
            emissive_texture: None,
            perceptual_roughness: 0.5,
            metallic: 0.0,
            metallic_roughness_texture: None,
            reflectance: 0.5,
            diffuse_transmission: 0.0,
            specular_transmission: 0.0,
            thickness: 0.0,
            ior: 1.5,
            attenuation_distance: f32::INFINITY,
            attenuation_color: Color::WHITE,
            normal_map_texture: None,
            flip_normal_map_y: false,
            occlusion_texture: None,
            clearcoat: 0.0,
            clearcoat_perceptual_roughness: 0.5,
            anisotropy_strength: 0.0,
            anisotropy_rotation: 0.0,
            double_sided: false,
            cull_mode: Some(Face::Back),
            unlit: false,
            fog_enabled: true,
            alpha_mode: AlphaMode::Opaque,
            depth_bias: 0.0,
            uv_transform: Affine2::IDENTITY,
            shading_domain: ShadingDomain::Standard,
            subsurface_strength: 0.0,
            sheen_strength: 0.0,
            weather_exposed: true,
            custom_shader_kind: CustomShaderKind::None,
            custom_shader: None,
            custom_params_a: [0.0; 4],
            custom_params_b: [0.0; 4],
        }
    }
}

impl From<Color> for StandardMaterial {
    fn from(color: Color) -> Self {
        Self {
            base_color: color,
            ..Default::default()
        }
    }
}

impl From<Handle<Image>> for StandardMaterial {
    fn from(texture: Handle<Image>) -> Self {
        Self {
            base_color_texture: Some(texture),
            ..Default::default()
        }
    }
}

/// Tipologia e parametri uniform opzionali estratti da un materiale custom (`ExtendedMaterial` o `Material`)
/// per guidare gli shader specializzati del renderer HDR Forward+ di OneEngine.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum CustomShaderKind {
    #[default]
    None,
    /// `DistanceFade` (mare 3D Gerstner + SSR + caustiche o sfumatura distanza).
    OceanOrFade { params: [f32; 4] },
    /// `StreamFlow` (ruscello con corrente, rifrazione sassi e schiuma rapide).
    Stream { params: [f32; 4] },
    /// `FoliageWind` (vento GPU su chiome, rami e arbusti).
    FoliageWind { params: [f32; 4] },
    /// `SmokeMaterial` (fumo volumetrico FBM morbido).
    VolumetricSmoke { color: [f32; 4], params: [f32; 4] },
    /// `SkyDomeMaterial` (atmosfera fisica Rayleigh/Mie + nubi volumetriche).
    SkyDome {
        zenith: [f32; 4],
        horizon: [f32; 4],
        sun_dir: [f32; 4],
        sun_glow: [f32; 4],
        ground: [f32; 4],
    },
    /// `TerrainSplat` (terreno continuo multi-bioma height-blended + triplanare su scogliere).
    TerrainSplat,
}

#[derive(Clone, Debug, Default)]
pub enum ShaderRef {
    #[default]
    Default,
    Path(String),
}

impl From<&str> for ShaderRef {
    fn from(s: &str) -> Self {
        Self::Path(s.to_string())
    }
}

impl From<String> for ShaderRef {
    fn from(s: String) -> Self {
        Self::Path(s)
    }
}

pub trait Material: Asset + AsBindGroup + Clone {
    fn vertex_shader() -> ShaderRef {
        ShaderRef::Default
    }
    fn fragment_shader() -> ShaderRef {
        ShaderRef::Default
    }
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Opaque
    }
    fn custom_shader_kind(&self) -> CustomShaderKind {
        CustomShaderKind::None
    }
    fn base_material(&self) -> Option<&StandardMaterial> {
        None
    }
}

impl Material for StandardMaterial {
    fn alpha_mode(&self) -> AlphaMode {
        self.alpha_mode
    }
    fn base_material(&self) -> Option<&StandardMaterial> {
        Some(self)
    }
}

#[derive(Clone, Debug, Default)]
pub struct ShaderDefVal(pub String);

impl From<&str> for ShaderDefVal {
    fn from(s: &str) -> Self {
        Self(s.to_string())
    }
}

impl PartialEq for ShaderDefVal {
    fn eq(&self, other: &Self) -> bool {
        self.0 == other.0
    }
}

#[derive(Clone, Debug, Default)]
pub struct FragmentPipelineStub {
    pub shader_defs: Vec<ShaderDefVal>,
}

#[derive(Clone, Debug, Default)]
pub struct RenderPipelineDescriptor {
    pub fragment: Option<FragmentPipelineStub>,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct SpecializedMeshPipelineError;

#[derive(Clone, Copy, Debug, Default)]
pub struct MaterialExtensionPipeline;

pub struct MaterialExtensionKey<E> {
    pub _marker: PhantomData<E>,
}

pub trait MaterialExtension: Asset + AsBindGroup + Clone {
    fn vertex_shader() -> ShaderRef {
        ShaderRef::Default
    }
    fn fragment_shader() -> ShaderRef {
        ShaderRef::Default
    }
    fn deferred_vertex_shader() -> ShaderRef {
        ShaderRef::Default
    }
    fn deferred_fragment_shader() -> ShaderRef {
        ShaderRef::Default
    }
    fn prepass_vertex_shader() -> ShaderRef {
        ShaderRef::Default
    }
    fn shadow_material_key(&self) -> Option<u64> {
        None
    }
    fn specialize(
        _pipeline: &MaterialExtensionPipeline,
        _descriptor: &mut RenderPipelineDescriptor,
        _layout: &crate::mesh::MeshVertexBufferLayoutRef,
        _key: MaterialExtensionKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError>
    where
        Self: Sized,
    {
        Ok(())
    }

    /// Hook opzionale per fornire al renderer di OneEngine i parametri uniform nativi.
    fn custom_shader_kind(&self) -> CustomShaderKind {
        CustomShaderKind::None
    }
}

#[derive(Clone, Debug, Default)]
pub struct ExtendedMaterial<B: Material, E: MaterialExtension> {
    pub base: B,
    pub extension: E,
}

impl<B: Material, E: MaterialExtension> Asset for ExtendedMaterial<B, E> {}
impl<B: Material, E: MaterialExtension> AsBindGroup for ExtendedMaterial<B, E> {}

impl<B: Material, E: MaterialExtension> Material for ExtendedMaterial<B, E> {
    fn vertex_shader() -> ShaderRef {
        E::vertex_shader()
    }
    fn fragment_shader() -> ShaderRef {
        E::fragment_shader()
    }
    fn alpha_mode(&self) -> AlphaMode {
        self.base.alpha_mode()
    }
    fn custom_shader_kind(&self) -> CustomShaderKind {
        self.extension.custom_shader_kind()
    }
    fn base_material(&self) -> Option<&StandardMaterial> {
        self.base.base_material()
    }
}

#[derive(Clone, Debug)]
pub struct MeshMaterial3d<M: Material = StandardMaterial>(pub Handle<M>);

impl<M: Material> Component for MeshMaterial3d<M> {}

impl<M: Material> Default for MeshMaterial3d<M> {
    fn default() -> Self {
        Self(Handle::default())
    }
}

impl<M: Material> std::ops::Deref for MeshMaterial3d<M> {
    type Target = Handle<M>;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl<M: Material> std::ops::DerefMut for MeshMaterial3d<M> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.0
    }
}

pub struct MaterialPlugin<M: Material> {
    _marker: PhantomData<fn() -> M>,
}

impl<M: Material> Default for MaterialPlugin<M> {
    fn default() -> Self {
        Self {
            _marker: PhantomData,
        }
    }
}

impl<M: Material> Plugin for MaterialPlugin<M> {
    fn build(&self, app: &mut App) {
        app.init_asset::<M>();
        crate::render::register_custom_material_extractor::<M>(app);
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct WireframeConfig {
    pub global: bool,
}
impl crate::ecs::Resource for WireframeConfig {}
