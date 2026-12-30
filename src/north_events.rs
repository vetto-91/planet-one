//! Le cose nel mondo degli eventi dell'Atto I, la Piana delle Brume (ADR 0079): il cervo bianco, la
//! barca alla deriva, la corda tesa, la quercia spaccata dal fulmine, i fuochi azzurri
//! dell'Acquedotto, i funghi d'argento, il tronco cavo dei contrabbandieri e il cippo dei fondatori
//! con la campana nella nebbia.
//!
//! Come gli eventi dell'isola (`island_events.rs`): ogni cosa c'è solo mentre la sua tappa aspetta,
//! nelle sue ore e col suo meteo, e solo vicino al giocatore. Chi la guarda, la tocca o apre il suo
//! mobile riceve uno sblocco (`karma::flag`) che la tappa di `assets/quests/atto1/eventi.txt` chiede.
//! Gli eventi che ricominciano (`ripeti:`) tornano com'erano: sblocchi e mobili da capo.

use crate::containers::ContainerKind;
use crate::island_events::{in_hours, looks_at};
use crate::quests::missions::Missions;
use crate::region::Region;
use crate::weather::Kind;
use one_engine::prelude::*;

/// Che cosa si fa con la cosa di un evento.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Act {
    /// Guardarla per tanti secondi, entro tanti metri.
    Watch(f32, f32),
    /// Toccarla con `E` (testo del prompt).
    Touch(&'static str),
    /// Aprire il suo mobile (`evento:<id>`), di questo tipo.
    Open(ContainerKind),
    /// Niente: è lì e basta.
    Scenery,
}

/// Una cosa di un evento.
#[derive(Clone, Copy, Debug)]
pub struct Spec {
    /// Nome della cosa (unico), che dice anche come è fatta.
    pub name: &'static str,
    pub id: &'static str,
    /// La tappa (contata da 0) durante la quale c'è.
    pub step: usize,
    pub at: Vec2,
    /// Ore in cui c'è (`from > to` = attraverso la mezzanotte).
    pub hours: (f32, f32),
    pub weather: Option<Kind>,
    pub act: Act,
    /// Lo sblocco che dà (vuoto se la tappa chiede altro, per esempio un oggetto).
    pub flag: &'static str,
}

const DAY: (f32, f32) = (0.0, 24.0);

/// Le cose degli eventi.
pub const SPECS: [Spec; 13] = [
    Spec {
        name: "cervo",
        id: "eca03",
        step: 0,
        at: Vec2::new(-150.0, -64.0),
        hours: (5.0, 8.5),
        weather: None,
        act: Act::Watch(4.0, 25.0),
        flag: "cervo-bianco",
    },
    Spec {
        name: "cervo-quercia",
        id: "eca03",
        step: 1,
        at: Vec2::new(-172.0, -82.0),
        hours: DAY,
        weather: None,
        act: Act::Scenery,
        flag: "",
    },
    Spec {
        name: "baule-radici",
        id: "eca03",
        step: 1,
        at: Vec2::new(-175.0, -85.0),
        hours: DAY,
        weather: None,
        act: Act::Open(ContainerKind::Chest),
        flag: "",
    },
    Spec {
        name: "barca",
        id: "eca04",
        step: 0,
        at: Vec2::new(-50.0, 197.0),
        hours: (18.0, 22.0),
        weather: None,
        act: Act::Open(ContainerKind::Chest),
        flag: "barca-alla-deriva",
    },
    Spec {
        name: "corda",
        id: "eca05",
        step: 0,
        at: Vec2::new(20.0, 355.0),
        hours: (19.5, 4.5),
        weather: None,
        act: Act::Scenery,
        flag: "",
    },
    Spec {
        name: "carretto",
        id: "eca07",
        step: 0,
        at: Vec2::new(55.0, 170.5),
        hours: (9.0, 18.0),
        weather: Some(Kind::Rain),
        act: Act::Scenery,
        flag: "",
    },
    Spec {
        name: "quercia-spaccata",
        id: "eca06",
        step: 0,
        at: Vec2::new(185.0, 110.0),
        hours: DAY,
        weather: Some(Kind::Storm),
        act: Act::Open(ContainerKind::Hollow),
        flag: "quercia-spaccata",
    },
    Spec {
        name: "fuochi-azzurri",
        id: "eca08",
        step: 0,
        at: Vec2::new(-110.0, 262.0),
        hours: (22.0, 3.5),
        weather: None,
        act: Act::Scenery,
        flag: "",
    },
    Spec {
        name: "fungo-1",
        id: "eca10",
        step: 0,
        at: Vec2::new(-214.0, 236.0),
        hours: DAY,
        weather: Some(Kind::Rain),
        act: Act::Touch("[E] Raccogli il fungo d'argento"),
        flag: "fungo-argento-1",
    },
    Spec {
        name: "fungo-2",
        id: "eca10",
        step: 0,
        at: Vec2::new(-206.0, 244.0),
        hours: DAY,
        weather: Some(Kind::Rain),
        act: Act::Touch("[E] Raccogli il fungo d'argento"),
        flag: "fungo-argento-2",
    },
    Spec {
        name: "fungo-3",
        id: "eca10",
        step: 0,
        at: Vec2::new(-212.0, 247.0),
        hours: DAY,
        weather: Some(Kind::Rain),
        act: Act::Touch("[E] Raccogli il fungo d'argento"),
        flag: "fungo-argento-3",
    },
    Spec {
        name: "tronco-cavo",
        id: "eca11",
        step: 0,
        at: Vec2::new(164.5, 215.0),
        hours: (22.5, 4.0),
        weather: None,
        act: Act::Open(ContainerKind::Hollow),
        flag: "nascondiglio-rio",
    },
    Spec {
        name: "cippo",
        id: "eca12",
        step: 1,
        at: Vec2::new(-70.0, -150.0),
        hours: DAY,
        weather: None,
        act: Act::Open(ContainerKind::Crate),
        flag: "cippo-dei-fondatori",
    },
];

