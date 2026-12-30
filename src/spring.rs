//! La sorgente del ruscello (segnalazione 2026-11-28_20-46-26: «creare la sorgente, tipo acqua che
//! zampilla tra le pietre»): una polla tonda in cima al ruscello (`water::WaterPlan::spring`), con
//! le pietre attorno, l'acqua che ribolle in mezzo, goccioline che saltano e un gorgoglio
//! sintetizzato in locale (`ambience::synth_spring`) che si sente da vicino.

use one_engine::audio::{AudioSinkPlayback, SpatialAudioSink, Volume};
use one_engine::prelude::*;

/// Oltre questa distanza (m) il gorgoglio della sorgente tace del tutto.
const SPRING_AUDIO_RANGE: f32 = 12.0;

/// Le cose della sorgente, figlie di un solo nodo della scena.
#[derive(Component)]
pub struct SpringRoot;

/// Emettitore audio della sorgente, attenuato con la distanza dal giocatore.
#[derive(Component)]
struct SpringAudio;

/// Una bolla di schiuma che si gonfia e si sgonfia sulla polla.
#[derive(Component)]
struct Bubble {
    phase: f32,
    rate: f32,
    size: f32,
}

/// Una gocciolina che salta dalla polla e ricade.
#[derive(Component)]
struct Drop {
    /// Punto della polla da cui salta (locale alla sorgente).
    from: Vec2,
    phase: f32,
    rate: f32,
    /// Spostamento sul piano durante il salto (m) e velocità in su (m/s).
    reach: Vec2,
    up: f32,
}

/// Durata di un salto delle goccioline (s): con `up` da 1,4 a 2 m/s ricadono in 0,3-0,4 s.
const DROP_FLIGHT: f32 = 0.42;
const GRAVITY: f32 = 9.8;

#[derive(Resource)]
struct SpringSound(Handle<AudioSource>);

fn setup(mut commands: Commands, mut sources: ResMut<Assets<AudioSource>>) {
    commands.insert_resource(SpringSound(sources.add(AudioSource {
        bytes: crate::ambience::synth_spring().into(),
    })));
}

/// Numero pseudo-casuale in [0, 1) dato un indice: le pietre stanno sempre allo stesso posto.
fn hash(i: u32, salt: u32) -> f32 {
    let mut x = i.wrapping_mul(0x9E37_79B9) ^ salt.wrapping_mul(0x85EB_CA6B);
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B_3C6D);
    x ^= x >> 12;
    (x & 0xFFFF) as f32 / 65536.0
}

