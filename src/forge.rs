//! La forgia del fabbro (segnalazione 2026-11-28_19-46-48: «non sembra una fornace con dentro metallo
//! fuso, tipo lava e ribollente, con fumo e scintille»): sul letto di carbone del banco di pietra
//! (`interiors`, `Interior.forges`) il metallo fuso brilla e ribolle, saltano scintille, sale un filo
//! di fumo e una luce arancione tremola sulla stanza. Crepita come gli altri fuochi (`fire_sound`).

use crate::hut::{SmokeMaterial, SmokePalette, SmokeTone};
use one_engine::asset::RenderAssetUsages;
use one_engine::mesh::{Indices, PrimitiveTopology};
use one_engine::prelude::*;

/// Il piano della brace (anche sorgente del crepitio).
#[derive(Component)]
pub struct ForgeBed;

/// La luce della forgia, che tremola.
#[derive(Component)]
struct ForgeLight(f32);

/// Una bolla di metallo fuso che si gonfia e scoppia.
#[derive(Component)]
struct ForgeBubble {
    phase: f32,
    rate: f32,
    size: f32,
}

/// Una scintilla: salta dal centro e ricade.
#[derive(Component)]
struct ForgeSpark {
    from: Vec3,
    phase: f32,
    rate: f32,
    reach: Vec2,
    up: f32,
}

/// Uno sbuffo di fumo che sale verso la cappa e si allarga.
#[derive(Component)]
struct ForgeSmoke {
    from: Vec3,
    phase: f32,
    drift: Vec2,
    spin: f32,
    bin: usize,
}

fn hash(i: u32, salt: u32) -> f32 {
    let mut x = i.wrapping_mul(0x9E37_79B9) ^ salt.wrapping_mul(0x85EB_CA6B);
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B_3C6D);
    x ^= x >> 12;
    (x & 0xFFFF) as f32 / 65536.0
}

/// Corona perimetrale e isole di carbone coke sfaccettato attorno alla vasca incandescente.
fn forge_coal_bed_mesh() -> Mesh {
    use std::f32::consts::TAU;
    let mut positions = Vec::new();
    let mut uvs = Vec::new();
    let mut indices = Vec::new();

    const NX: usize = 12;
    const NZ: usize = 8;
    for iz in 0..=NZ {
        let vz = iz as f32 / NZ as f32;
        let z = (vz - 0.5) * 0.62;
        for ix in 0..=NX {
            let vx = ix as f32 / NX as f32;
            let x = (vx - 0.5) * 1.02;
            let rx = (x / 0.51).abs();
            let rz = (z / 0.31).abs();
            let edge = rx.max(rz);
            let lump = (hash((ix * 13 + iz * 29) as u32, 41) - 0.5) * 0.020;
            let y = if edge > 0.56 {
                0.020 + (edge - 0.56) * 0.085 + lump
            } else {
                -0.015 + lump * 0.3
            };
            positions.push([x, y, z]);
            uvs.push([vx, vz]);
        }
    }
    let stride = (NX + 1) as u32;
    for iz in 0..NZ as u32 {
        for ix in 0..NX as u32 {
            let a = iz * stride + ix;
            let b = a + 1;
            let c = a + stride;
            let d = c + 1;
            indices.extend_from_slice(&[a, c, b, b, c, d]);
        }
    }

    let template = Sphere::new(0.058).mesh().ico(1).expect("carbone forgia");
    if let Some(one_engine::mesh::VertexAttributeValues::Float32x3(tp)) =
        template.attribute(Mesh::ATTRIBUTE_POSITION)
    {
        let ti: Vec<u32> = match template.indices() {
            Some(Indices::U32(idx)) => idx.clone(),
            Some(Indices::U16(idx)) => idx.iter().map(|&i| i as u32).collect(),
            None => (0..tp.len() as u32).collect(),
        };
        for k in 0..26u32 {
            let ring = k < 18;
            let ang = if ring {
                k as f32 / 18.0 * TAU + hash(k, 71) * 0.2
            } else {
                hash(k, 72) * TAU
            };
            let rad = if ring {
                0.76 + hash(k, 73) * 0.20
            } else {
                0.18 + hash(k, 74) * 0.42
            };
            let cx = ang.cos() * 0.46 * rad;
            let cz = ang.sin() * 0.27 * rad;
            let cy = if ring { 0.028 } else { 0.008 };
            let sx = 0.85 + hash(k, 75) * 0.65;
            let sy = 0.55 + hash(k, 76) * 0.45;
            let sz = 0.85 + hash(k, 77) * 0.65;
            let base = positions.len() as u32;
            for (vi, &p) in tp.iter().enumerate() {
                let jag = 0.82 + hash(k * 31 + vi as u32, 79) * 0.36;
                positions.push([
                    cx + p[0] * sx * jag,
                    cy + p[1] * sy * jag,
                    cz + p[2] * sz * jag,
                ]);
                uvs.push([0.5, 0.5]);
            }
            indices.extend(ti.iter().map(|&i| base + i));
        }
    }

    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
    .with_inserted_indices(Indices::U32(indices))
    .with_duplicated_vertices();
    mesh.compute_flat_normals();
    mesh
}

