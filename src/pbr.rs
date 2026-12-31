//! Materiali PBR condivisi (ADR 0016): texture procedurali originali del progetto in `assets/textures/pbr/`.
//!
//! Ogni materiale ha colore, normal (convenzione OpenGL) e una mappa ARM (occlusione, ruvidità, metallo).
//! Le UV degli edifici sono in metri: `scale_m` dice quanti metri copre una ripetizione della texture.

use one_engine::asset::RenderAssetUsages;
use one_engine::image::{
    Image, ImageAddressMode, ImageFilterMode, ImageLoaderSettings, ImageSampler,
    ImageSamplerDescriptor,
};
use one_engine::math::Affine2;
use one_engine::prelude::*;
use one_engine::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use std::collections::HashMap;

/// Materiale di una parte di edificio.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Mat {
    /// Solo colori di vertice (tende, dettagli, ecc.).
    Plain,
    Plaster,
    Planks,
    Stone,
    Cliff,
    Tiles,
    Slate,
    Thatch,
    Glass,
    Cloth,
    Iron,
}

/// Tutti i materiali, nell'ordine in cui si generano le parti.
pub const MATS: [Mat; 11] = [
    Mat::Plain,
    Mat::Plaster,
    Mat::Planks,
    Mat::Stone,
    Mat::Cliff,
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

/// Materiali condivisi dagli edifici e dalle mura, con varianti asciutte permanenti per gli interni.
#[derive(Resource)]
pub struct PbrMaterials {
    map: HashMap<Mat, Handle<StandardMaterial>>,
    indoor_map: HashMap<Mat, Handle<StandardMaterial>>,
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
    #[allow(dead_code)]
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

    /// Variante per interni (pavimenti, scale, soffitti, mobili): resta sempre asciutta anche sotto la pioggia.
    pub fn get_indoor(&self, m: Mat) -> Handle<StandardMaterial> {
        self.indoor_map[&m].clone()
    }

    /// Applica una lieve umidità diffusa ai materiali esterni condivisi; la bagnatura direzionale,
    /// le colature sui muri e le pozzanghere sono calcolate per-pixel nello shader PBR di OneEngine
    /// così i sottogronda rivolti verso il basso restano opachi e asciutti.
    pub fn apply_wetness(&self, materials: &mut Assets<StandardMaterial>, wet: f32) {
        let w = wet.clamp(0.0, 1.0);
        for e in &self.dry {
            if let Some(mut mat) = materials.get_mut(&e.handle) {
                let k = 1.0 - w * e.darken * 0.28;
                mat.base_color = Color::srgb(e.rgb[0] * k, e.rgb[1] * k, e.rgb[2] * k);
                mat.perceptual_roughness = e.rough + (e.wet_rough - e.rough) * (w * 0.22);
                mat.reflectance = 0.5 + 0.08 * w;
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
        let mut indoor_map = HashMap::new();
        let mut dry = Vec::new();
        for (m, name, metres, rgb, darken, wet_rough) in [
            (Mat::Plaster, "plaster", 2.0, [1.0, 1.0, 1.0], 0.22, 0.52),
            (Mat::Planks, "planks", 1.8, [1.0, 1.0, 1.0], 0.30, 0.42),
            (Mat::Stone, "stone", 2.5, [1.0, 1.0, 1.0], 0.28, 0.38),
            (Mat::Cliff, "cliff", 3.6, [1.0, 1.0, 1.0], 0.30, 0.36),
            (Mat::Tiles, "tiles", 2.4, [1.0, 1.0, 1.0], 0.25, 0.34),
            (Mat::Slate, "slate", 3.0, [1.0, 1.0, 1.0], 0.26, 0.30),
            (Mat::Thatch, "thatch", 2.2, [1.0, 1.0, 1.0], 0.28, 0.62),
            (Mat::Cloth, "cloth", 1.3, [1.0, 1.0, 1.0], 0.24, 0.68),
            (Mat::Iron, "iron", 1.0, [0.32, 0.31, 0.32], 0.14, 0.26),
        ] {
            let scale = Vec2::splat(1.0 / metres);
            let mut mat = material(&server, name, scale);
            mat.base_color = Color::srgb(rgb[0], rgb[1], rgb[2]);
            if m == Mat::Cloth {
                mat.shading_domain = one_engine::render::ShadingDomain::Cloth;
                mat.sheen_strength = 0.42;
                mat.reflectance = 0.24;
            }
            let mut indoor_mat = mat.clone();
            indoor_mat.weather_exposed = false;
            let handle = materials.add(mat);
            let indoor_handle = materials.add(indoor_mat);
            dry.push(DryEntry {
                handle: handle.clone(),
                rgb,
                rough: 1.0,
                darken,
                wet_rough,
            });
            map.insert(m, handle);
            indoor_map.insert(m, indoor_handle);
        }
        map.insert(
            Mat::Plain,
            materials.add(StandardMaterial {
                perceptual_roughness: 0.9,
                ..default()
            }),
        );
        indoor_map.insert(
            Mat::Plain,
            materials.add(StandardMaterial {
                perceptual_roughness: 0.9,
                weather_exposed: false,
                ..default()
            }),
        );
        let glass = materials.add(glass_material());
        let mut indoor_glass = glass_material();
        indoor_glass.weather_exposed = false;
        map.insert(Mat::Glass, glass);
        indoor_map.insert(Mat::Glass, materials.add(indoor_glass));
        Self {
            map,
            indoor_map,
            dry,
        }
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

/// Texture PBR `(albedo, normal, arm)` fotografiche per sentieri di terra battuta, ghiaia e ciottoli.
pub fn dirt_textures(images: &mut Assets<Image>) -> (Handle<Image>, Handle<Image>, Handle<Image>) {
    let size = if REDUCED_TEXTURES.load(std::sync::atomic::Ordering::Relaxed) {
        512u32
    } else {
        1024u32
    };
    let n = size as usize;
    let rows = crate::par::map(n, |y| {
        let v = y as f32 / size as f32;
        let mut h_row = Vec::with_capacity(n);
        let mut col_row = Vec::with_capacity(n);
        let mut peb_row = Vec::with_capacity(n);
        for x in 0..n {
            let u = x as f32 / size as f32;
            let loam = periodic_fbm(u, v, 8, 101);
            let clods = periodic_fbm(u + 0.17, v + 0.29, 24, 211);
            let grit = periodic_fbm(u, v, 48, 307);
            let fine = periodic_noise(u, v, 192, 613);
            let micro_quartz = periodic_noise(u, v, 384, 727);
            let (peb_a, tint_a) = pebble_field(u, v, 18, 0.38, 911);
            let (peb_b, tint_b) = pebble_field(u, v, 38, 0.46, 1451);
            let (peb_c, tint_c) = pebble_field(u, v, 76, 0.50, 1777);
            let (peb, ptint) = if peb_a > peb_b * 0.76 && peb_a > peb_c * 0.52 {
                (peb_a, tint_a)
            } else if peb_b * 0.76 > peb_c * 0.52 {
                (peb_b * 0.76, tint_b)
            } else {
                (peb_c * 0.52, tint_c)
            };
            // Pagliuzze secche sottili sparse lungo il sentiero battuto.
            let twig_raw = periodic_noise(u + v * 0.35, v * 0.25, 96, 1901);
            let dry_straw = ((twig_raw - 0.87).max(0.0) * 7.5).min(1.0) * (1.0 - peb);

            let h = loam * 0.34
                + clods * 0.20
                + grit * 0.18
                + fine * 0.10
                + micro_quartz * 0.06
                + peb * 0.52
                + dry_straw * 0.08;
            let damp_soil = Vec3::new(0.36, 0.27, 0.18);
            let dry_loam = Vec3::new(0.55, 0.43, 0.30);
            let mut soil = damp_soil.lerp(
                dry_loam,
                (loam * 0.58 + clods * 0.24 + grit * 0.18).clamp(0.0, 1.0),
            ) * (0.86 + 0.20 * fine + 0.08 * micro_quartz);
            soil = soil.lerp(Vec3::new(0.58, 0.49, 0.32), dry_straw * 0.45);
            let stone = Vec3::new(0.53, 0.50, 0.45) * (0.86 + 0.22 * ptint) * (0.92 + 0.14 * fine);
            let peb_mask = (peb * 1.48).clamp(0.0, 1.0);
            let rim_ao = 1.0 - 0.25 * (1.0 - (peb - 0.20).abs() * 4.8).clamp(0.0, 1.0);
            let c = soil.lerp(stone, peb_mask * 0.88) * rim_ao;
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
    let (nor_img, arm_img) = height_to_normal_arm(size, &heights, 6.2, |i, lap| {
        let ao = (0.89 - lap * 2.5).clamp(0.42, 1.0);
        let rough = 0.92 - pebbles[i] * 0.26 - heights[i] * 0.06;
        (ao, rough)
    });
    let diff_h = images.add(build_mipmapped_image(size, diff, true, false));
    let nor_h = images.add(nor_img);
    let arm_h = images.add(arm_img);
    (diff_h, nor_h, arm_h)
}

/// Materiale PBR ad alto dettaglio per i sentieri di terra battuta con ghiaia e ciottoli incassati.
#[allow(dead_code)]
pub fn dirt_material(images: &mut Assets<Image>, uv_scale: Vec2) -> StandardMaterial {
    let (diff_h, nor_h, arm_h) = dirt_textures(images);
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

/// Atlante botanico procedurale 1024×1024 a 4 quadranti di rametti fogliari ramificati di
/// latifoglia (querce, faggi e betulle): rametti legnosi secondari, piccioli sottili, 24–26 foglie
/// medio-piccole orientate su piani diversi con lobi/seghettature, nervature pennate, normal e ARM.
pub fn oak_sprig_maps(images: &mut Assets<Image>) -> (Handle<Image>, Handle<Image>, Handle<Image>) {
    let size = if REDUCED_TEXTURES.load(std::sync::atomic::Ordering::Relaxed) {
        512u32
    } else {
        1024u32
    };
    let n = size as usize;
    // Ogni quadrante `(qx, qy)` in 0..2 × 0..2 contiene un rametto ramificato `(lu in -1..1, stem_t in 0..1)`.
    let rows = crate::par::map(n, |y| {
        let gv = y as f32 / size as f32;
        let qy = usize::from(gv >= 0.5);
        let lv = (gv - qy as f32 * 0.5) * 2.0; // 0 = punta in alto, 1 = base del rametto
        let stem_t = 1.0 - lv; // 0 = base, 1 = punta
        let mut col_row = Vec::with_capacity(n);
        let mut h_row = Vec::with_capacity(n);

        for x in 0..n {
            let gu = x as f32 / size as f32;
            let qx = usize::from(gu >= 0.5);
            let q_idx = qy * 2 + qx;
            let variant = q_idx as f32;
            // Quadranti 0 e 3: foglia ovata-seghettata fine (betulla/faggio); 1 e 2: foglia lobata di quercia.
            let is_serrated = q_idx == 0 || q_idx == 3;
            let lu = ((gu - qx as f32 * 0.5) * 2.0) * 2.0 - 1.0; // -1..+1

            let mut best_a = 0.0f32;
            // Colore di fondo neutro clorofilliano per evitare aloni scuri o bianchi nei mipmap lontani.
            let mut best_col = Vec3::new(0.18, 0.30, 0.10);
            let mut best_h = 0.0f32;

            let main_x = |t: f32| -> f32 {
                (t * 4.8 + variant * 1.7).sin() * 0.055 * t
                    + (t * 13.0 + variant * 2.9).sin() * 0.014 * t
            };

            // 1. Rametto legnoso principale nodoso.
            if stem_t < 0.89 {
                let sx = main_x(stem_t);
                let stem_w = 0.016 * (1.0 - stem_t * 0.68);
                let d_stem = (lu - sx).abs();
                if d_stem < stem_w {
                    let profile = (1.0 - (d_stem / stem_w).powi(2)).sqrt();
                    let bark_ring = ((stem_t * 72.0 + variant).sin() * 0.5 + 0.5) * 0.12;
                    best_a = 1.0;
                    best_h = 0.34 + 0.22 * profile;
                    best_col = Vec3::new(0.26, 0.19, 0.12) * (0.76 + 0.28 * profile + bark_ring);
                }
            }

            // Definizione dei 4 assi legnosi del rametto: `(x0, y0, angolo, lunghezza)`
            // (0 = asse centrale, 1..=3 = 3 rametti secondari laterali alternati).
            let shoots: [(f32, f32, f32, f32); 4] = [
                (0.0, 0.04, 0.0, 0.86),
                (main_x(0.18), 0.18, -0.66 + (variant - 1.5) * 0.05, 0.52),
                (main_x(0.36), 0.36, 0.64 - (variant - 1.5) * 0.04, 0.48),
                (main_x(0.56), 0.56, -0.56 + (variant - 1.5) * 0.05, 0.38),
            ];

            // Disegna i 3 rametti legnosi secondari.
            for &(sx0, sy0, sang, slen) in &shoots[1..] {
                let (ssa, sca) = sang.sin_cos();
                let dx = lu - sx0;
                let dy = stem_t - sy0;
                let along_s = dx * ssa + dy * sca;
                let across_s = dx * sca - dy * ssa;
                if along_s >= 0.0 && along_s <= slen {
                    let st = along_s / slen;
                    let curve_off = (st * 3.4 + variant).sin() * 0.018 * st;
                    let sw = 0.0105 * (1.0 - st * 0.65);
                    let ds = (across_s - curve_off).abs();
                    if ds < sw {
                        let prof = (1.0 - (ds / sw).powi(2)).sqrt();
                        let h_s = 0.32 + 0.20 * prof;
                        if h_s > best_h {
                            best_a = 1.0;
                            best_h = h_s;
                            best_col = Vec3::new(0.27, 0.20, 0.13) * (0.78 + 0.26 * prof);
                        }
                    }
                }
            }

            // 2. 25 foglie botaniche medio-piccole (~9-13 cm nel mondo) distribuite sui 4 rametti:
            //    9 sull'asse principale + 6 + 6 + 4 sui tre rametti laterali.
            let counts = [9usize, 6, 6, 4];
            let mut leaf_id = 0usize;
            for (si, &(sx0, sy0, sang, slen)) in shoots.iter().enumerate() {
                let cnt = counts[si];
                for k in 0..cnt {
                    let fk = k as f32;
                    let fl = leaf_id as f32;
                    leaf_id += 1;

                    let t_on_shoot = if k + 1 == cnt {
                        0.97
                    } else {
                        0.16 + (fk / (cnt.saturating_sub(1)) as f32) * 0.76
                    };

                    let (ax, ay) = if si == 0 {
                        let ty = sy0 + t_on_shoot * slen;
                        (main_x(ty), ty)
                    } else {
                        let (ssa, sca) = sang.sin_cos();
                        let along_s = t_on_shoot * slen;
                        let curve_off = (t_on_shoot * 3.4 + variant).sin() * 0.018 * t_on_shoot;
                        (
                            sx0 + ssa * along_s + sca * curve_off,
                            sy0 + sca * along_s - ssa * curve_off,
                        )
                    };

                    let is_apical = k + 1 == cnt;
                    let side = if is_apical {
                        0.0
                    } else if (k + si) % 2 == 0 {
                        -1.0
                    } else {
                        1.0
                    };
                    let leaf_ang = sang
                        + if is_apical {
                            ((fl * 1.7 + variant).sin()) * 0.14
                        } else {
                            side * (0.76 - t_on_shoot * 0.20)
                                + (fl * 2.7 + variant * 1.3).sin() * 0.14
                        };

                    let size_jit = 0.86 + 0.26 * ((fl * 3.9 + variant * 2.1).cos() * 0.5 + 0.5);
                    let base_len = if si == 0 { 0.225 } else { 0.188 };
                    let leaf_len = base_len * (1.04 - t_on_shoot * 0.22) * size_jit;
                    let leaf_wid = leaf_len * if is_serrated { 0.44 } else { 0.50 };
                    let petiole = 0.022 * size_jit;

                    let dx = lu - ax;
                    let dy = stem_t - ay;
                    let (sa, ca) = leaf_ang.sin_cos();
                    let along_raw = dx * sa + dy * ca;
                    let across_raw = dx * ca - dy * sa;

                    if along_raw < -0.005 || along_raw > petiole + leaf_len * 1.04 {
                        continue;
                    }

                    // Picciolo sottile che unisce la foglia al rametto.
                    if along_raw <= petiole + 0.010 && across_raw.abs() < 0.0055 && 0.38 > best_h {
                        best_a = best_a.max(0.95);
                        best_h = 0.38;
                        best_col = Vec3::new(0.26, 0.30, 0.13);
                    }

                    let along = along_raw - petiole;
                    if along < 0.0 || along > leaf_len {
                        continue;
                    }
                    let s = along / leaf_len;
                    // Leggera curvatura organica della nervatura centrale.
                    let bend = ((fl * 2.1 + variant).sin()) * 0.016 * leaf_len * (s * s);
                    let across = across_raw - bend;

                    let half_w = if is_serrated {
                        // Foglia ovata-acuminata con fine seghettatura marginale (betulla/faggio).
                        let env = (s * std::f32::consts::PI).sin().powf(0.62) * (1.08 - 0.32 * s);
                        let teeth = 1.0 + 0.075 * (s * std::f32::consts::TAU * 9.0).sin();
                        (leaf_wid * env * teeth).max(0.003)
                    } else {
                        // Foglia obovata con 4-5 paia di lobi arrotondati di quercia.
                        let env = (s * std::f32::consts::PI).sin().powf(0.66) * (0.74 + 0.40 * s);
                        let lobes = 1.0 + 0.23 * (s * std::f32::consts::TAU * 4.0).cos();
                        (leaf_wid * env * lobes).max(0.003)
                    };

                    let aw = across.abs();
                    if aw <= half_w {
                        let edge = ((half_w - aw) / 0.009).clamp(0.0, 1.0);
                        let norm_w = (aw / half_w).clamp(0.0, 1.0);
                        let midrib = (-aw / 0.0065).exp();
                        let vein_phase = (s * 24.0 - norm_w * 5.2).sin().abs();
                        let sec_vein = (1.0 - vein_phase).powi(5) * (1.0 - norm_w * norm_w);
                        let blade_dome = (1.0 - norm_w * norm_w).sqrt();
                        // Altezza stratificata per foglia così le foglie superiori sormontano nettamente le inferiori.
                        let layer_bias = ((fl * 1.618).fract()) * 0.14;
                        let h_leaf =
                            0.42 + layer_bias + 0.26 * blade_dome + 0.13 * midrib + 0.06 * sec_vein
                                - 0.04 * s;

                        // Riflettanza clorofilliana fotografica (verde bosco/oliva naturale, mai fluo!):
                        // foglie basali mature più scure, germogli apicali leggermente più caldi/dorati.
                        let hue_v = (fl * 1.93 + variant * 2.71).sin() * 0.5 + 0.5;
                        let apical_warm = t_on_shoot * 0.35;
                        let base_green = Vec3::new(
                            0.14 + hue_v * 0.09 + apical_warm * 0.05,
                            0.27 + hue_v * 0.10 + apical_warm * 0.05,
                            0.08 + hue_v * 0.04,
                        );
                        let tip_green = Vec3::new(
                            0.22 + hue_v * 0.11 + apical_warm * 0.06,
                            0.38 + hue_v * 0.11 + apical_warm * 0.05,
                            0.11 + hue_v * 0.04,
                        );
                        let mut c = base_green.lerp(tip_green, s * 0.85);
                        c = c.lerp(
                            Vec3::new(0.32, 0.45, 0.16),
                            (midrib * 0.50 + sec_vein * 0.28).clamp(0.0, 0.68),
                        );
                        // Sottile auto-ombra se sotto un'altra foglia vicina + bombatura lamina.
                        c *= 0.82 + 0.22 * blade_dome;

                        if h_leaf > best_h + 0.015 || best_a < 0.15 {
                            best_a = best_a.max(edge);
                            best_h = h_leaf;
                            best_col = c;
                        }
                    }
                }
            }

            h_row.push(best_h);
            col_row.push([
                (best_col.x.clamp(0.0, 1.0) * 255.0) as u8,
                (best_col.y.clamp(0.0, 1.0) * 255.0) as u8,
                (best_col.z.clamp(0.0, 1.0) * 255.0) as u8,
                (best_a.clamp(0.0, 1.0) * 255.0) as u8,
            ]);
        }
        (h_row, col_row)
    });
    let mut heights = Vec::with_capacity(n * n);
    let mut diff = Vec::with_capacity(n * n);
    for (hr, cr) in rows {
        heights.extend(hr);
        diff.extend(cr);
    }
    let (mut nor_img, mut arm_img) = height_to_normal_arm(size, &heights, 4.4, |i, lap| {
        let ao = (0.84 - lap * 2.1 + heights[i] * 0.14).clamp(0.48, 1.0);
        let rough = 0.66 - heights[i] * 0.14;
        (ao, rough)
    });
    let mut diff_img = build_mipmapped_image(size, diff, true, false);
    for img in [&mut diff_img, &mut nor_img, &mut arm_img] {
        img.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
            address_mode_u: ImageAddressMode::ClampToEdge,
            address_mode_v: ImageAddressMode::ClampToEdge,
            mag_filter: ImageFilterMode::Linear,
            min_filter: ImageFilterMode::Linear,
            mipmap_filter: ImageFilterMode::Linear,
            anisotropy_clamp: 16,
            ..Default::default()
        });
    }
    (
        images.add(diff_img),
        images.add(nor_img),
        images.add(arm_img),
    )
}

fn periodic_noise2(u: f32, v: f32, px: i32, py: i32, seed: u32) -> f32 {
    let cell = |ix: i32, iy: i32| -> f32 {
        let wx = ix.rem_euclid(px) as u32;
        let wy = iy.rem_euclid(py) as u32;
        let mut h = wx
            .wrapping_mul(374_761_393)
            .wrapping_add(wy.wrapping_mul(668_265_263))
            .wrapping_add(seed.wrapping_mul(2_246_822_519));
        h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
        ((h ^ (h >> 16)) & 0x00FF_FFFF) as f32 / 16_777_215.0
    };
    let x = u * px as f32;
    let y = v * py as f32;
    let x0 = x.floor() as i32;
    let y0 = y.floor() as i32;
    let fx = x - x0 as f32;
    let fy = y - y0 as f32;
    let sx = fx * fx * (3.0 - 2.0 * fx);
    let sy = fy * fy * (3.0 - 2.0 * fy);
    let a = cell(x0, y0) + (cell(x0 + 1, y0) - cell(x0, y0)) * sx;
    let b = cell(x0, y0 + 1) + (cell(x0 + 1, y0 + 1) - cell(x0, y0 + 1)) * sx;
    a + (b - a) * sy
}

/// Mappe albedo + normal + ARM 1024×1024 ad alta definizione per cortecce di latifoglia
/// (`birch = true` corteccia papiracea di betulla bianca con sottili lenticelle orizzontali e
/// cicatrici a rombo senza cuciture, `false` placche verticali fessurate di quercia antica).
pub fn bark_detail_maps(
    images: &mut Assets<Image>,
    birch: bool,
) -> (Handle<Image>, Handle<Image>, Handle<Image>) {
    let size = if REDUCED_TEXTURES.load(std::sync::atomic::Ordering::Relaxed) {
        512u32
    } else {
        1024u32
    };
    let n = size as usize;
    let rows = crate::par::map(n, |y| {
        let v = y as f32 / size as f32;
        let mut h_row = Vec::with_capacity(n);
        let mut c_row = Vec::with_capacity(n);
        for x in 0..n {
            let u = x as f32 / size as f32;
            let (h, col) = if birch {
                let peel = periodic_noise2(u, v, 7, 16, 205) * 0.58
                    + periodic_noise2(u, v, 14, 36, 211) * 0.42;
                let fine_stripes = periodic_noise2(u, v, 4, 180, 217);
                // Lenticelle orizzontali sottili e nitide (trattini di 1-3 mm tipici di Betula pendula,
                // non grandi macchie ovali sfocate!).
                let slit_a = periodic_noise2(u, v, 9, 168, 223);
                let slit_b = periodic_noise2(u, v, 18, 280, 229);
                let lenticel = ((slit_a * 0.55 + slit_b * 0.45 - 0.72).max(0.0) * 4.8).min(1.0);
                // Rare cicatrici romboidali scure dove antichi rametti si sono staccati.
                let scar_raw = periodic_noise2(u, v, 6, 14, 233)
                    * periodic_noise2(u + 0.13, v + 0.29, 12, 28, 237);
                let knot = ((scar_raw - 0.62).max(0.0) * 4.6).min(1.0);
                let grain = periodic_fbm(u, v, 48, 239);
                let moss = (periodic_fbm(u, v, 7, 251) - 0.67).max(0.0) * 2.3;
                let h = (0.68 + peel * 0.16 + fine_stripes * 0.08 + grain * 0.10
                    - lenticel * 0.36
                    - knot * 0.52)
                    .clamp(0.0, 1.0);
                let cream_bark = Vec3::new(0.84, 0.81, 0.76)
                    .lerp(Vec3::new(0.93, 0.91, 0.87), peel)
                    .lerp(Vec3::new(0.82, 0.72, 0.63), (1.0 - peel).powi(3) * 0.35)
                    * (0.93 + 0.10 * fine_stripes + 0.08 * grain);
                let dark_knot = Vec3::new(0.16, 0.14, 0.12);
                let lichen = Vec3::new(0.39, 0.44, 0.30);
                let c = cream_bark
                    .lerp(dark_knot, (lenticel * 0.82 + knot).clamp(0.0, 0.94))
                    .lerp(lichen, (moss * 0.32).clamp(0.0, 0.42));
                (h, c)
            } else {
                let warp = (periodic_noise2(u, v, 8, 4, 307) - 0.5) * 0.065;
                let furrow_a = periodic_noise2(u + warp, v, 20, 4, 311);
                let furrow_b = periodic_noise2(u - warp * 0.5, v, 40, 8, 317);
                let plate = ((furrow_a * 0.66 + furrow_b * 0.34) * std::f32::consts::PI * 2.0)
                    .sin()
                    .abs()
                    .powf(0.58);
                let scales = periodic_noise2(u, v, 48, 24, 331);
                let micro = periodic_fbm(u, v, 64, 337);
                let moss =
                    (periodic_fbm(u, v, 8, 359) - 0.62).max(0.0) * 2.4 * (1.0 - plate * 0.65);
                let h = (plate * 0.64 + scales * 0.20 + micro * 0.16).clamp(0.0, 1.0);
                let deep = Vec3::new(0.16, 0.12, 0.09);
                let crest = Vec3::new(0.45, 0.36, 0.27);
                let weathered_grey = Vec3::new(0.43, 0.41, 0.37);
                let mut c = deep.lerp(crest, (plate * 0.78 + scales * 0.22).clamp(0.0, 1.0));
                c = c.lerp(weathered_grey, (plate * scales * 0.42).clamp(0.0, 0.38));
                c *= 0.88 + 0.22 * micro;
                c = c.lerp(Vec3::new(0.30, 0.38, 0.20), (moss * 0.45).clamp(0.0, 0.52));
                (h, c)
            };
            h_row.push(h);
            c_row.push([
                (col.x.clamp(0.0, 1.0) * 255.0) as u8,
                (col.y.clamp(0.0, 1.0) * 255.0) as u8,
                (col.z.clamp(0.0, 1.0) * 255.0) as u8,
                255,
            ]);
        }
        (h_row, c_row)
    });
    let mut heights = Vec::with_capacity(n * n);
    let mut diff = Vec::with_capacity(n * n);
    for (hr, cr) in rows {
        heights.extend(hr);
        diff.extend(cr);
    }
    let strength = if birch { 4.2 } else { 7.4 };
    let (nor, arm) = height_to_normal_arm(size, &heights, strength, |i, lap| {
        let ao = (0.88 - lap * 2.8 + heights[i] * 0.12).clamp(0.34, 1.0);
        let rough = if birch {
            0.78 - heights[i] * 0.12
        } else {
            0.92 - heights[i] * 0.10
        };
        (ao, rough)
    });
    let diff_img = build_mipmapped_image(size, diff, true, false);
    (images.add(diff_img), images.add(nor), images.add(arm))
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