/// Sistema: crea la sorgente quando c'è il terreno della regione (una volta per scena).
#[allow(clippy::too_many_arguments)]
fn spawn_spring(
    mut commands: Commands,
    field: Option<Res<crate::terrain::TerrainField>>,
    roots: Query<(), With<SpringRoot>>,
    pbr: Res<crate::pbr::PbrMaterials>,
    sound: Res<SpringSound>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let Some(field) = field.filter(|f| f.is_current()) else {
        return;
    };
    if !roots.is_empty() {
        return;
    }
    let Some(spring) = field.spring() else {
        return;
    };
    let c = spring.center;
    let up_hill = -spring.flow;
    let stone = pbr.get(crate::pbr::Mat::Stone);
    // Pietra col verde del muschio: la stessa texture, tinta.
    let moss = materials
        .get(&stone)
        .cloned()
        .map(|mut m| {
            m.base_color = Color::srgb(0.62, 0.74, 0.5);
            materials.add(m)
        })
        .unwrap_or_else(|| stone.clone());
    let foam = materials.add(StandardMaterial {
        base_color: Color::srgba(0.9, 0.95, 0.97, 0.5),
        alpha_mode: AlphaMode::Blend,
        perceptual_roughness: 0.6,
        // Sopra l'acqua del ruscello (3,0) e del mare.
        depth_bias: 6.0,
        ..default()
    });
    let droplet = materials.add(StandardMaterial {
        base_color: Color::srgba(0.8, 0.9, 0.95, 0.8),
        alpha_mode: AlphaMode::Blend,
        perceptual_roughness: 0.1,
        reflectance: 0.6,
        ..default()
    });
    let rocks: Vec<Handle<Mesh>> = (0..3)
        .map(|k| meshes.add(crate::nature::rock(1.3 + k as f32 * 2.1)))
        .collect();
    let bubble_mesh = meshes.add(Circle::new(1.0));
    let ripple_mesh = meshes.add(Annulus::new(0.95, 1.0));
    let ripple_mat = materials.add(StandardMaterial {
        base_color: Color::srgba(0.9, 0.95, 0.97, 0.28),
        alpha_mode: AlphaMode::Blend,
        perceptual_roughness: 0.4,
        depth_bias: 6.0,
        ..default()
    });
    let drop_mesh = meshes.add(Sphere::new(0.025).mesh().ico(1).expect("goccia"));
    let flat = Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2);
    let ground = |p: Vec2| field.height_at(p.x, p.y);

    commands
        .spawn((
            SpringRoot,
            crate::scene::SceneNode,
            Transform::from_xyz(c.x, spring.level, c.y),
            Visibility::default(),
        ))
        .with_children(|root| {
            // Le pietre: un arco a monte e ai lati della polla, lasciando aperta la via
            // dell'acqua; una pietra grande alle spalle, da cui l'acqua sembra uscire.
            let ring = spring.radius + 0.35;
            for i in 0..11u32 {
                let a = (i as f32 / 11.0 - 0.5) * 1.65 * std::f32::consts::PI;
                let dir = Vec2::from_angle(a).rotate(up_hill);
                let p = c + dir * (ring + hash(i, 1) * 0.5);
                let size = 0.28 + hash(i, 2) * 0.4;
                let sink = 0.35 * size;
                root.spawn((
                    Mesh3d(rocks[(i % 3) as usize].clone()),
                    MeshMaterial3d(if i % 4 == 1 {
                        moss.clone()
                    } else {
                        stone.clone()
                    }),
                    Transform::from_xyz(p.x - c.x, ground(p) - spring.level - sink, p.y - c.y)
                        .with_rotation(Quat::from_rotation_y(hash(i, 3) * std::f32::consts::TAU))
                        .with_scale(Vec3::new(size * 1.3, size, size)),
                ));
            }
            for (k, (along, side, size)) in [(1.0, 0.0, 0.95), (0.7, 0.9, 0.6), (0.75, -0.85, 0.55)]
                .into_iter()
                .enumerate()
            {
                let p = c + up_hill * (spring.radius + along) + up_hill.perp() * side;
                root.spawn((
                    Mesh3d(rocks[k].clone()),
                    MeshMaterial3d(if k == 0 { moss.clone() } else { stone.clone() }),
                    Transform::from_xyz(
                        p.x - c.x,
                        ground(p) - spring.level - 0.2 * size,
                        p.y - c.y,
                    )
                    .with_rotation(Quat::from_rotation_y(k as f32 * 2.0))
                    .with_scale(Vec3::new(size * 1.4, size * 1.1, size)),
                ));
            }
            // Le pietre sotto il pelo dell'acqua, sul fondo della polla.
            for i in 0..6u32 {
                let a = hash(i, 7) * std::f32::consts::TAU;
                let p = Vec2::from_angle(a) * spring.radius * (0.3 + 0.5 * hash(i, 8));
                let size = 0.15 + hash(i, 9) * 0.15;
                root.spawn((
                    Mesh3d(rocks[(i % 3) as usize].clone()),
                    MeshMaterial3d(stone.clone()),
                    Transform::from_xyz(p.x, -0.12 - size * 0.3, p.y).with_scale(Vec3::splat(size)),
                ));
            }
            // Dove l'acqua sale: bolle che si gonfiano e scoppiano, vicino alla pietra grande.
            let well = up_hill * spring.radius * 0.35;
            for i in 0..14u32 {
                let off =
                    well + Vec2::from_angle(hash(i, 4) * std::f32::consts::TAU) * hash(i, 5) * 0.4;
                // Una su tre è un anello che si allarga attorno a dove l'acqua sale.
                let ripple = i % 3 == 0;
                root.spawn((
                    Bubble {
                        phase: hash(i, 6),
                        rate: 0.7 + hash(i, 10) * 1.0,
                        size: if ripple {
                            0.35 + hash(i, 11) * 0.3
                        } else {
                            0.035 + hash(i, 11) * 0.05
                        },
                    },
                    Mesh3d(if ripple {
                        ripple_mesh.clone()
                    } else {
                        bubble_mesh.clone()
                    }),
                    MeshMaterial3d(if ripple {
                        ripple_mat.clone()
                    } else {
                        foam.clone()
                    }),
                    Transform::from_xyz(off.x, 0.015, off.y).with_rotation(flat),
                    one_engine::light::NotShadowCaster,
                ));
            }
            // Goccioline che saltano su dal ribollire.
            for i in 0..10u32 {
                root.spawn((
                    Drop {
                        from: well,
                        phase: hash(i, 12),
                        rate: 0.5 + hash(i, 13) * 0.6,
                        reach: Vec2::from_angle(hash(i, 14) * std::f32::consts::TAU)
                            * (0.1 + hash(i, 15) * 0.25),
                        up: 1.4 + hash(i, 16) * 0.6,
                    },
                    Mesh3d(drop_mesh.clone()),
                    MeshMaterial3d(droplet.clone()),
                    Transform::from_xyz(well.x, 0.0, well.y),
                    Visibility::Hidden,
                    one_engine::light::NotShadowCaster,
                ));
            }
            root.spawn((
                SpringAudio,
                AudioPlayer::new(sound.0.clone()),
                crate::audio::spatial_loop(0.0),
                Transform::from_xyz(well.x, 0.2, well.y),
            ));
        });
    info!(
        "[MONDO] sorgente del ruscello in ({:.1}, {:.1}), acqua a {:.2} m",
        c.x, c.y, spring.level
    );
}

