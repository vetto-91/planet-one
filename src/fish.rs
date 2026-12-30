//! I pesci del laghetto (segnalazione 2026-11-28_20-45-14: «sembrano dei girini giganti: servono
//! pinne, coda, branchie, occhi, bocca, squame»). Il corpo è costruito qui ad anelli, affusolato e
//! compresso ai fianchi, con i colori della specie sui vertici (dorso scuro, ventre chiaro, macchie o
//! bande) e una texture di squame generata all'avvio; la coda forcuta batte, ci sono pinna dorsale e
//! pettorali, gli occhi, l'opercolo delle branchie e la bocca. Quattro specie: trote, persici, carpe
//! e piccole alborelle in gruppo.

use crate::scene::SceneNode;
use one_engine::asset::RenderAssetUsages;
use one_engine::image::{ImageAddressMode, ImageSampler, ImageSamplerDescriptor};
use one_engine::mesh::{Indices, PrimitiveTopology};
use one_engine::prelude::*;
use one_engine::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use std::f32::consts::{PI, TAU};

/// Un pesce: gira attorno al centro del laghetto a una sua quota.
#[derive(Component)]
pub struct Fish {
    center: Vec2,
    radius: f32,
    level: f32,
    speed: f32,
    phase: f32,
}

/// La coda, che batte.
#[derive(Component)]
struct FishTail {
    phase: f32,
    rate: f32,
}

/// Colori di una specie (sRGB 0..1).
#[derive(Clone, Copy)]
struct Species {
    back: [f32; 3],
    belly: [f32; 3],
    fins: [f32; 3],
    /// 0 niente, 1 macchie scure (trota), 2 bande verticali (persico).
    pattern: u8,
    /// Quanto è alto il corpo rispetto alla lunghezza (carpa più alta, alborella più sottile).
    depth: f32,
}

const SPECIES: [Species; 4] = [
    // Trota: dorso oliva, ventre chiaro, punteggiata.
    Species {
        back: [0.24, 0.29, 0.17],
        belly: [0.86, 0.83, 0.74],
        fins: [0.45, 0.42, 0.3],
        pattern: 1,
        depth: 0.15,
    },
    // Persico: verde giallo a bande scure, pinne arancioni.
    Species {
        back: [0.36, 0.42, 0.16],
        belly: [0.92, 0.86, 0.6],
        fins: [0.92, 0.45, 0.14],
        pattern: 2,
        depth: 0.17,
    },
    // Carpa: bronzo dorato.
    Species {
        back: [0.42, 0.3, 0.13],
        belly: [0.92, 0.8, 0.48],
        fins: [0.55, 0.34, 0.18],
        pattern: 0,
        depth: 0.19,
    },
    // Alborella: piccola e argentata.
    Species {
        back: [0.38, 0.45, 0.5],
        belly: [0.93, 0.94, 0.96],
        fins: [0.75, 0.78, 0.8],
        pattern: 0,
        depth: 0.12,
    },
];

/// Meshes e materiali, uno per specie.
#[derive(Resource)]
pub struct FishKit {
    bodies: Vec<Handle<Mesh>>,
    tails: Vec<Handle<Mesh>>,
    eye: Handle<Mesh>,
    skin: Handle<StandardMaterial>,
    fin: Handle<StandardMaterial>,
    dark: Handle<StandardMaterial>,
}

fn hash(i: u32, salt: u32) -> f32 {
    let mut x = i.wrapping_mul(0x9E37_79B9) ^ salt.wrapping_mul(0x85EB_CA6B);
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B_3C6D);
    x ^= x >> 12;
    (x & 0xFFFF) as f32 / 65536.0
}

/// Colore sRGB → lineare, come vuole l'attributo `COLOR` delle mesh (prima i pesci venivano pallidi).
fn linear(c: [f32; 3]) -> [f32; 4] {
    [c[0].powf(2.2), c[1].powf(2.2), c[2].powf(2.2), 1.0]
}

fn mix(a: [f32; 3], b: [f32; 3], k: f32) -> [f32; 3] {
    [
        a[0] + (b[0] - a[0]) * k,
        a[1] + (b[1] - a[1]) * k,
        a[2] + (b[2] - a[2]) * k,
    ]
}

/// Mezza altezza e mezza larghezza del corpo a `t` (0 coda, 1 muso), per lunghezza 1.
pub fn section(t: f32, depth: f32) -> (f32, f32) {
    // Pieno verso il davanti, stretto al peduncolo della coda, arrotondato al muso.
    let f = (PI * t.powf(0.75)).sin().max(0.0).powf(0.7);
    // Il peduncolo della coda si stringe ancora, prima della pinna.
    let f = f * (0.35 + 0.65 * (t / 0.2).clamp(0.0, 1.0));
    (depth * f + 0.018, depth * 0.48 * f + 0.012)
}