/// L'«edificio» dei mobili degli eventi che non sono chiusi a chiave (`thievery::lock_grade`).
pub const OPEN: &str = "evento";

/// La chiave del mobile di un evento.
pub fn container_key(id: &str) -> String {
    format!("evento:{id}")
}

/// Il contenuto dei mobili degli eventi (`containers::starting_items`).
pub fn contents(key: &str) -> Option<Vec<(crate::inventory::ItemKind, u32)>> {
    use crate::inventory::{ItemKind::*, Relic};
    Some(match key.strip_prefix("evento:")? {
        "eca03" => vec![
            (Relic(Relic::GuardianAmulet), 1),
            (Coin, 18),
            (HealthPotion, 1),
        ],
        "eca04" => vec![
            (Relic(Relic::RunicPage), 1),
            (Relic(Relic::Focaccia), 2),
            (Coin, 12),
        ],
        "eca06" => vec![(ShortSword, 1), (Coin, 20)],
        "eca11" => vec![(Coin, 18), (Lockpick, 1), (HealthPotion, 1)],
        "eca12" => vec![(Relic(Relic::Focaccia), 1), (Coin, 8)],
        _ => return None,
    })
}

/// Gli sblocchi del mondo da togliere quando un evento ripetuto ricomincia.
pub fn reset_flags(id: &str) -> &'static [&'static str] {
    match id {
        "eca05" => &["predoni-corda-vinti"],
        "eca11" => &["nascondiglio-rio", "contrabbandieri-rio-vinti"],
        _ => &[],
    }
}

/// Fin dove si vede la cosa di un evento.
const SHOW_RANGE: f32 = 120.0;
/// Fin dove si tocca.
const TOUCH_REACH: f32 = 2.6;
/// Secondi fra un rintocco e l'altro della campana nella nebbia.
const BELL_GAP: f32 = 8.0;
/// Da quanto lontano (verso il paese) arriva il rintocco: abbastanza per sentirlo, nella direzione
/// giusta.
const BELL_FROM: f32 = 60.0;
/// La chiesa di Fontebruma (P-0016).
const CHURCH: Vec2 = Vec2::new(-30.0, -264.0);