/// Sistema: bolle e goccioline della sorgente. Con le onde spente (menu Grafica) l'acqua è ferma.
fn animate_spring(
    time: Res<Time>,
    settings: Res<crate::audio::AudioSettings>,
    mut bubbles: Query<(&Bubble, &mut Transform), Without<Drop>>,
    mut drops: Query<(&Drop, &mut Transform, &mut Visibility), Without<Bubble>>,
) {
    let on = settings.gfx.waves;
    let t = time.elapsed_secs();
    for (b, mut tf) in &mut bubbles {
        // Ogni bolla cresce in fretta e poi scoppia; ferma, resta a metà.
        let k = if on {
            (t * b.rate + b.phase).fract()
        } else {
            0.5
        };
        let grow = (k * 1.6).min(1.0);
        let s = b.size * (0.3 + 0.7 * grow) * if k > 0.85 { 0.3 } else { 1.0 };
        tf.scale = Vec3::splat(s);
    }
    for (d, mut tf, mut vis) in &mut drops {
        let k = (t * d.rate + d.phase).fract();
        let flight = k * (1.0 / d.rate);
        let wanted = if on && flight < DROP_FLIGHT {
            let h = d.up * flight - 0.5 * GRAVITY * flight * flight;
            let p = d.reach * (flight / DROP_FLIGHT);
            if h > 0.0 {
                let at = d.from + p;
                tf.translation = Vec3::new(at.x, h, at.y);
                Visibility::Inherited
            } else {
                Visibility::Hidden
            }
        } else {
            Visibility::Hidden
        };
        if *vis != wanted {
            *vis = wanted;
        }
    }
}

fn update_spring_audio(
    settings: Res<crate::audio::AudioSettings>,
    duck: Res<crate::audio::MusicDuck>,
    weather: Res<crate::weather::WeatherState>,
    player: Query<&GlobalTransform, With<crate::player::Player>>,
    mut emitters: Query<(&GlobalTransform, &mut SpatialAudioSink), With<SpringAudio>>,
) {
    let Ok(me) = player.single() else {
        return;
    };
    let me = me.translation();
    let inside = 1.0 - 0.9 * weather.sheltered;
    let master = settings.ambient_volume * duck.level * inside * crate::diving::muffle();
    for (at, mut sink) in &mut emitters {
        let d = at.translation().distance(me);
        let falloff = (1.0 - d / SPRING_AUDIO_RANGE).clamp(0.0, 1.0).powi(2);
        let vol = Volume::Linear(master * 0.28 * falloff * crate::audio::SPATIAL_GAIN);
        if sink.volume() != vol {
            sink.set_volume(vol);
        }
    }
}

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, setup)
        .add_systems(Update, (spawn_spring, animate_spring, update_spring_audio));
}