/// Il corpo: anelli lungo z (−0,5 coda, +0,5 muso), colori sui vertici, UV per le squame.
fn body_mesh(sp: &Species, seed: u32) -> Mesh {
    const RINGS: usize = 26;
    const SIDES: usize = 18;
    let (mut pos, mut col, mut uv, mut idx) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for r in 0..=RINGS {
        let t = r as f32 / RINGS as f32;
        let (h, w) = section(t, sp.depth);
        let z = t - 0.5;
        for s in 0..SIDES {
            let a = s as f32 / SIDES as f32 * TAU;
            let (x, y) = (a.cos() * w, a.sin() * h);
            pos.push([x, y, z]);
            // Squame: dodici file attorno, una trentina lungo il corpo (più fitte diventavano righe).
            uv.push([s as f32 / SIDES as f32 * 3.0, t * 8.0]);
            // Dorso scuro sopra, ventre chiaro sotto, con una linea laterale.
            let up = (a.sin() * 0.5 + 0.5).powf(1.4);
            let mut c = mix(sp.belly, sp.back, up);
            let lateral = (a.sin()).abs() < 0.08 && t > 0.15 && t < 0.85;
            if lateral {
                c = mix(c, sp.back, 0.5);
            }
            match sp.pattern {
                1 if up > 0.35 && hash(r as u32 * 31 + s as u32, seed) > 0.8 => {
                    c = mix(c, [0.08, 0.07, 0.06], 0.75);
                }
                2 if ((t * 7.0).fract() < 0.28) && up > 0.3 && t > 0.2 && t < 0.85 => {
                    c = mix(c, [0.1, 0.12, 0.05], 0.6);
                }
                _ => {}
            }
            // Bocca e opercolo delle branchie, più scuri.
            if t > 0.965 && a.sin() < 0.1 {
                c = mix(c, [0.12, 0.06, 0.05], 0.8);
            }
            if (t - 0.82).abs() < 0.012 && a.sin() > -0.6 {
                c = mix(c, [0.1, 0.08, 0.06], 0.65);
            }
            col.push(linear(c));
        }
    }
    for r in 0..RINGS as u32 {
        for s in 0..SIDES as u32 {
            let a = r * SIDES as u32 + s;
            let b = r * SIDES as u32 + (s + 1) % SIDES as u32;
            let (c, d) = (a + SIDES as u32, b + SIDES as u32);
            idx.extend([a, c, b, b, c, d]);
        }
    }
    // Muso e peduncolo chiusi.
    for (ring, z, flip) in [(RINGS as u32, 0.5 + 0.012, false), (0u32, -0.5, true)] {
        let tip = pos.len() as u32;
        pos.push([0.0, 0.0, z]);
        uv.push([0.0, 0.0]);
        let c = col[(ring as usize) * SIDES];
        col.push(c);
        for s in 0..SIDES as u32 {
            let a = ring * SIDES as u32 + s;
            let b = ring * SIDES as u32 + (s + 1) % SIDES as u32;
            if flip {
                idx.extend([tip, a, b]);
            } else {
                idx.extend([tip, b, a]);
            }
        }
    }
    // Pinna dorsale e pettorali: lamine sottili (materiale a due facce, colore delle pinne).
    let fin = linear(sp.fins);
    let mut lamina = |pos: &mut Vec<[f32; 3]>,
                      col: &mut Vec<[f32; 4]>,
                      uv: &mut Vec<[f32; 2]>,
                      pts: &[[f32; 3]]| {
        let base = pos.len() as u32;
        for p in pts {
            pos.push(*p);
            col.push(fin);
            uv.push([0.0, 0.0]);
        }
        for k in 1..pts.len() as u32 - 1 {
            idx.extend([base, base + k, base + k + 1]);
        }
    };
    let (h55, _) = section(0.55, sp.depth);
    let (h40, _) = section(0.4, sp.depth);
    lamina(
        &mut pos,
        &mut col,
        &mut uv,
        &[
            [0.0, h40 * 0.9, -0.1],
            [0.0, h55 * 0.95, 0.08],
            [0.0, h55 + sp.depth * 0.7, 0.0],
            [0.0, h40 + sp.depth * 0.35, -0.12],
        ],
    );
    let (h75, w75) = section(0.75, sp.depth);
    for s in [-1.0f32, 1.0] {
        lamina(
            &mut pos,
            &mut col,
            &mut uv,
            &[
                [s * w75 * 0.9, -h75 * 0.45, 0.27],
                [s * (w75 + 0.09), -h75 * 0.75, 0.16],
                [s * w75 * 0.8, -h75 * 0.55, 0.18],
            ],
        );
    }
    let mut m = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    );
    m.insert_attribute(Mesh::ATTRIBUTE_POSITION, pos);
    m.insert_attribute(Mesh::ATTRIBUTE_UV_0, uv);
    m.insert_attribute(Mesh::ATTRIBUTE_COLOR, col);
    m.insert_indices(Indices::U32(idx));
    m.compute_smooth_normals();
    m
}

