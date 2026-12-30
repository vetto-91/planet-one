//! Materiali PBR condivisi (ADR 0016): texture CC0 Poly Haven in `assets/textures/pbr/`.
//!
//! Ogni materiale ha colore, normal (convenzione OpenGL) e una mappa ARM (occlusione, ruvidità, metallo).
//! Le UV degli edifici sono in metri: `scale_m` dice quanti metri copre una ripetizione della texture.

use bevy::asset::RenderAssetUsages;
use bevy::image::{
    Image, ImageAddressMode, ImageFilterMode, ImageLoaderSettings, ImageSampler,
    ImageSamplerDescriptor,
};
use bevy::math::Affine2;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use std::collections::HashMap;

/// Materiale di una parte di edificio.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Mat {
    /// Solo colori di vertice (tende, dettagli, ecc.).
    Plain,
    Plaster,
    Planks,
    Stone,
    Tiles,
    Slate,
    Thatch,
    Glass,
    Cloth,
    Iron,
}

/// Tutti i materiali, nell'ordine in cui si generano le parti.
pub const MATS: [Mat; 10] = [
    Mat::Plain,
    Mat::Plaster,
    Mat::Planks,
    Mat::Stone,
    Mat::Tiles,
    Mat::Slate,
    Mat::Thatch,
    Mat::Glass,
    Mat::Cloth,
    Mat::Iron,
];

struct DryEntry {
    handle: Handle<StandardMaterial>,
    rgb: [f32; 3],
    rough: f32,
    darken: f32,
    wet_rough: f32,
}

/// Materiali condivisi dagli edifici e dalle mura, con i valori asciutti per il bagnato dinamico.
#[derive(Resource)]
pub struct PbrMaterials {
    map: HashMap<Mat, Handle<StandardMaterial>>,
    dry: Vec<DryEntry>,
}

/// Superficie esterna (strade lastricate, sentieri di terra, rocce) che si scurisce e diventa
/// lucida sotto la pioggia e si asciuga gradualmente col sereno.
#[derive(Component, Clone, Copy)]
pub struct WetSurface {
    pub dry_rgb: [f32; 3],
    pub dry_roughness: f32,
    pub dry_reflectance: f32,
    pub darken: f32,
    pub wet_roughness: f32,
}

impl WetSurface {
    pub const fn new(
        dry_rgb: [f32; 3],
        dry_roughness: f32,
        dry_reflectance: f32,
        darken: f32,
        wet_roughness: f32,
    ) -> Self {
        Self {
            dry_rgb,
            dry_roughness,
            dry_reflectance,
            darken,
            wet_roughness,
        }
    }
}

impl PbrMaterials {
    pub fn get(&self, m: Mat) -> Handle<StandardMaterial> {
        self.map[&m].clone()
    }

    /// Applica il velo d'acqua `wet` (0 = asciutto, 1 = fradicio) ai materiali condivisi esterni.
    pub fn apply_wetness(&self, materials: &mut Assets<StandardMaterial>, wet: f32) {
        let w = wet.clamp(0.0, 1.0);
        for e in &self.dry {
            if let Some(mut mat) = materials.get_mut(&e.handle) {
                let k = 1.0 - w * e.darken;
                mat.base_color = Color::srgb(e.rgb[0] * k, e.rgb[1] * k, e.rgb[2] * k);
                mat.perceptual_roughness = e.rough + (e.wet_rough - e.rough) * w;
                mat.reflectance = 0.5 + 0.28 * w;
            }
        }
    }
}

/// Texture dei materiali a metà risoluzione (`assets/textures/pbr/half/`, ADR 0057).
static REDUCED_TEXTURES: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Sceglie le texture ridotte: vale per quelle caricate da qui in poi (all'avvio).
pub fn set_reduced_textures(on: bool) {
    REDUCED_TEXTURES.store(on, std::sync::atomic::Ordering::Relaxed);
}

/// Percorso della texture: con le texture ridotte, la copia a metà risoluzione.
fn texture_path(path: String, reduced: bool) -> String {
    match path.strip_prefix("textures/pbr/") {
        Some(name) if reduced => format!("textures/pbr/half/{name}"),
        _ => path,
    }
}

/// Carica una texture ripetuta (`srgb` per il colore, lineare per normal e ARM).
pub fn load_tex(server: &AssetServer, path: String, srgb: bool) -> Handle<Image> {
    let path = texture_path(
        path,
        REDUCED_TEXTURES.load(std::sync::atomic::Ordering::Relaxed),
    );
    server
        .load_builder()
        .with_settings(move |s: &mut ImageLoaderSettings| {
            s.is_srgb = srgb;
            // Solo sulla GPU: nessuno rilegge queste texture, la copia in RAM era sprecata (ADR 0056).
            s.asset_usage = RenderAssetUsages::RENDER_WORLD;
            s.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
                address_mode_u: ImageAddressMode::Repeat,
                address_mode_v: ImageAddressMode::Repeat,
                mag_filter: ImageFilterMode::Linear,
                min_filter: ImageFilterMode::Linear,
                mipmap_filter: ImageFilterMode::Linear,
                anisotropy_clamp: 16,
                ..Default::default()
            });
        })
        .load(path)
}

