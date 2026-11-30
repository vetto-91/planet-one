//! La forgia del fabbro (segnalazione 2026-11-28_19-46-48: «non sembra una fornace con dentro metallo
//! fuso, tipo lava e ribollente, con fumo e scintille»): sul letto di carbone del banco di pietra
//! (`interiors`, `Interior.forges`) il metallo fuso brilla e ribolle, saltano scintille, sale un filo
//! di fumo e una luce arancione tremola sulla stanza. Crepita come gli altri fuochi (`fire_sound`).

use bevy::prelude::*;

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

/// Uno sbuffo di fumo che sale e si allarga.
#[derive(Component)]
struct ForgeSmoke {
    from: Vec3,
    phase: f32,
    drift: Vec2,
}

fn hash(i: u32, salt: u32) -> f32 {
    let mut x = i.wrapping_mul(0x9E37_79B9) ^ salt.wrapping_mul(0x85EB_CA6B);
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B_3C6D);
    x ^= x >> 12;
    (x & 0xFFFF) as f32 / 65536.0
}

/// Mette la forgia accesa sul piano della brace `at` (locale all'edificio).
pub fn spawn(
    parent: &mut ChildSpawnerCommands,
    at: Vec3,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
) {
    use std::f32::consts::{FRAC_PI_2, TAU};
    let flat = Quat::from_rotation_x(-FRAC_PI_2);
    // Il metallo fuso: una lastra che brilla, chiazzata di bolle più chiare.
    let molten = materials.add(StandardMaterial {
        base_color: Color::srgb(0.3, 0.06, 0.01),
        emissive: LinearRgba::rgb(2.2, 0.45, 0.04),
        perceptual_roughness: 0.4,
        ..default()
    });
    let hot = materials.add(StandardMaterial {
        base_color: Color::srgb(1.0, 0.55, 0.15),
        emissive: LinearRgba::rgb(6.0, 2.2, 0.3),
        unlit: true,
        ..default()
    });
    let smoke = materials.add(StandardMaterial {
        base_color: Color::srgba(0.3, 0.29, 0.28, 0.12),
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        ..default()
    });
    parent.spawn((
        ForgeBed,
        Mesh3d(meshes.add(Rectangle::new(1.0, 0.6))),
        MeshMaterial3d(molten),
        Transform::from_translation(at).with_rotation(flat),
        bevy::light::NotShadowCaster,
    ));
    parent.spawn((
        ForgeLight(at.x * 3.1),
        PointLight {
            color: Color::srgb(1.0, 0.5, 0.18),
            intensity: 60_000.0,
            range: 7.0,
            shadow_maps_enabled: false,
            ..default()
        },
        Transform::from_translation(at + Vec3::Y * 0.4),
    ));
    let blob = meshes.add(Sphere::new(1.0).mesh().uv(10, 6));
    for i in 0..9u32 {
        let off = Vec2::new(hash(i, 1) - 0.5, hash(i, 2) - 0.5) * Vec2::new(0.85, 0.45);
        parent.spawn((
            ForgeBubble {
                phase: hash(i, 3),
                rate: 0.5 + hash(i, 4) * 0.8,
                size: 0.04 + hash(i, 5) * 0.05,
            },
            Mesh3d(blob.clone()),
            MeshMaterial3d(hot.clone()),
            Transform::from_translation(at + Vec3::new(off.x, 0.0, off.y)),
            bevy::light::NotShadowCaster,
        ));
    }
    let spark = meshes.add(Sphere::new(0.012).mesh().ico(0).expect("scintilla"));
    for i in 0..14u32 {
        parent.spawn((
            ForgeSpark {
                from: at,
                phase: hash(i, 6),
                rate: 0.4 + hash(i, 7) * 0.7,
                reach: Vec2::from_angle(hash(i, 8) * TAU) * (0.15 + hash(i, 9) * 0.45),
                up: 1.6 + hash(i, 10) * 1.4,
            },
            Mesh3d(spark.clone()),
            MeshMaterial3d(hot.clone()),
            Transform::from_translation(at),
            Visibility::Hidden,
            bevy::light::NotShadowCaster,
        ));
    }
    for i in 0..6u32 {
        parent.spawn((
            ForgeSmoke {
                from: at,
                phase: i as f32 / 6.0,
                drift: Vec2::new(hash(i, 11) - 0.5, hash(i, 12) - 0.5) * 0.3,
            },
            Mesh3d(blob.clone()),
            MeshMaterial3d(smoke.clone()),
            Transform::from_translation(at),
            bevy::light::NotShadowCaster,
        ));
    }
}

/// Sistema: bolle, scintille, fumo e luce della forgia.
#[allow(clippy::type_complexity)]
fn animate(
    time: Res<Time>,
    mut lights: Query<(&ForgeLight, &mut PointLight)>,
    mut bubbles: Query<(&ForgeBubble, &mut Transform), (Without<ForgeSpark>, Without<ForgeSmoke>)>,
    mut sparks: Query<
        (&ForgeSpark, &mut Transform, &mut Visibility),
        (Without<ForgeBubble>, Without<ForgeSmoke>),
    >,
    mut smokes: Query<(&ForgeSmoke, &mut Transform), (Without<ForgeBubble>, Without<ForgeSpark>)>,
) {
    let t = time.elapsed_secs();
    for (l, mut light) in &mut lights {
        let k = 1.0 + 0.18 * (t * 9.0 + l.0).sin() * (t * 5.3 + l.0 * 2.0).cos();
        light.intensity = 60_000.0 * k;
    }
    for (b, mut tf) in &mut bubbles {
        let k = (t * b.rate + b.phase).fract();
        // Cresce, poi scoppia.
        let s = b.size * if k < 0.85 { 0.4 + k } else { 0.2 };
        tf.scale = Vec3::new(s, s * 0.6, s);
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
    for (s, mut tf) in &mut smokes {
        // Sale lento dal metallo verso la cappa e si allarga.
        let k = (t * 0.25 + s.phase).fract();
        tf.translation = s.from + Vec3::new(s.drift.x * k, 0.1 + k * 1.1, s.drift.y * k);
        // Sfuma salendo: in alto è grande e quasi trasparente (rimpicciolisce di nuovo per ripartire).
        let fade = (1.0 - k).max(0.0);
        tf.scale = Vec3::splat((0.1 + k * 0.35) * (0.4 + 0.6 * fade));
    }
}

pub fn plugin(app: &mut App) {
    app.add_systems(Update, animate);
}