/// Colata centrale incandescente leggermente ondulata, adagiata dentro il letto di carbone.
fn forge_molten_pool_mesh() -> Mesh {
    const NX: usize = 10;
    const NZ: usize = 6;
    let mut positions = Vec::with_capacity((NX + 1) * (NZ + 1));
    let mut uvs = Vec::with_capacity((NX + 1) * (NZ + 1));
    for iz in 0..=NZ {
        let vz = iz as f32 / NZ as f32;
        let z = (vz - 0.5) * 0.44;
        for ix in 0..=NX {
            let vx = ix as f32 / NX as f32;
            let x = (vx - 0.5) * 0.78;
            let ripple = (hash((ix * 17 + iz * 31) as u32, 53) - 0.5) * 0.010;
            let dome = (1.0 - ((x / 0.39).powi(2) + (z / 0.22).powi(2)).min(1.0)) * 0.014;
            positions.push([x, 0.006 + dome + ripple, z]);
            uvs.push([vx, vz]);
        }
    }
    let mut indices = Vec::with_capacity(NX * NZ * 6);
    let stride = (NX + 1) as u32;
    for iz in 0..NZ as u32 {
        for ix in 0..NX as u32 {
            let a = iz * stride + ix;
            let b = a + 1;
            let c = a + stride;
            let d = c + 1;
            indices.extend_from_slice(&[a, c, b, b, c, d]);
        }
    }
    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
    .with_inserted_indices(Indices::U32(indices));
    mesh.compute_smooth_normals();
    mesh
}

/// Mette la forgia accesa sul piano della brace `at` (locale all'edificio).
pub fn spawn(
    parent: &mut ChildSpawnerCommands,
    at: Vec3,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    smoke_palette: &SmokePalette,
) {
    use std::f32::consts::TAU;
    let coal = materials.add(StandardMaterial {
        base_color: Color::srgb(0.032, 0.030, 0.030),
        perceptual_roughness: 0.92,
        metallic: 0.04,
        ..default()
    });
    // Il metallo fuso: vasca incandescente incastonata nel carbone, chiazzata di bolle ardenti.
    let molten = materials.add(StandardMaterial {
        base_color: Color::srgb(0.55, 0.14, 0.02),
        emissive: LinearRgba::rgb(4.8, 1.15, 0.10),
        perceptual_roughness: 0.30,
        ..default()
    });
    let bubble_mat = materials.add(StandardMaterial {
        base_color: Color::srgba(1.0, 0.58, 0.14, 0.78),
        emissive: LinearRgba::rgb(4.6, 1.85, 0.24),
        alpha_mode: AlphaMode::Add,
        unlit: true,
        ..default()
    });
    let hot = materials.add(StandardMaterial {
        base_color: Color::srgb(1.0, 0.72, 0.26),
        emissive: LinearRgba::rgb(9.0, 4.0, 0.65),
        unlit: true,
        ..default()
    });
    parent.spawn((
        Mesh3d(meshes.add(forge_coal_bed_mesh())),
        MeshMaterial3d(coal),
        Transform::from_translation(at),
        one_engine::light::NotShadowCaster,
    ));
    parent.spawn((
        ForgeBed,
        Mesh3d(meshes.add(forge_molten_pool_mesh())),
        MeshMaterial3d(molten),
        Transform::from_translation(at),
        one_engine::light::NotShadowCaster,
    ));
    parent.spawn((
        ForgeLight(at.x * 3.1),
        PointLight {
            color: Color::srgb(1.0, 0.52, 0.20),
            intensity: 64_000.0,
            range: 7.5,
            shadow_maps_enabled: false,
            ..default()
        },
        Transform::from_translation(at + Vec3::Y * 0.42),
    ));
    let blob = meshes.add(Sphere::new(1.0).mesh().uv(12, 8));
    for i in 0..9u32 {
        let off = Vec2::new(hash(i, 1) - 0.5, hash(i, 2) - 0.5) * Vec2::new(0.62, 0.30);
        parent.spawn((
            ForgeBubble {
                phase: hash(i, 3),
                rate: 0.5 + hash(i, 4) * 0.8,
                size: 0.036 + hash(i, 5) * 0.044,
            },
            Mesh3d(blob.clone()),
            MeshMaterial3d(bubble_mat.clone()),
            Transform::from_translation(at + Vec3::new(off.x, 0.010, off.y)),
            one_engine::light::NotShadowCaster,
        ));
    }
    parent.spawn((
        Mesh3d(meshes.add(crate::village_life::flame_outer_mesh(0.11, 0.26))),
        MeshMaterial3d(bubble_mat),
        Transform::from_translation(at + Vec3::new(-0.06, 0.09, 0.02)),
        one_engine::light::NotShadowCaster,
    ));
    let spark = meshes.add(Sphere::new(0.012).mesh().ico(0).expect("scintilla"));
    for i in 0..14u32 {
        parent.spawn((
            ForgeSpark {
                from: at,
                phase: hash(i, 6),
                rate: 0.4 + hash(i, 7) * 0.7,
                reach: Vec2::from_angle(hash(i, 8) * TAU) * (0.15 + hash(i, 9) * 0.42),
                up: 1.6 + hash(i, 10) * 1.4,
            },
            Mesh3d(spark.clone()),
            MeshMaterial3d(hot.clone()),
            Transform::from_translation(at),
            Visibility::Hidden,
            one_engine::light::NotShadowCaster,
        ));
    }
    let (init_bin, smoke_mat) = smoke_palette.level(SmokeTone::Forge, 0.24);
    for i in 0..6u32 {
        parent.spawn((
            ForgeSmoke {
                from: at,
                phase: i as f32 / 6.0,
                drift: Vec2::new(hash(i, 11) - 0.5, hash(i, 12) - 0.5) * 0.26,
                spin: (0.35 + hash(i, 13) * 0.35) * if i % 2 == 0 { 1.0 } else { -1.0 },
                bin: init_bin,
            },
            Mesh3d(smoke_palette.mesh.clone()),
            MeshMaterial3d(smoke_mat.clone()),
            Transform::from_translation(at).with_rotation(Quat::from_rotation_y(hash(i, 14) * TAU)),
            one_engine::light::NotShadowCaster,
        ));
    }
}