/// Carica una texture con il campionatore predefinito, solo sulla GPU (ADR 0056).
pub fn load_gpu(server: &AssetServer, path: impl Into<String>) -> Handle<Image> {
    server
        .load_builder()
        .with_settings(|s: &mut ImageLoaderSettings| {
            s.asset_usage = RenderAssetUsages::RENDER_WORLD;
        })
        .load(path.into())
}

/// Mesh solo per la GPU: grandi mesh generate che nessuno rilegge (ADR 0056).
pub fn gpu_only(mut mesh: Mesh) -> Mesh {
    mesh.asset_usage = RenderAssetUsages::RENDER_WORLD;
    mesh
}

/// Mesh di una primitiva con le tangenti, necessarie alle normal map.
pub fn with_tangents(mesh: impl Into<Mesh>) -> Mesh {
    let mut mesh = mesh.into();
    if mesh.generate_tangents().is_err() {
        warn!("[PBR] tangenti non generate per una primitiva");
    }
    mesh
}

/// Materiale PBR completo `name` (`pbr/<name>_diff.jpg`, `_nor.jpg`, `_arm.jpg`).
pub fn material(server: &AssetServer, name: &str, uv_scale: Vec2) -> StandardMaterial {
    let arm = load_tex(server, format!("textures/pbr/{name}_arm.jpg"), false);
    StandardMaterial {
        base_color: Color::WHITE,
        base_color_texture: Some(load_tex(
            server,
            format!("textures/pbr/{name}_diff.jpg"),
            true,
        )),
        normal_map_texture: Some(load_tex(
            server,
            format!("textures/pbr/{name}_nor.jpg"),
            false,
        )),
        metallic_roughness_texture: Some(arm.clone()),
        occlusion_texture: Some(arm),
        perceptual_roughness: 1.0,
        metallic: 1.0,
        uv_transform: Affine2::from_scale(uv_scale),
        // A due facce: teli, tavolati, falde e passatoi sono fogli singoli. Visti da dietro
        // sparivano: il lato della tenda da dentro (segnalazione 2026-11-19_22-06-07), il
        // passatoio dei portoni da sotto (21-31-17), le torri «a fettine» (21-28-45).
        double_sided: true,
        cull_mode: None,
        ..default()
    }
}

impl FromWorld for PbrMaterials {
    fn from_world(world: &mut World) -> Self {
        let server = world.resource::<AssetServer>().clone();
        let mut materials = world.resource_mut::<Assets<StandardMaterial>>();
        let mut map = HashMap::new();
        let mut dry = Vec::new();
        for (m, name, metres, rgb, darken, wet_rough) in [
            (Mat::Plaster, "plaster", 2.0, [1.0, 1.0, 1.0], 0.22, 0.52),
            (Mat::Planks, "planks", 1.8, [1.0, 1.0, 1.0], 0.30, 0.42),
            (Mat::Stone, "stone", 2.5, [1.0, 1.0, 1.0], 0.28, 0.38),
            (Mat::Tiles, "tiles", 2.4, [1.0, 1.0, 1.0], 0.25, 0.34),
            (Mat::Slate, "slate", 3.0, [1.0, 1.0, 1.0], 0.26, 0.30),
            (Mat::Thatch, "thatch", 2.2, [1.0, 1.0, 1.0], 0.28, 0.62),
            (Mat::Cloth, "cloth", 1.3, [1.0, 1.0, 1.0], 0.24, 0.68),
            (Mat::Iron, "iron", 1.0, [0.32, 0.31, 0.32], 0.14, 0.26),
        ] {
            let scale = Vec2::splat(1.0 / metres);
            let mut mat = material(&server, name, scale);
            mat.base_color = Color::srgb(rgb[0], rgb[1], rgb[2]);
            let handle = materials.add(mat);
            dry.push(DryEntry {
                handle: handle.clone(),
                rgb,
                rough: 1.0,
                darken,
                wet_rough,
            });
            map.insert(m, handle);
        }
        map.insert(
            Mat::Plain,
            materials.add(StandardMaterial {
                perceptual_roughness: 0.9,
                ..default()
            }),
        );
        map.insert(Mat::Glass, materials.add(glass_material()));
        Self { map, dry }
    }
}