/// La coda forcuta, nel piano y-z, dal peduncolo (z = 0) all'indietro.
fn tail_mesh(sp: &Species) -> Mesh {
    let d = sp.depth * 1.9;
    let pts: [[f32; 3]; 6] = [
        [0.0, 0.0, 0.02],
        [0.0, d * 0.35, -0.02],
        [0.0, d, -0.24],
        [0.0, d * 0.15, -0.14],
        [0.0, -d, -0.24],
        [0.0, -d * 0.35, -0.02],
    ];
    let c = linear(sp.fins);
    let idx: Vec<u32> = vec![0, 1, 2, 0, 2, 3, 0, 3, 4, 0, 4, 5];
    let mut m = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    );
    m.insert_attribute(Mesh::ATTRIBUTE_POSITION, pts.to_vec());
    m.insert_attribute(Mesh::ATTRIBUTE_UV_0, vec![[0.0f32, 0.0]; 6]);
    m.insert_attribute(Mesh::ATTRIBUTE_COLOR, vec![c; 6]);
    // La coda sta nel piano y-z: la normale è x (materiale a due facce).
    m.insert_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[1.0f32, 0.0, 0.0]; 6]);
    m.insert_indices(Indices::U32(idx));
    m
}

/// Texture delle squame: archi sovrapposti, chiari al centro e scuri sul bordo (si ripete).
fn scales_image() -> Image {
    const N: u32 = 64;
    let mut data = Vec::with_capacity((N * N * 4) as usize);
    for y in 0..N {
        for x in 0..N {
            // Una squama ogni 16 px, a file sfalsate.
            let row = y / 16;
            let sx = ((x + row * 8) % 16) as f32 - 8.0;
            let sy = (y % 16) as f32;
            // Mezzo cerchio di raggio 8 px: bordo scuro, centro chiaro; le file si sovrappongono.
            let r = (sx * sx + sy * sy).sqrt() / 8.0;
            let rim = (1.0 - ((r - 1.0).abs() * 6.0).min(1.0)).max(0.0);
            let v = if r <= 1.0 {
                (1.0 - r * 0.25 - rim * 0.5).clamp(0.45, 1.0)
            } else {
                0.8
            };
            let b = (v * 255.0) as u8;
            data.extend_from_slice(&[b, b, b, 255]);
        }
    }
    let mut img = Image::new(
        Extent3d {
            width: N,
            height: N,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    );
    img.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        ..ImageSamplerDescriptor::linear()
    });
    img
}

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
) {
    let scales = images.add(scales_image());
    commands.insert_resource(FishKit {
        bodies: SPECIES
            .iter()
            .enumerate()
            .map(|(i, sp)| meshes.add(body_mesh(sp, i as u32 * 7 + 3)))
            .collect(),
        tails: SPECIES.iter().map(|sp| meshes.add(tail_mesh(sp))).collect(),
        eye: meshes.add(Sphere::new(1.0).mesh().uv(10, 8)),
        skin: materials.add(StandardMaterial {
            base_color_texture: Some(scales),
            perceptual_roughness: 0.4,
            reflectance: 0.45,
            double_sided: true,
            cull_mode: None,
            ..default()
        }),
        // Opache: semitrasparenti, sott'acqua finivano dietro la superficie del laghetto.
        fin: materials.add(StandardMaterial {
            perceptual_roughness: 0.5,
            double_sided: true,
            cull_mode: None,
            ..default()
        }),
        dark: materials.add(StandardMaterial {
            base_color: Color::srgb(0.02, 0.02, 0.02),
            perceptual_roughness: 0.1,
            reflectance: 0.8,
            ..default()
        }),
    });
}