/// La cosa di un evento nel mondo.
#[derive(Component)]
pub struct NorthProp(pub &'static str);

/// Parti che si muovono: il cervo che respira, la barca che dondola, i fuochi che girano.
#[derive(Component)]
enum Moving {
    Breath,
    Bob,
    Orbit(f32),
}

/// C'è adesso? (la tappa giusta, sblocco non ancora dato, ore e meteo)
pub fn open_now(spec: &Spec, step: Option<usize>, flagged: bool, hour: f32, now: Kind) -> bool {
    step == Some(spec.step)
        && !flagged
        && in_hours(hour, spec.hours)
        && spec.weather.is_none_or(|w| w == now)
}

/// Sistema: fa comparire e sparire le cose degli eventi e dà lo sblocco a chi le guarda, le tocca o
/// apre il loro mobile.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn north_events(
    mut commands: Commands,
    (time, clock, weather): (
        Res<Time>,
        Res<crate::daynight::GameClock>,
        Res<crate::weather::WeatherState>,
    ),
    (keys, missions, karma, dialog): (
        Res<ButtonInput<KeyCode>>,
        Res<Missions>,
        Res<crate::karma::Karma>,
        Res<crate::entities::DialogState>,
    ),
    field: Option<Res<crate::terrain::TerrainField>>,
    containers: Res<crate::containers::Containers>,
    cameras: Query<(&Camera, &GlobalTransform), With<Camera3d>>,
    players: Query<&GlobalTransform, With<crate::player::Player>>,
    props: Query<(Entity, &NorthProp)>,
    mut moving: Query<(&Moving, &mut Transform)>,
    mut assets: (ResMut<Assets<Mesh>>, ResMut<Assets<StandardMaterial>>),
    mut watched: Local<std::collections::HashMap<&'static str, f32>>,
    mut nearest: ResMut<crate::entities::NearestInteract>,
) {
    let (Some(field), Ok(player)) = (field.filter(|f| f.is_current()), players.single()) else {
        return;
    };
    let north = crate::region::current() == Region::Nord && missions.enabled;
    let me = player.translation();
    let now = weather.shown();
    let dt = time.delta_secs();
    for spec in &SPECS {
        let flagged = !spec.flag.is_empty() && karma.unlocks.contains(spec.flag);
        let open = north
            && open_now(spec, missions.step_of(spec.id), flagged, clock.hour, now)
            && me.xz().distance(spec.at) <= SHOW_RANGE;
        let present: Vec<Entity> = props
            .iter()
            .filter(|(_, p)| p.0 == spec.name)
            .map(|(e, _)| e)
            .collect();
        if !open {
            for e in present {
                commands.entity(e).despawn();
            }
            watched.remove(spec.name);
            continue;
        }
        if present.is_empty() {
            spawn(&mut commands, &mut assets, &field, spec);
            info!("[EVENTI] {} ({}): compare nel mondo", spec.name, spec.id);
        }
        let dist = me.xz().distance(spec.at);
        match spec.act {
            Act::Watch(secs, reach) => {
                let facing = cameras
                    .iter()
                    .find(|(c, _)| c.is_active)
                    .map(|(_, t)| t.forward().xz().normalize_or_zero());
                if dist <= reach && facing.is_some_and(|f| looks_at(f, me.xz(), spec.at)) {
                    let w = watched.entry(spec.name).or_default();
                    *w += dt;
                    if *w >= secs {
                        crate::karma::flag(spec.flag);
                        info!("[EVENTI] {}: visto ({})", spec.id, spec.flag);
                    }
                }
            }
            Act::Touch(prompt) => {
                if dist <= TOUCH_REACH && !dialog.open {
                    nearest.prompt = Some(match nearest.prompt.take() {
                        Some(p) => format!("{p} · {prompt}"),
                        None => prompt.to_string(),
                    });
                    if keys.just_pressed(KeyCode::KeyE) {
                        crate::karma::flag(spec.flag);
                        info!("[EVENTI] {}: toccato ({})", spec.id, spec.flag);
                    }
                }
            }
            Act::Open(_) => {
                if !spec.flag.is_empty() && containers.was_opened(&container_key(spec.id)) {
                    crate::karma::flag(spec.flag);
                    info!("[EVENTI] {}: aperto ({})", spec.id, spec.flag);
                }
            }
            Act::Scenery => {}
        }
    }
    let t = time.elapsed_secs();
    for (m, mut tf) in &mut moving {
        match m {
            Moving::Breath => tf.scale = Vec3::new(1.0, 1.0 + (t * 1.7).sin() * 0.02, 1.0),
            Moving::Bob => {
                tf.translation.y = (t * 0.9).sin() * 0.05;
                tf.rotation = Quat::from_rotation_z((t * 0.7).sin() * 0.04);
            }
            Moving::Orbit(phase) => {
                let a = t * 0.5 + phase;
                tf.translation = Vec3::new(
                    a.cos() * 2.2,
                    1.4 + (t * 1.3 + phase).sin() * 0.3,
                    a.sin() * 2.2,
                );
            }
        }
    }
}