/// Sistema: bolle, scintille, fumo volumetrico e luce della forgia (attivo solo vicino alla bottega).
#[allow(clippy::type_complexity)]
fn animate(
    time: Res<Time>,
    smoke_palette: Option<Res<SmokePalette>>,
    cameras: Query<&GlobalTransform, With<Camera3d>>,
    mut lights: Query<(&ForgeLight, &GlobalTransform, &mut PointLight)>,
    mut bubbles: Query<(&ForgeBubble, &mut Transform), (Without<ForgeSpark>, Without<ForgeSmoke>)>,
    mut sparks: Query<
        (&ForgeSpark, &mut Transform, &mut Visibility),
        (Without<ForgeBubble>, Without<ForgeSmoke>),
    >,
    mut smokes: Query<
        (
            &mut ForgeSmoke,
            &mut Transform,
            &mut MeshMaterial3d<SmokeMaterial>,
        ),
        (Without<ForgeBubble>, Without<ForgeSpark>),
    >,
) {
    let cam = cameras
        .single()
        .map(|c| c.translation())
        .unwrap_or_default();
    let t = time.elapsed_secs();
    let dt = time.delta_secs();
    let mut any_near = false;
    for (l, gt, mut light) in &mut lights {
        if gt.translation().distance_squared(cam) > 34.0 * 34.0 {
            continue;
        }
        any_near = true;
        let k = 1.0 + 0.18 * (t * 9.0 + l.0).sin() * (t * 5.3 + l.0 * 2.0).cos();
        light.intensity = 64_000.0 * k;
    }
    if !any_near {
        return;
    }
    for (b, mut tf) in &mut bubbles {
        let k = (t * b.rate + b.phase).fract();
        // Cresce, poi scoppia.
        let s = b.size * if k < 0.85 { 0.4 + k } else { 0.2 };
        tf.scale = Vec3::new(s, s * 0.58, s);
    }
    for (s, mut tf, mut vis) in &mut sparks {
        let flight = (t * s.rate + s.phase).fract() / s.rate;
        let h = s.up * flight - 4.9 * flight * flight;
        let wanted = if h > 0.0 && flight < 0.7 {
            tf.translation = s.from + Vec3::new(s.reach.x * flight, h, s.reach.y * flight);
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if *vis != wanted {
            *vis = wanted;
        }
    }
    for (mut s, mut tf, mut mat) in &mut smokes {
        // Sale lento dal metallo verso la cappa, ruota piano e sfuma con la tavolozza preallocata.
        let k = (t * 0.28 + s.phase).fract();
        let swirl = (k * 5.2 + s.phase * std::f32::consts::TAU).sin() * 0.045 * k;
        tf.translation = s.from
            + Vec3::new(
                s.drift.x * k + swirl,
                0.10 + k * 1.15,
                s.drift.y * k - swirl * 0.7,
            );
        tf.rotate_y(s.spin * dt);
        let r = 0.16 + k.powf(0.75) * 0.46;
        tf.scale = Vec3::new(r, r * (1.12 - 0.2 * k), r);
        if let Some(palette) = smoke_palette.as_deref() {
            let fade_in = (k / 0.16).clamp(0.12, 1.0);
            let alpha = 0.20 * fade_in * (1.0 - k).powf(1.35);
            let (new_bin, handle) = palette.level(SmokeTone::Forge, alpha);
            if new_bin != s.bin {
                s.bin = new_bin;
                mat.0 = handle;
            }
        }
    }
}

pub fn plugin(app: &mut App) {
    app.add_systems(Update, animate);
}