/// Sistema: i pesci nel laghetto, una volta per scena (quando c'è il terreno della regione).
fn spawn_fish(
    mut commands: Commands,
    kit: Option<Res<FishKit>>,
    field: Option<Res<crate::terrain::TerrainField>>,
    fish: Query<(), With<Fish>>,
) {
    let (Some(kit), Some(field)) = (kit, field) else {
        return;
    };
    if !field.is_current() || !fish.is_empty() {
        return;
    }
    let Some((center, radius, level)) = field.lake() else {
        return;
    };
    // Sette grandi (trote, persici, carpe, lunghi 35-50 cm) e dieci alborelle di 12-18 cm, a gruppi.
    let mut list: Vec<(usize, f32, f32, f32)> = (0..7u32)
        .map(|i| {
            let k = i as f32;
            (
                (i % 3) as usize,
                0.35 + hash(i, 1) * 0.15,
                0.3 + 0.08 * k,
                0.35 + k * 0.06,
            )
        })
        .collect();
    for i in 0..10u32 {
        let group = (i / 4) as f32;
        list.push((
            3,
            0.12 + hash(i, 2) * 0.06,
            0.45 + group * 0.12 + hash(i, 3) * 0.04,
            0.55 + group * 0.05,
        ));
    }
    for (i, (species, size, ring, speed)) in list.into_iter().enumerate() {
        let k = i as f32;
        // Le alborelle di un gruppo nuotano vicine: fase quasi uguale.
        let phase = if species == 3 {
            (i / 4) as f32 * 2.1 + hash(i as u32, 4) * 0.35
        } else {
            k * 2.4
        };
        let (_, w) = section(0.88, SPECIES[species].depth);
        let (h, _) = section(0.88, SPECIES[species].depth);
        commands
            .spawn((
                SceneNode,
                Fish {
                    center,
                    radius: radius * ring.min(0.9),
                    level: level - 0.12 - (i % 5) as f32 * 0.04,
                    speed,
                    phase,
                },
                Mesh3d(kit.bodies[species].clone()),
                MeshMaterial3d(kit.skin.clone()),
                Transform::from_xyz(center.x, level - 0.3, center.y).with_scale(Vec3::splat(size)),
                one_engine::light::NotShadowCaster,
            ))
            .with_children(|p| {
                p.spawn((
                    FishTail {
                        phase,
                        rate: 7.0 + speed * 6.0,
                    },
                    Mesh3d(kit.tails[species].clone()),
                    MeshMaterial3d(kit.fin.clone()),
                    Transform::from_xyz(0.0, 0.0, -0.5),
                    one_engine::light::NotShadowCaster,
                ));
                for s in [-1.0f32, 1.0] {
                    p.spawn((
                        Mesh3d(kit.eye.clone()),
                        MeshMaterial3d(kit.dark.clone()),
                        Transform::from_xyz(s * w * 0.92, h * 0.25, 0.38)
                            .with_scale(Vec3::splat(0.022)),
                        one_engine::light::NotShadowCaster,
                    ));
                }
            });
    }
    info!(
        "[ANIMALI] pesci nel laghetto: 17 (4 specie), centro ({:.1}, {:.1}), raggio {radius:.1}, acqua a {level:.2}",
        center.x, center.y
    );
}

/// Sistema: i pesci girano nel laghetto, il corpo ondeggia e la coda batte.
fn swim(
    time: Res<Time>,
    mut fish: Query<(&Fish, &mut Transform), Without<FishTail>>,
    mut tails: Query<(&FishTail, &mut Transform), Without<Fish>>,
) {
    let now = time.elapsed_secs();
    for (f, mut t) in &mut fish {
        let a = now * f.speed + f.phase;
        let r = f.radius * (1.0 + 0.2 * (a * 0.6).sin());
        t.translation = Vec3::new(f.center.x + r * a.cos(), f.level, f.center.y + r * a.sin());
        let wiggle = (now * 9.0 + f.phase).sin() * 0.08;
        t.rotation = Quat::from_rotation_y(-a + PI + wiggle);
    }
    for (tail, mut t) in &mut tails {
        t.rotation = Quat::from_rotation_y((now * tail.rate + tail.phase).sin() * 0.45);
    }
}

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, setup)
        .add_systems(Update, (spawn_fish, swim));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_body_is_slim_at_the_tail_and_full_in_front() {
        for sp in SPECIES {
            let (tail, _) = section(0.02, sp.depth);
            let (front, w) = section(0.6, sp.depth);
            assert!(tail < front * 0.4, "{tail} {front}");
            // Compresso ai fianchi, come un pesce.
            assert!(w < front);
        }
    }

    #[test]
    fn every_species_has_a_closed_body_and_a_tail() {
        for (i, sp) in SPECIES.iter().enumerate() {
            let b = body_mesh(sp, i as u32);
            assert!(b.count_vertices() > 400);
            assert_eq!(tail_mesh(sp).count_vertices(), 6);
        }
    }
}