/// Vetro naturale (finestre delle case, della casetta e del faro): quasi incolore e molto
/// trasparente, liscio e riflettente. Il vecchio vetro della casetta era azzurrino e lattiginoso
/// (segnalazione 34); quello delle case era opaco.
pub fn glass_material() -> StandardMaterial {
    StandardMaterial {
        base_color: Color::srgba(0.93, 0.97, 0.98, 0.08),
        alpha_mode: AlphaMode::Blend,
        perceptual_roughness: 0.04,
        reflectance: 0.45,
        double_sided: true,
        cull_mode: None,
        ..default()
    }
}

// ---------------------------------------------------------------------------------------------
// Mappe PBR procedurali ripetibili senza cuciture (terra battuta, cortecce, foglie, velli)
// ---------------------------------------------------------------------------------------------

fn hash_cell(x: i32, y: i32, period: i32, seed: u32) -> f32 {
    let px = x.rem_euclid(period) as u32;
    let py = y.rem_euclid(period) as u32;
    let mut h = px
        .wrapping_mul(374_761_393)
        .wrapping_add(py.wrapping_mul(668_265_263))
        .wrapping_add(seed.wrapping_mul(2_246_822_519));
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    ((h ^ (h >> 16)) & 0x00FF_FFFF) as f32 / 16_777_215.0
}

fn periodic_noise(u: f32, v: f32, period: i32, seed: u32) -> f32 {
    let x = u * period as f32;
    let y = v * period as f32;
    let x0 = x.floor() as i32;
    let y0 = y.floor() as i32;
    let fx = x - x0 as f32;
    let fy = y - y0 as f32;
    let sx = fx * fx * (3.0 - 2.0 * fx);
    let sy = fy * fy * (3.0 - 2.0 * fy);
    let a = hash_cell(x0, y0, period, seed)
        + (hash_cell(x0 + 1, y0, period, seed) - hash_cell(x0, y0, period, seed)) * sx;
    let b = hash_cell(x0, y0 + 1, period, seed)
        + (hash_cell(x0 + 1, y0 + 1, period, seed) - hash_cell(x0, y0 + 1, period, seed)) * sx;
    a + (b - a) * sy
}

fn periodic_fbm(u: f32, v: f32, base_period: i32, seed: u32) -> f32 {
    periodic_noise(u, v, base_period, seed) * 0.50
        + periodic_noise(u, v, base_period * 2, seed.wrapping_add(17)) * 0.28
        + periodic_noise(u, v, base_period * 4, seed.wrapping_add(43)) * 0.14
        + periodic_noise(u, v, base_period * 8, seed.wrapping_add(89)) * 0.08
}

/// Sassolini cellulari periodici: restituisce `(rilievo 0..1, tinta -1..1)` del ciottolo più vicino.
fn pebble_field(u: f32, v: f32, cells: i32, density: f32, seed: u32) -> (f32, f32) {
    let gx = u * cells as f32;
    let gy = v * cells as f32;
    let cx = gx.floor() as i32;
    let cy = gy.floor() as i32;
    let mut best_h = 0.0f32;
    let mut best_tint = 0.0f32;
    for dy in -1..=1 {
        for dx in -1..=1 {
            let nx = cx + dx;
            let ny = cy + dy;
            if hash_cell(nx, ny, cells, seed) > density {
                continue;
            }
            let ox = 0.22 + 0.56 * hash_cell(nx, ny, cells, seed + 3);
            let oy = 0.22 + 0.56 * hash_cell(nx, ny, cells, seed + 7);
            let rx = 0.16 + 0.20 * hash_cell(nx, ny, cells, seed + 11);
            let ry = 0.14 + 0.18 * hash_cell(nx, ny, cells, seed + 13);
            let px = (nx as f32 + ox - gx) / rx;
            let py = (ny as f32 + oy - gy) / ry;
            let d2 = px * px + py * py;
            if d2 < 1.0 {
                let h = (1.0 - d2).sqrt();
                if h > best_h {
                    best_h = h;
                    best_tint = hash_cell(nx, ny, cells, seed + 19) * 2.0 - 1.0;
                }
            }
        }
    }
    (best_h, best_tint)
}