/// Sistema: gli eventi ripetuti che ricominciano tornano com'erano (sblocchi e mobili).
fn restart_events(
    mut missions: ResMut<Missions>,
    mut karma: ResMut<crate::karma::Karma>,
    mut containers: ResMut<crate::containers::Containers>,
) {
    if missions.restarted.is_empty() {
        return;
    }
    for id in missions.take_restarted() {
        for f in reset_flags(&id) {
            karma.unlocks.remove(*f);
        }
        containers.forget(&container_key(&id));
        info!("[EVENTI] {id}: torna com'era");
    }
}

/// Sistema: la campana di Fontebruma suona nella nebbia finché si cerca il cippo (EC-A1-12).
fn bell(
    mut commands: Commands,
    time: Res<Time>,
    missions: Res<Missions>,
    sound: Option<Res<crate::bells::BellSound>>,
    players: Query<&GlobalTransform, With<crate::player::Player>>,
    mut timer: Local<f32>,
) {
    let (Some(sound), Ok(player)) = (sound, players.single()) else {
        return;
    };
    if crate::region::current() != Region::Nord || missions.step_of("eca12") != Some(1) {
        return;
    }
    *timer -= time.delta_secs();
    if *timer > 0.0 {
        return;
    }
    *timer = BELL_GAP;
    let me = player.translation();
    let to = (CHURCH - me.xz()).normalize_or_zero();
    let at = me + Vec3::new(to.x, 0.0, to.y) * BELL_FROM + Vec3::Y * 12.0;
    crate::bells::strike_at(&mut commands, &sound, at);
    info!("[EVENTI] eca12: un rintocco dalla nebbia");
}

/// Sistema: i fuochi azzurri ridanno vigore, magia e vita, una volta sola (EC-A1-08).
fn blue_fires(
    missions: Res<Missions>,
    karma: Res<crate::karma::Karma>,
    mut vitals: ResMut<crate::vitals::Vitals>,
    mut health: Query<&mut crate::player::PlayerHealth>,
) {
    const DONE: &str = "fuochi-azzurri-ricarica";
    if !missions.unlocked("fuochi-azzurri") || karma.unlocks.contains(DONE) {
        return;
    }
    vitals.vigor = vitals.vigor_max;
    vitals.magic = vitals.magic_max;
    for mut h in &mut health {
        h.current = h.max;
    }
    crate::karma::flag(DONE);
    info!("[EVENTI] eca08: vigore, magia e vita al massimo");
}

