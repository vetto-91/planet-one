//! Sottosistema di rendering Forward+ HDR `wgpu 30` (Vulkan / DX12 / Metal) di OneEngine.

pub mod components;
pub mod engine;
pub mod material;
pub mod post_shader;
pub mod shaders;

pub use components::*;
pub use material::*;

pub(crate) use engine::{
    init_headless_renderer, init_windowed_renderer, register_custom_material_extractor,
    render_frame, resize_window_renderer,
};

pub trait AsBindGroup: 'static + Send + Sync {}

pub mod view {
    pub use super::components::Tonemapping;
    pub mod screenshot {
        pub use crate::render::components::{Screenshot, ScreenshotCaptured, save_to_disk};
    }
}

pub mod renderer {
    pub use crate::render::components::RenderAdapterInfo;
}

pub mod mesh {
    pub use crate::mesh::*;
}

pub mod render_resource {
    pub use crate::image::{
        Extent3d, TextureDescriptor, TextureDimension, TextureFormat, TextureUsages,
        TextureViewDescriptor, TextureViewDimension,
    };
    pub use crate::render::AsBindGroup;
    pub use crate::render::material::{RenderPipelineDescriptor, SpecializedMeshPipelineError};
}

pub mod camera {
    pub use crate::color::ClearColorConfig;
    pub use crate::render::components::{
        Camera, Camera2d, Camera3d, Hdr, ImageRenderTarget, OrthographicProjection,
        PerspectiveProjection, Projection, RenderTarget, ScalingMode, ShadowLodOrigin,
    };
    pub mod visibility {
        pub use crate::transform::{
            InheritedVisibility, NoFrustumCulling, RenderLayers, ViewVisibility, Visibility,
            VisibilityRange,
        };
    }
}

pub mod light {
    pub use crate::render::components::{
        CascadeShadowConfig, CascadeShadowConfigBuilder, DirectionalLight,
        DirectionalLightShadowMap, EnvironmentMapLight, GeneratedEnvironmentMapLight,
        GlobalAmbientLight, NotShadowCaster, NotShadowReceiver, PointLight, PointLightShadowMap,
        ShadowFilteringMethod, Skybox, SpotLight,
    };
}

pub mod pbr {
    pub use crate::render::components::{
        ContactShadows, DistanceFog, FogFalloff, ScreenSpaceAmbientOcclusion,
        ScreenSpaceAmbientOcclusionQualityLevel,
    };
    pub use crate::render::material::{
        AlphaMode, CustomShaderKind, ExtendedMaterial, Face, Material, MaterialExtension,
        MaterialExtensionKey, MaterialExtensionPipeline, MaterialPlugin, MeshMaterial3d,
        ShadingDomain, StandardMaterial, WgslShader,
    };
    pub mod wireframe {
        pub use crate::render::material::WireframeConfig;
    }
}

pub mod post_process {
    pub mod bloom {
        pub use crate::render::components::Bloom;
    }
}

pub mod core_pipeline {
    pub mod tonemapping {
        pub use crate::render::components::{DebandDither, Tonemapping};
    }
}

pub mod anti_alias {
    pub mod smaa {
        pub use crate::render::components::{Smaa, SmaaPreset};
    }
    pub mod contrast_adaptive_sharpening {
        pub use crate::render::components::ContrastAdaptiveSharpening;
    }
}

pub mod shader {
    pub use crate::render::material::{ShaderDefVal, ShaderRef, WgslShader};
}