/// Costruisce un'immagine GPU con catena completa di mipmap e filtro anisotropico 16×.
fn build_mipmapped_image(size: u32, mut level: Vec<[u8; 4]>, srgb: bool, is_normal: bool) -> Image {
    let mut data = Vec::with_capacity((size * size * 4 * 4 / 3) as usize);
    let mut side = size;
    let mut mips = 0u32;
    loop {
        for px in &level {
            data.extend_from_slice(px);
        }
        mips += 1;
        if side == 1 {
            break;
        }
        let next = side / 2;
        level = (0..next * next)
            .map(|i| {
                let (x, y) = ((i % next) * 2, (i / next) * 2);
                let p = [
                    level[(y * side + x) as usize],
                    level[(y * side + x + 1) as usize],
                    level[((y + 1) * side + x) as usize],
                    level[((y + 1) * side + x + 1) as usize],
                ];
                if is_normal {
                    let mut n = Vec3::ZERO;
                    for c in p {
                        n += Vec3::new(
                            c[0] as f32 / 127.5 - 1.0,
                            c[1] as f32 / 127.5 - 1.0,
                            c[2] as f32 / 127.5 - 1.0,
                        );
                    }
                    let n = n.normalize_or(Vec3::Z);
                    [
                        ((n.x * 0.5 + 0.5) * 255.0) as u8,
                        ((n.y * 0.5 + 0.5) * 255.0) as u8,
                        ((n.z * 0.5 + 0.5) * 255.0) as u8,
                        255,
                    ]
                } else {
                    [0, 1, 2, 3].map(|k| {
                        ((u16::from(p[0][k])
                            + u16::from(p[1][k])
                            + u16::from(p[2][k])
                            + u16::from(p[3][k])
                            + 2)
                            / 4) as u8
                    })
                }
            })
            .collect();
        side = next;
    }
    let mut image = Image {
        data: Some(data),
        asset_usage: RenderAssetUsages::RENDER_WORLD,
        ..Default::default()
    };
    image.texture_descriptor.size = Extent3d {
        width: size,
        height: size,
        depth_or_array_layers: 1,
    };
    image.texture_descriptor.dimension = TextureDimension::D2;
    image.texture_descriptor.format = if srgb {
        TextureFormat::Rgba8UnormSrgb
    } else {
        TextureFormat::Rgba8Unorm
    };
    image.texture_descriptor.mip_level_count = mips;
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        anisotropy_clamp: 16,
        ..Default::default()
    });
    image
}

/// Converte una griglia di altezze `size×size` periodica in normal map tangente + mappa ARM.
fn height_to_normal_arm(
    size: u32,
    heights: &[f32],
    strength: f32,
    ao_rough: impl Fn(usize, f32) -> (f32, f32) + Sync,
) -> (Image, Image) {
    let n = size as usize;
    let rows = crate::par::map(n, |y| {
        let ym = (y + n - 1) % n;
        let yp = (y + 1) % n;
        let mut nor_row = Vec::with_capacity(n);
        let mut arm_row = Vec::with_capacity(n);
        for x in 0..n {
            let xm = (x + n - 1) % n;
            let xp = (x + 1) % n;
            let dx = (heights[y * n + xp] - heights[y * n + xm]) * strength;
            let dy = (heights[yp * n + x] - heights[ym * n + x]) * strength;
            // Convenzione OpenGL (+Y verso l'alto).
            let v = Vec3::new(-dx, dy, 1.0).normalize();
            nor_row.push([
                ((v.x * 0.5 + 0.5) * 255.0) as u8,
                ((v.y * 0.5 + 0.5) * 255.0) as u8,
                ((v.z * 0.5 + 0.5) * 255.0) as u8,
                255,
            ]);
            let i = y * n + x;
            let lap = (heights[y * n + xm]
                + heights[y * n + xp]
                + heights[ym * n + x]
                + heights[yp * n + x])
                * 0.25
                - heights[i];
            let (ao, rough) = ao_rough(i, lap);
            arm_row.push([
                (ao.clamp(0.0, 1.0) * 255.0) as u8,
                (rough.clamp(0.04, 1.0) * 255.0) as u8,
                0,
                255,
            ]);
        }
        (nor_row, arm_row)
    });
    let mut nor = Vec::with_capacity(n * n);
    let mut arm = Vec::with_capacity(n * n);
    for (nr, ar) in rows {
        nor.extend(nr);
        arm.extend(ar);
    }
    (
        build_mipmapped_image(size, nor, false, true),
        build_mipmapped_image(size, arm, false, false),
    )
}