/// Crea la cosa di un evento.
fn spawn(
    commands: &mut Commands,
    (meshes, materials): &mut (ResMut<Assets<Mesh>>, ResMut<Assets<StandardMaterial>>),
    field: &crate::terrain::TerrainField,
    spec: &Spec,
) {
    let mut mat = |c: Color, glow: LinearRgba, rough: f32| {
        materials.add(StandardMaterial {
            base_color: c,
            emissive: glow,
            perceptual_roughness: rough,
            ..default()
        })
    };
    let ground = field.height_at(spec.at.x, spec.at.y);
    let water = crate::terrain::SEA_LEVEL;
    let y = if spec.name == "barca" {
        water.max(ground)
    } else {
        ground
    };
    let root = commands
        .spawn((
            NorthProp(spec.name),
            crate::scene::SceneNode,
            Transform::from_xyz(spec.at.x, y, spec.at.y),
            Visibility::default(),
        ))
        .id();
    let mut parts: Vec<Entity> = Vec::new();
    let mut part =
        |commands: &mut Commands, mesh: Mesh, m: &Handle<StandardMaterial>, t: Transform| {
            parts.push(
                commands
                    .spawn((Mesh3d(meshes.add(mesh)), MeshMaterial3d(m.clone()), t))
                    .id(),
            );
        };
    match spec.name {
        // Il cervo bianco: corpo, collo, testa, zampe e palchi, appena luminoso nella luce dell'alba.
        "cervo" | "cervo-quercia" => {
            let white = mat(
                Color::srgb(0.86, 0.85, 0.8),
                LinearRgba::rgb(0.05, 0.05, 0.045),
                0.85,
            );
            let horn = mat(Color::srgb(0.5, 0.42, 0.32), LinearRgba::BLACK, 0.7);
            let body = commands
                .spawn((Moving::Breath, Transform::default(), Visibility::default()))
                .id();
            let mut deer = |commands: &mut Commands,
                            mesh: Mesh,
                            m: &Handle<StandardMaterial>,
                            t: Transform| {
                let e = commands
                    .spawn((Mesh3d(meshes.add(mesh)), MeshMaterial3d(m.clone()), t))
                    .id();
                commands.entity(body).add_child(e);
            };
            // Il davanti è verso -Z: corpo disteso, collo e muso in avanti.
            let upright = |a: f32| Quat::from_rotation_x(-a);
            deer(
                commands,
                Capsule3d::new(0.26, 0.8).into(),
                &white,
                Transform::from_xyz(0.0, 1.0, 0.0)
                    .with_rotation(upright(std::f32::consts::FRAC_PI_2)),
            );
            deer(
                commands,
                Capsule3d::new(0.11, 0.42).into(),
                &white,
                Transform::from_xyz(0.0, 1.38, -0.55).with_rotation(upright(0.6)),
            );
            deer(
                commands,
                Capsule3d::new(0.1, 0.26).into(),
                &white,
                Transform::from_xyz(0.0, 1.62, -0.8).with_rotation(upright(1.3)),
            );
            deer(
                commands,
                Sphere::new(0.07).into(),
                &white,
                Transform::from_xyz(0.0, 1.1, 0.56),
            );
            for (x, z) in [(-0.14, -0.36), (0.14, -0.36), (-0.14, 0.38), (0.14, 0.38)] {
                deer(
                    commands,
                    Cylinder::new(0.04, 0.8).into(),
                    &white,
                    Transform::from_xyz(x, 0.4, z),
                );
            }
            for s in [-1.0f32, 1.0] {
                // Due stanghe che si aprono all'indietro, ognuna con due punte in avanti.
                deer(
                    commands,
                    Cylinder::new(0.022, 0.6).into(),
                    &horn,
                    Transform::from_xyz(s * 0.16, 1.98, -0.66).with_rotation(
                        Quat::from_rotation_z(-s * 0.5) * Quat::from_rotation_x(0.35),
                    ),
                );
                for (y, z) in [(1.95, -0.72), (2.12, -0.62)] {
                    deer(
                        commands,
                        Cylinder::new(0.015, 0.22).into(),
                        &horn,
                        Transform::from_xyz(s * (0.16 + (y - 1.8) * 0.5), y, z - 0.08)
                            .with_rotation(upright(0.9)),
                    );
                }
            }
            // Guarda verso la quercia antica, a sud-ovest.
            commands.entity(root).insert(
                Transform::from_xyz(spec.at.x, y, spec.at.y)
                    .with_rotation(Quat::from_rotation_y(-2.4)),
            );
            parts.push(body);
        }
        // Il baule muschioso fra le radici della quercia antica.
        "baule-radici" => {
            let wood = mat(Color::srgb(0.3, 0.33, 0.2), LinearRgba::BLACK, 0.95);
            part(
                commands,
                Cuboid::new(0.8, 0.45, 0.55).into(),
                &wood,
                Transform::from_xyz(0.0, 0.2, 0.0).with_rotation(Quat::from_rotation_y(0.5)),
            );
        }
        // La barca alla deriva fra i giunchi: fondo, fiancate, panca e la cassa a bordo.
        "barca" => {
            let wood = mat(Color::srgb(0.4, 0.3, 0.2), LinearRgba::BLACK, 0.85);
            let hull = commands
                .spawn((Moving::Bob, Transform::default(), Visibility::default()))
                .id();
            let mut boat = |commands: &mut Commands, mesh: Mesh, t: Transform| {
                let e = commands
                    .spawn((Mesh3d(meshes.add(mesh)), MeshMaterial3d(wood.clone()), t))
                    .id();
                commands.entity(hull).add_child(e);
            };
            boat(
                commands,
                Cuboid::new(1.2, 0.12, 3.6).into(),
                Transform::from_xyz(0.0, 0.0, 0.0),
            );
            for s in [-1.0f32, 1.0] {
                boat(
                    commands,
                    Cuboid::new(0.08, 0.45, 3.6).into(),
                    Transform::from_xyz(s * 0.62, 0.2, 0.0)
                        .with_rotation(Quat::from_rotation_z(s * 0.25)),
                );
            }
            boat(
                commands,
                Cuboid::new(1.2, 0.08, 0.3).into(),
                Transform::from_xyz(0.0, 0.3, 0.6),
            );
            boat(
                commands,
                Cone::new(0.62, 0.9).into(),
                Transform::from_xyz(0.0, 0.1, -2.2)
                    .with_rotation(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2))
                    .with_scale(Vec3::new(1.0, 1.0, 0.4)),
            );
            boat(
                commands,
                Cuboid::new(0.7, 0.4, 0.5).into(),
                Transform::from_xyz(0.0, 0.26, -0.8),
            );
            commands.entity(root).insert(
                Transform::from_xyz(spec.at.x, y, spec.at.y)
                    .with_rotation(Quat::from_rotation_y(0.7)),
            );
            parts.push(hull);
        }
        // La corda bassa fra due paletti, attraverso il sentiero.
        "corda" => {
            let rope = mat(Color::srgb(0.55, 0.45, 0.3), LinearRgba::BLACK, 0.9);
            let stake = mat(Color::srgb(0.35, 0.25, 0.15), LinearRgba::BLACK, 0.9);
            for x in [-2.2f32, 2.2] {
                part(
                    commands,
                    Cylinder::new(0.05, 0.7).into(),
                    &stake,
                    Transform::from_xyz(x, 0.3, 0.0),
                );
            }
            part(
                commands,
                Cylinder::new(0.012, 4.4).into(),
                &rope,
                Transform::from_xyz(0.0, 0.22, 0.0)
                    .with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_2)),
            );
        }
        // Il carretto del sale con la ruota di destra affondata nel fango.
        "carretto" => {
            let wood = mat(Color::srgb(0.45, 0.33, 0.2), LinearRgba::BLACK, 0.9);
            let salt = mat(Color::srgb(0.88, 0.87, 0.84), LinearRgba::BLACK, 0.95);
            let mud = mat(Color::srgb(0.24, 0.18, 0.12), LinearRgba::BLACK, 1.0);
            let tilt = Quat::from_rotation_z(0.12);
            part(
                commands,
                Cuboid::new(1.4, 0.5, 2.2).into(),
                &wood,
                Transform::from_xyz(0.0, 0.75, 0.0).with_rotation(tilt),
            );
            for (x, z) in [(-0.25f32, -0.4f32), (0.25, 0.3), (-0.1, 0.5)] {
                part(
                    commands,
                    Cuboid::new(0.45, 0.35, 0.45).into(),
                    &salt,
                    Transform::from_xyz(x, 1.15 + x * 0.12, z).with_rotation(tilt),
                );
            }
            for (x, y) in [(-0.8f32, 0.5f32), (0.8, 0.3)] {
                part(
                    commands,
                    Cylinder::new(0.5, 0.1).into(),
                    &wood,
                    Transform::from_xyz(x, y, 0.0)
                        .with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_2)),
                );
            }
            part(
                commands,
                Cylinder::new(0.9, 0.06).into(),
                &mud,
                Transform::from_xyz(0.8, 0.03, 0.0),
            );
            part(
                commands,
                Cylinder::new(0.04, 1.8).into(),
                &wood,
                Transform::from_xyz(0.0, 0.6, -1.9).with_rotation(Quat::from_rotation_x(1.3)),
            );
        }
        // La quercia spaccata: due mezzi tronchi anneriti che si aprono, e la brace nel cuore.
        "quercia-spaccata" => {
            let burnt = mat(Color::srgb(0.13, 0.11, 0.1), LinearRgba::BLACK, 0.95);
            let ember = mat(
                Color::srgb(0.9, 0.4, 0.1),
                LinearRgba::rgb(6.0, 1.8, 0.3),
                0.5,
            );
            for s in [-1.0f32, 1.0] {
                part(
                    commands,
                    Cylinder::new(0.55, 5.0).into(),
                    &burnt,
                    Transform::from_xyz(s * 0.55, 2.3, 0.0)
                        .with_rotation(Quat::from_rotation_z(-s * 0.18))
                        .with_scale(Vec3::new(0.55, 1.0, 1.0)),
                );
            }
            part(
                commands,
                Sphere::new(0.18).into(),
                &ember,
                Transform::from_xyz(0.0, 0.8, 0.0),
            );
            parts.push(
                commands
                    .spawn((
                        PointLight {
                            intensity: 60_000.0,
                            range: 8.0,
                            color: Color::srgb(1.0, 0.55, 0.2),
                            shadow_maps_enabled: false,
                            ..default()
                        },
                        Transform::from_xyz(0.0, 1.0, 0.0),
                    ))
                    .id(),
            );
        }
        // Tre globi di Luce Viva che girano piano sopra l'acqua bassa.
        "fuochi-azzurri" => {
            let blue = mat(
                Color::srgb(0.5, 0.8, 1.0),
                LinearRgba::rgb(2.0, 6.0, 14.0),
                0.3,
            );
            for k in 0..3 {
                let phase = k as f32 * std::f32::consts::TAU / 3.0;
                parts.push(
                    commands
                        .spawn((
                            Moving::Orbit(phase),
                            Mesh3d(meshes.add(Sphere::new(0.16))),
                            MeshMaterial3d(blue.clone()),
                            PointLight {
                                intensity: 40_000.0,
                                range: 7.0,
                                color: Color::srgb(0.5, 0.75, 1.0),
                                shadow_maps_enabled: false,
                                ..default()
                            },
                            Transform::from_xyz(phase.cos() * 2.2, 1.4, phase.sin() * 2.2),
                        ))
                        .id(),
                );
            }
        }
        // Un fungo d'argento che brilla fra le radici.
        "fungo-1" | "fungo-2" | "fungo-3" => {
            let stem = mat(Color::srgb(0.85, 0.85, 0.8), LinearRgba::BLACK, 0.7);
            let cap = mat(
                Color::srgb(0.78, 0.82, 0.88),
                LinearRgba::rgb(0.6, 0.7, 0.9),
                0.25,
            );
            part(
                commands,
                Cylinder::new(0.035, 0.16).into(),
                &stem,
                Transform::from_xyz(0.0, 0.08, 0.0),
            );
            part(
                commands,
                Sphere::new(0.1).into(),
                &cap,
                Transform::from_xyz(0.0, 0.17, 0.0).with_scale(Vec3::new(1.0, 0.45, 1.0)),
            );
        }
        // Il tronco cavo steso sulla riva, con la bocca verso l'acqua.
        "tronco-cavo" => {
            let bark = mat(Color::srgb(0.3, 0.22, 0.15), LinearRgba::BLACK, 0.95);
            let dark = mat(Color::srgb(0.05, 0.04, 0.03), LinearRgba::BLACK, 1.0);
            part(
                commands,
                Cylinder::new(0.45, 3.2).into(),
                &bark,
                Transform::from_xyz(0.0, 0.4, 0.0)
                    .with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_2)),
            );
            part(
                commands,
                Cylinder::new(0.33, 0.02).into(),
                &dark,
                Transform::from_xyz(1.61, 0.4, 0.0)
                    .with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_2)),
            );
        }
        // Il cippo dei fondatori: un pilastro di pietra con la tettoia e una lanterna accesa.
        "cippo" => {
            let stone = mat(Color::srgb(0.36, 0.37, 0.34), LinearRgba::BLACK, 0.95);
            let wood = mat(Color::srgb(0.4, 0.28, 0.16), LinearRgba::BLACK, 0.9);
            // La cassetta votiva ai piedi del cippo.
            part(
                commands,
                Cuboid::new(0.45, 0.3, 0.32).into(),
                &wood,
                Transform::from_xyz(0.0, 0.15, 0.45),
            );
            let flame = mat(
                Color::srgb(1.0, 0.8, 0.4),
                LinearRgba::rgb(8.0, 5.0, 1.5),
                0.4,
            );
            part(
                commands,
                Cuboid::new(0.5, 1.3, 0.5).into(),
                &stone,
                Transform::from_xyz(0.0, 0.65, 0.0),
            );
            part(
                commands,
                Cuboid::new(0.8, 0.1, 0.8).into(),
                &stone,
                Transform::from_xyz(0.0, 1.62, 0.0),
            );
            part(
                commands,
                Sphere::new(0.07).into(),
                &flame,
                Transform::from_xyz(0.0, 1.45, 0.0),
            );
            parts.push(
                commands
                    .spawn((
                        PointLight {
                            intensity: 30_000.0,
                            range: 9.0,
                            color: Color::srgb(1.0, 0.8, 0.5),
                            shadow_maps_enabled: false,
                            ..default()
                        },
                        Transform::from_xyz(0.0, 1.45, 0.0),
                    ))
                    .id(),
            );
        }
        _ => {}
    }
    if let Act::Open(kind) = spec.act {
        // Sulla barca la cassa sta a bordo; altrove all'altezza giusta della cosa.
        let at = match spec.name {
            "barca" => Vec3::new(0.0, 0.5, -0.4),
            "quercia-spaccata" => Vec3::new(0.0, 0.9, 0.0),
            "tronco-cavo" => Vec3::new(1.4, 0.4, 0.0),
            "cippo" => Vec3::new(0.0, 0.25, 0.45),
            _ => Vec3::new(0.0, 0.4, 0.0),
        };
        parts.push(
            commands
                .spawn(crate::containers::bundle(
                    kind,
                    at,
                    container_key(spec.id),
                    // La cassa della barca è chiusa a chiave; gli altri mobili degli eventi no.
                    if spec.name == "barca" { "atto1" } else { OPEN },
                ))
                .id(),
        );
    }
    commands.entity(root).add_children(&parts);
}

