//! Immagini, texture GPU, campionatori e formati per OneEngine.

use crate::asset::Asset;
use std::path::Path;
pub use wgpu::{
    Extent3d, TextureDescriptor, TextureDimension, TextureFormat, TextureUsages,
    TextureViewDescriptor, TextureViewDimension,
};

bitflags::bitflags! {
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub struct RenderAssetUsages: u8 {
        const MAIN_WORLD = 0b01;
        const RENDER_WORLD = 0b10;
    }
}

impl Default for RenderAssetUsages {
    fn default() -> Self {
        Self::MAIN_WORLD | Self::RENDER_WORLD
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ImageAddressMode {
    #[default]
    ClampToEdge,
    Repeat,
    MirrorRepeat,
    ClampToBorder,
}

impl ImageAddressMode {
    pub fn to_wgpu(self) -> wgpu::AddressMode {
        match self {
            Self::ClampToEdge => wgpu::AddressMode::ClampToEdge,
            Self::Repeat => wgpu::AddressMode::Repeat,
            Self::MirrorRepeat => wgpu::AddressMode::MirrorRepeat,
            Self::ClampToBorder => wgpu::AddressMode::ClampToEdge,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ImageFilterMode {
    #[default]
    Nearest,
    Linear,
}

impl ImageFilterMode {
    pub fn to_wgpu(self) -> wgpu::FilterMode {
        match self {
            Self::Nearest => wgpu::FilterMode::Nearest,
            Self::Linear => wgpu::FilterMode::Linear,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ImageSamplerDescriptor {
    pub label: Option<&'static str>,
    pub address_mode_u: ImageAddressMode,
    pub address_mode_v: ImageAddressMode,
    pub address_mode_w: ImageAddressMode,
    pub mag_filter: ImageFilterMode,
    pub min_filter: ImageFilterMode,
    pub mipmap_filter: ImageFilterMode,
    pub lod_min_clamp: f32,
    pub lod_max_clamp: f32,
    pub anisotropy_clamp: u16,
}

impl Default for ImageSamplerDescriptor {
    fn default() -> Self {
        Self {
            label: None,
            address_mode_u: ImageAddressMode::ClampToEdge,
            address_mode_v: ImageAddressMode::ClampToEdge,
            address_mode_w: ImageAddressMode::ClampToEdge,
            mag_filter: ImageFilterMode::Linear,
            min_filter: ImageFilterMode::Linear,
            mipmap_filter: ImageFilterMode::Linear,
            lod_min_clamp: 0.0,
            lod_max_clamp: 32.0,
            anisotropy_clamp: 1,
        }
    }
}

impl ImageSamplerDescriptor {
    pub fn linear() -> Self {
        Self::default()
    }

    pub fn nearest() -> Self {
        Self {
            mag_filter: ImageFilterMode::Nearest,
            min_filter: ImageFilterMode::Nearest,
            mipmap_filter: ImageFilterMode::Nearest,
            ..Self::default()
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub enum ImageSampler {
    #[default]
    Default,
    Descriptor(ImageSamplerDescriptor),
}

impl ImageSampler {
    pub fn linear() -> Self {
        Self::Descriptor(ImageSamplerDescriptor::linear())
    }

    pub fn nearest() -> Self {
        Self::Descriptor(ImageSamplerDescriptor::nearest())
    }

    pub fn descriptor(&self) -> ImageSamplerDescriptor {
        match self {
            Self::Default => ImageSamplerDescriptor::default(),
            Self::Descriptor(d) => d.clone(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct ImageLoaderSettings {
    pub is_srgb: bool,
    pub sampler: ImageSampler,
    pub asset_usage: RenderAssetUsages,
}

impl Default for ImageLoaderSettings {
    fn default() -> Self {
        Self {
            is_srgb: true,
            sampler: ImageSampler::Default,
            asset_usage: RenderAssetUsages::default(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct ImageTextureDescriptor {
    pub size: Extent3d,
    pub mip_level_count: u32,
    pub sample_count: u32,
    pub dimension: TextureDimension,
    pub format: TextureFormat,
    pub usage: TextureUsages,
}

#[derive(Clone, Debug)]
pub struct Image {
    pub data: Option<Vec<u8>>,
    pub texture_descriptor: ImageTextureDescriptor,
    pub sampler: ImageSampler,
    pub texture_view_descriptor: Option<TextureViewDescriptor<'static>>,
    pub asset_usage: RenderAssetUsages,
    pub is_render_target: bool,
}

impl Asset for Image {}

impl Default for Image {
    fn default() -> Self {
        Self::new_fill(
            Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            &[255, 255, 255, 255],
            TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::default(),
        )
    }
}

impl Image {
    pub fn new(
        size: Extent3d,
        dimension: TextureDimension,
        data: Vec<u8>,
        format: TextureFormat,
        asset_usage: RenderAssetUsages,
    ) -> Self {
        Self {
            data: Some(data),
            texture_descriptor: ImageTextureDescriptor {
                size,
                mip_level_count: 1,
                sample_count: 1,
                dimension,
                format,
                usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
            },
            sampler: ImageSampler::Default,
            texture_view_descriptor: None,
            asset_usage,
            is_render_target: false,
        }
    }

    pub fn new_fill(
        size: Extent3d,
        dimension: TextureDimension,
        pixel: &[u8],
        format: TextureFormat,
        asset_usage: RenderAssetUsages,
    ) -> Self {
        let count =
            (size.width as usize) * (size.height as usize) * (size.depth_or_array_layers as usize);
        let mut data = Vec::with_capacity(count * pixel.len());
        for _ in 0..count {
            data.extend_from_slice(pixel);
        }
        Self::new(size, dimension, data, format, asset_usage)
    }

    pub fn new_target_texture(
        width: u32,
        height: u32,
        format: TextureFormat,
        view_format: Option<TextureFormat>,
    ) -> Self {
        let _ = view_format;
        let size = Extent3d {
            width: width.max(1),
            height: height.max(1),
            depth_or_array_layers: 1,
        };
        Self {
            data: None,
            texture_descriptor: ImageTextureDescriptor {
                size,
                mip_level_count: 1,
                sample_count: 1,
                dimension: TextureDimension::D2,
                format,
                usage: TextureUsages::TEXTURE_BINDING
                    | TextureUsages::RENDER_ATTACHMENT
                    | TextureUsages::COPY_SRC,
            },
            sampler: ImageSampler::linear(),
            texture_view_descriptor: None,
            asset_usage: RenderAssetUsages::RENDER_WORLD,
            is_render_target: true,
        }
    }

    pub fn width(&self) -> u32 {
        self.texture_descriptor.size.width
    }

    pub fn pixel_bytes(&self, coords: glam::UVec3) -> Result<&[u8], &'static str> {
        let Some(data) = &self.data else {
            return Err("image has no CPU data");
        };
        let size = self.texture_descriptor.size;
        if coords.x >= size.width
            || coords.y >= size.height
            || coords.z >= size.depth_or_array_layers
        {
            return Err("pixel coordinates out of bounds");
        }
        let bpp = match self.texture_descriptor.format {
            TextureFormat::R8Unorm | TextureFormat::R8Snorm | TextureFormat::R8Uint => 1usize,
            TextureFormat::Rg8Unorm | TextureFormat::R16Unorm | TextureFormat::R16Float => 2,
            TextureFormat::Rgba16Float | TextureFormat::Rgba16Unorm => 8,
            TextureFormat::Rgba32Float => 16,
            _ => 4,
        };
        let idx = ((coords.z as usize * size.height as usize + coords.y as usize)
            * size.width as usize
            + coords.x as usize)
            * bpp;
        data.get(idx..idx + bpp).ok_or("image buffer too short")
    }

    pub fn height(&self) -> u32 {
        self.texture_descriptor.size.height
    }

    pub fn size(&self) -> glam::UVec2 {
        glam::UVec2::new(self.width(), self.height())
    }

    pub fn resize(&mut self, size: Extent3d) {
        self.texture_descriptor.size = Extent3d {
            width: size.width.max(1),
            height: size.height.max(1),
            depth_or_array_layers: size.depth_or_array_layers.max(1),
        };
    }

    pub fn try_into_dynamic(self) -> Result<::image::DynamicImage, String> {
        let w = self.width();
        let h = self.height();
        let data = self
            .data
            .ok_or_else(|| "image has no CPU data".to_string())?;
        match self.texture_descriptor.format {
            TextureFormat::Rgba8Unorm | TextureFormat::Rgba8UnormSrgb => {
                ::image::RgbaImage::from_raw(w, h, data)
                    .map(::image::DynamicImage::ImageRgba8)
                    .ok_or_else(|| "invalid RGBA8 buffer length".to_string())
            }
            TextureFormat::R8Unorm => ::image::GrayImage::from_raw(w, h, data)
                .map(::image::DynamicImage::ImageLuma8)
                .ok_or_else(|| "invalid R8 buffer length".to_string()),
            TextureFormat::R16Unorm => {
                let mut u16s = Vec::with_capacity(data.len() / 2);
                for chunk in data.as_chunks::<2>().0 {
                    u16s.push(u16::from_le_bytes(*chunk));
                }
                ::image::ImageBuffer::<::image::Luma<u16>, Vec<u16>>::from_raw(w, h, u16s)
                    .map(::image::DynamicImage::ImageLuma16)
                    .ok_or_else(|| "invalid R16 buffer length".to_string())
            }
            other => Err(format!("unsupported DynamicImage format: {other:?}")),
        }
    }

    pub fn from_dynamic(dyn_img: ::image::DynamicImage, is_srgb: bool) -> Self {
        match dyn_img {
            ::image::DynamicImage::ImageLuma16(buf) => {
                let (w, h) = buf.dimensions();
                let raw16 = buf.into_raw();
                let mut bytes = Vec::with_capacity(raw16.len() * 2);
                for v in raw16 {
                    bytes.extend_from_slice(&v.to_le_bytes());
                }
                Self::new(
                    Extent3d {
                        width: w,
                        height: h,
                        depth_or_array_layers: 1,
                    },
                    TextureDimension::D2,
                    bytes,
                    TextureFormat::R16Unorm,
                    RenderAssetUsages::default(),
                )
            }
            other => {
                let rgba = other.to_rgba8();
                let (w, h) = rgba.dimensions();
                Self::new(
                    Extent3d {
                        width: w,
                        height: h,
                        depth_or_array_layers: 1,
                    },
                    TextureDimension::D2,
                    rgba.into_raw(),
                    if is_srgb {
                        TextureFormat::Rgba8UnormSrgb
                    } else {
                        TextureFormat::Rgba8Unorm
                    },
                    RenderAssetUsages::default(),
                )
            }
        }
    }

    pub fn load_from_path(path: &Path, settings: &ImageLoaderSettings) -> Result<Self, String> {
        let bytes = std::fs::read(path)
            .map_err(|e| format!("failed to read image {}: {e}", path.display()))?;
        Self::load_from_bytes(&bytes, settings)
    }

    pub fn load_from_bytes(bytes: &[u8], settings: &ImageLoaderSettings) -> Result<Self, String> {
        let dyn_img =
            ::image::load_from_memory(bytes).map_err(|e| format!("failed to decode image: {e}"))?;
        let mut img = Self::from_dynamic(dyn_img, settings.is_srgb);
        img.sampler = settings.sampler.clone();
        img.asset_usage = settings.asset_usage;
        Ok(img)
    }
}