/// Materiale PBR ad alto dettaglio per i sentieri di terra battuta con ghiaia e ciottoli incassati.
pub fn dirt_material(images: &mut Assets<Image>, uv_scale: Vec2) -> StandardMaterial {
    let size = 512u32;
    let n = size as usize;
    let rows = crate::par::map(n, |y| {
        let v = y as f32 / size as f32;
        let mut h_row = Vec::with_capacity(n);
        let mut col_row = Vec::with_capacity(n);
        let mut peb_row = Vec::with_capacity(n);
        for x in 0..n {
            let u = x as f32 / size as f32;
            let loam = periodic_fbm(u, v, 8, 101);
            let grit = periodic_fbm(u, v, 32, 307);
            let fine = periodic_noise(u, v, 128, 613);
            let (peb_a, tint_a) = pebble_field(u, v, 18, 0.36, 911);
            let (peb_b, tint_b) = pebble_field(u, v, 36, 0.42, 1451);
            let (peb, ptint) = if peb_a > peb_b * 0.75 {
                (peb_a, tint_a)
            } else {
                (peb_b * 0.75, tint_b)
            };
            let h = loam * 0.42 + grit * 0.26 + fine * 0.10 + peb * 0.48;
            let soil = Vec3::new(0.42, 0.31, 0.21).lerp(
                Vec3::new(0.57, 0.44, 0.31),
                (loam * 0.7 + grit * 0.3).clamp(0.0, 1.0),
            ) * (0.88 + 0.24 * fine);
            let stone = Vec3::new(0.52, 0.49, 0.45) * (0.88 + 0.20 * ptint);
            let peb_mask = (peb * 1.45).clamp(0.0, 1.0);
            // Aloncino scuro d'incasso attorno a ogni sassolino.
            let rim_ao = 1.0 - 0.22 * (1.0 - (peb - 0.22).abs() * 4.5).clamp(0.0, 1.0);
            let c = soil.lerp(stone, peb_mask * 0.85) * rim_ao;
            h_row.push(h);
            peb_row.push(peb_mask);
            col_row.push([
                (c.x.clamp(0.0, 1.0) * 255.0) as u8,
                (c.y.clamp(0.0, 1.0) * 255.0) as u8,
                (c.z.clamp(0.0, 1.0) * 255.0) as u8,
                255,
            ]);
        }
        (h_row, col_row, peb_row)
    });
    let mut heights = Vec::with_capacity(n * n);
    let mut diff = Vec::with_capacity(n * n);
    let mut pebbles = Vec::with_capacity(n * n);
    for (hr, cr, pr) in rows {
        heights.extend(hr);
        diff.extend(cr);
        pebbles.extend(pr);
    }
    let (nor_img, arm_img) = height_to_normal_arm(size, &heights, 5.2, |i, lap| {
        let ao = (0.90 - lap * 2.2).clamp(0.48, 1.0);
        let rough = 0.93 - pebbles[i] * 0.22 - heights[i] * 0.06;
        (ao, rough)
    });
    let diff_h = images.add(build_mipmapped_image(size, diff, true, false));
    let nor_h = images.add(nor_img);
    let arm_h = images.add(arm_img);
    StandardMaterial {
        base_color: Color::WHITE,
        base_color_texture: Some(diff_h),
        normal_map_texture: Some(nor_h),
        metallic_roughness_texture: Some(arm_h.clone()),
        occlusion_texture: Some(arm_h),
        perceptual_roughness: 1.0,
        metallic: 0.0,
        uv_transform: Affine2::from_scale(uv_scale),
        double_sided: true,
        cull_mode: None,
        ..default()
    }
}