pub fn plugin(app: &mut App) {
    app.add_systems(
        Update,
        (
            north_events.after(crate::entities::interact),
            restart_events,
            bell,
            blue_fires,
        )
            .run_if(in_state(crate::AppState::Playing)),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_event_thing_belongs_to_an_event_step() {
        let m = Missions::default();
        for spec in SPECS {
            let q = m
                .list
                .iter()
                .find(|q| q.id == spec.id)
                .unwrap_or_else(|| panic!("{}: manca l'evento {}", spec.name, spec.id));
            assert!(q.event, "{} è un evento", spec.id);
            assert!(
                spec.step < q.steps.len(),
                "{}: tappa {}",
                spec.name,
                spec.step
            );
            // Lo sblocco che la cosa dà è quello che la sua tappa chiede.
            if !spec.flag.is_empty() {
                assert!(
                    q.steps[spec.step]
                        .when
                        .iter()
                        .any(|w| format!("{w:?}").contains(spec.flag)),
                    "{}: la tappa non chiede {}",
                    spec.name,
                    spec.flag
                );
            }
            if let Act::Open(_) = spec.act {
                assert!(contents(&container_key(spec.id)).is_some(), "{}", spec.id);
            }
        }
    }

    #[test]
    fn a_thing_waits_for_its_step_hours_and_weather() {
        let by = |n: &str| *SPECS.iter().find(|s| s.name == n).expect("cosa");
        let s = by("barca"); // dalle 18 alle 22
        assert!(open_now(&s, Some(0), false, 19.0, Kind::Clear));
        assert!(!open_now(&s, Some(0), false, 12.0, Kind::Clear));
        assert!(!open_now(&s, Some(1), false, 19.0, Kind::Clear));
        assert!(!open_now(&s, Some(0), true, 19.0, Kind::Clear));
        let f = by("fungo-1"); // solo con la pioggia
        assert!(open_now(&f, Some(0), false, 3.0, Kind::Rain));
        assert!(!open_now(&f, Some(0), false, 3.0, Kind::Fog));
    }

    #[test]
    fn repeated_events_reset_what_the_world_gave() {
        let m = Missions::default();
        for id in ["eca05", "eca11"] {
            let q = m.list.iter().find(|q| q.id == id).expect(id);
            assert!(q.repeat.is_some(), "{id} si ripete");
            assert!(!reset_flags(id).is_empty(), "{id}");
        }
    }
}