/// Mappe normal + ARM per cortecce di latifoglia (`birch = true` lenticelle orizzontali di betulla,
/// `false` solchi verticali profondi di quercia).
pub fn bark_detail_maps(images: &mut Assets<Image>, birch: bool) -> (Handle<Image>, Handle<Image>) {
    let size = 256u32;
    let n = size as usize;
    let heights: Vec<f32> = crate::par::map(n, |y| {
        let v = y as f32 / size as f32;
        (0..n)
            .map(|x| {
                let u = x as f32 / size as f32;
                if birch {
                    let lenticels = periodic_noise(u, v, 8, 211) * 0.35
                        + periodic_noise(u * 0.25, v, 32, 223) * 0.45;
                    let grain = periodic_fbm(u, v, 16, 239) * 0.25;
                    lenticels + grain
                } else {
                    let furrow = periodic_fbm(u, v * 0.25, 16, 311);
                    let ridge = (furrow * std::f32::consts::PI).sin().abs();
                    ridge * 0.65 + periodic_fbm(u, v, 32, 337) * 0.35
                }
            })
            .collect::<Vec<f32>>()
    })
    .concat();
    let strength = if birch { 3.2 } else { 5.8 };
    let (nor, arm) = height_to_normal_arm(size, &heights, strength, |i, lap| {
        let ao = (0.86 - lap * 2.6 + heights[i] * 0.12).clamp(0.42, 1.0);
        let rough = if birch {
            0.84 - heights[i] * 0.10
        } else {
            0.94 - heights[i] * 0.08
        };
        (ao, rough)
    });
    (images.add(nor), images.add(arm))
}

/// Mappe normal + ARM per le chiome di latifoglia: curvatura morbida dei mazzetti e venature fini.
pub fn leaf_detail_maps(images: &mut Assets<Image>) -> (Handle<Image>, Handle<Image>) {
    let size = 256u32;
    let n = size as usize;
    let heights: Vec<f32> = crate::par::map(n, |y| {
        let v = y as f32 / size as f32;
        (0..n)
            .map(|x| {
                let u = x as f32 / size as f32;
                let cluster = periodic_fbm(u, v, 8, 503);
                let veins = periodic_noise(u, v, 48, 521);
                cluster * 0.72 + veins * 0.28
            })
            .collect::<Vec<f32>>()
    })
    .concat();
    let (nor, arm) = height_to_normal_arm(size, &heights, 2.8, |i, lap| {
        let ao = (0.88 - lap * 1.8 + heights[i] * 0.10).clamp(0.55, 1.0);
        let rough = 0.76 - heights[i] * 0.16;
        (ao, rough)
    });
    (images.add(nor), images.add(arm))
}

/// Mappe normal + ARM per il manto degli erbivori (`woolly = true` bioccoli di lana per le pecore,
/// `false` pelo corto per le mucche).
pub fn coat_detail_maps(
    images: &mut Assets<Image>,
    woolly: bool,
) -> (Handle<Image>, Handle<Image>) {
    let size = 256u32;
    let n = size as usize;
    let heights: Vec<f32> = crate::par::map(n, |y| {
        let v = y as f32 / size as f32;
        (0..n)
            .map(|x| {
                let u = x as f32 / size as f32;
                if woolly {
                    let (curl_a, _) = pebble_field(u, v, 20, 0.92, 701);
                    let (curl_b, _) = pebble_field(u, v, 36, 0.85, 733);
                    curl_a.max(curl_b * 0.8) * 0.65 + periodic_fbm(u, v, 24, 757) * 0.35
                } else {
                    periodic_fbm(u * 0.5, v, 32, 811) * 0.65 + periodic_noise(u, v, 64, 829) * 0.35
                }
            })
            .collect::<Vec<f32>>()
    })
    .concat();
    let strength = if woolly { 3.6 } else { 1.8 };
    let (nor, arm) = height_to_normal_arm(size, &heights, strength, |i, lap| {
        let ao = if woolly {
            (0.84 - lap * 2.1 + heights[i] * 0.14).clamp(0.52, 1.0)
        } else {
            (0.93 - lap * 1.1).clamp(0.72, 1.0)
        };
        let rough = if woolly {
            0.94 - heights[i] * 0.06
        } else {
            0.78 - heights[i] * 0.10
        };
        (ao, rough)
    });
    (images.add(nor), images.add(arm))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reduced_textures_come_from_the_half_folder() {
        let p = |s: &str, r| texture_path(s.to_string(), r);
        assert_eq!(
            p("textures/pbr/sand_diff.jpg", false),
            "textures/pbr/sand_diff.jpg"
        );
        assert_eq!(
            p("textures/pbr/sand_diff.jpg", true),
            "textures/pbr/half/sand_diff.jpg"
        );
        // Fuori dai materiali PBR non cambia nulla.
        assert_eq!(p("textures/capanna.png", true), "textures/capanna.png");
    }
}
