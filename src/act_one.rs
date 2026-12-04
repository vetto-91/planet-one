//! Le cose nel mondo della trama dell'Atto I, la Piana delle Brume (ADR 0076): le casse dei tre
//! Nodi di Risonanza e il forziere del Bivacco, il cilindro accordato sull'altare delle Nove
//! Querce, la luce in cima alla Torre Muschiosa e il Bivacco che passa ai disertori di Valerio.
//! La storia è in `assets/quests/atto1/missioni.txt`; chi compare solo in un punto della storia ha
//! `presenza:` in `assets/world/nord/abitanti.txt` (`story.rs`).

use crate::quests::missions::Missions;
use crate::region::Region;
use crate::terrain::TerrainField;
use bevy::prelude::*;

/// Le casse della trama: chiave del contenuto, punto, sul fondale?, da quale tappa ci sono.
const CHESTS: [(&str, Vec2, bool, &str, usize); 4] = [
    // MP-A1-03: il primo nodo fra i pilastri dell'Acquedotto Sommerso.
    (
        "atto1:acquedotto",
        Vec2::new(-106.5, 258.0),
        false,
        "mpa103",
        2,
    ),
    // MP-A1-03: il secondo sul fondale fra il pontile di Olmo e il centro del lago.
    ("atto1:lago", Vec2::new(-50.0, 160.0), true, "mpa103", 2),
    // MP-A1-03: il terzo nelle casse dell'isolotto, dove discutono Freydis e Vago.
    (
        "atto1:isolotto",
        Vec2::new(-108.0, 154.5),
        false,
        "mpa103",
        4,
    ),
    // MP-A1-05: il forziere del capitano al Bivacco del Nord, con gli Ordini Sigillati.
    ("atto1:bivacco", Vec2::new(33.5, -493.0), false, "mpa105", 0),
];

/// Il contenuto delle casse della trama (`containers::initial`).
pub fn chest_contents(key: &str) -> Option<Vec<(crate::inventory::ItemKind, u32)>> {
    use crate::inventory::{ItemKind::*, Relic};
    Some(match key {
        "atto1:acquedotto" => vec![(Relic(Relic::ResonanceNode), 1), (Coin, 12)],
        "atto1:lago" => vec![(Relic(Relic::ResonanceNode), 1), (HealthPotion, 1)],
        "atto1:isolotto" => vec![(Relic(Relic::ResonanceNode), 1), (Arrow, 6)],
        "atto1:bivacco" => vec![(Relic(Relic::SealedOrders), 1), (Coin, 30)],
        _ => return None,
    })
}

/// L'altare delle Nove Querce, il santuario del Nord.
pub const NINE_OAKS: Vec2 = Vec2::new(-380.0, 130.0);
/// La Torre Muschiosa (MP-A1-04).
pub const MOSSY_TOWER: Vec2 = Vec2::new(-235.0, 20.0);
/// Il campo del Bivacco del Nord: dopo la torre ci stanno i disertori, non più i predoni.
pub const BIVOUAC: Vec2 = Vec2::new(30.0, -490.0);

/// Il campo dei banditi in `center` è tenuto dalla storia (il Bivacco dei disertori, dopo che
/// la torre ha aperto il cielo): lì i banditi non tornano (`places::keep_bandits`).
pub fn camp_held(center: Vec2, missions: &Missions) -> bool {
    crate::region::current() == Region::Nord
        && center.distance(BIVOUAC) < 1.0
        && missions.done("mpa104")
}

#[derive(Component)]
struct StoryChest(&'static str);

#[derive(Component)]
struct AltarCylinder;

#[derive(Component)]
struct TowerBeacon;

#[derive(Component)]
struct Horizon;

/// L'isola di Fontevivo vista dal continente: più vicina del vero (la camera vede fino a 1 km) e
/// ridotta in proporzione, nella direzione giusta della mappa comune (ADR 0075).
const ISLAND_AT: Vec2 = Vec2::new(0.0, 880.0);
const ISLAND_SCALE: f32 = 0.6;
/// La muraglia dell'Altopiano Glaciale, oltre l'Arco di Pietra.
const RIDGE_Z: f32 = -820.0;

/// Sistema: a cielo aperto (MP-A1-04) all'orizzonte compaiono a sud l'isola col suo faro e a nord
/// la muraglia di basalto e ghiaccio dell'Altopiano.
fn horizon(
    mut commands: Commands,
    missions: Res<Missions>,
    shown: Query<(), With<Horizon>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    if crate::region::current() != Region::Nord
        || !shown.is_empty()
        || !missions.unlocked("cielo-aperto")
    {
        return;
    }
    // Lontane quasi un chilometro: la nebbia di distanza le farebbe tutte d'un grigio scuro, e la
    // neve non si vedrebbe. Niente nebbia del motore, e colori già velati d'azzurro.
    let mat = |materials: &mut Assets<StandardMaterial>, c: Color| {
        materials.add(StandardMaterial {
            base_color: c,
            perceptual_roughness: 0.95,
            fog_enabled: false,
            ..default()
        })
    };
    let green = mat(&mut materials, Color::srgb(0.36, 0.45, 0.44));
    let white = mat(&mut materials, Color::srgb(0.86, 0.88, 0.9));
    let red = mat(&mut materials, Color::srgb(0.66, 0.3, 0.3));
    let basalt = mat(&mut materials, Color::srgb(0.3, 0.33, 0.4));
    let snow = mat(&mut materials, Color::srgb(0.88, 0.92, 0.98));
    let ice = mat(&mut materials, Color::srgb(0.66, 0.78, 0.9));
    let root = commands
        .spawn((
            Horizon,
            crate::scene::SceneNode,
            Transform::default(),
            Visibility::default(),
        ))
        .id();
    let mut parts = Vec::new();
    // L'isola: un dosso basso sul mare, e il faro dove sta sull'isola (`P-0400`).
    parts.push(
        commands
            .spawn((
                Mesh3d(meshes.add(Sphere::new(1.0).mesh().uv(32, 16))),
                MeshMaterial3d(green),
                Transform::from_xyz(ISLAND_AT.x, -6.0, ISLAND_AT.y)
                    .with_scale(Vec3::new(200.0, 26.0, 150.0) * ISLAND_SCALE),
            ))
            .id(),
    );
    let light = ISLAND_AT + Vec2::new(-14.0, 94.0) * ISLAND_SCALE;
    for (y0, h, m) in [(0.0, 14.0, &white), (14.0, 3.0, &red), (17.0, 4.0, &white)] {
        parts.push(
            commands
                .spawn((
                    Mesh3d(meshes.add(Cylinder::new(1.6, h))),
                    MeshMaterial3d(m.clone()),
                    Transform::from_xyz(light.x, 6.0 + y0 + h / 2.0, light.y),
                ))
                .id(),
        );
    }
    // La muraglia: picchi di basalto con la neve in cima e lingue di ghiacciaio fra l'uno e l'altro.
    for k in 0..34 {
        let x = -1250.0 + k as f32 * 76.0;
        let h01 = crate::world_props::hash01(Vec2::new(x, RIDGE_Z), 3.0);
        let height = 120.0 + h01 * 110.0;
        let radius = 110.0 + h01 * 70.0;
        let z = RIDGE_Z - crate::world_props::hash01(Vec2::new(x, 1.0), 7.0) * 90.0;
        parts.push(
            commands
                .spawn((
                    Mesh3d(meshes.add(Cone::new(radius, height))),
                    MeshMaterial3d(basalt.clone()),
                    Transform::from_xyz(x, height / 2.0 - 10.0, z),
                ))
                .id(),
        );
        // La neve: un cono un po' più largo del basalto alla stessa quota, così lo copre.
        let cap = height * 0.34;
        parts.push(
            commands
                .spawn((
                    Mesh3d(meshes.add(Cone::new(radius * 0.4, cap))),
                    MeshMaterial3d(snow.clone()),
                    Transform::from_xyz(x, height - 10.0 - cap / 2.0 + 1.0, z),
                ))
                .id(),
        );
        if k % 3 == 1 {
            parts.push(
                commands
                    .spawn((
                        Mesh3d(meshes.add(Cuboid::new(46.0, height * 0.55, 30.0))),
                        MeshMaterial3d(ice.clone()),
                        Transform::from_xyz(x + 38.0, height * 0.27 - 10.0, z + radius * 0.55),
                    ))
                    .id(),
            );
        }
    }
    commands.entity(root).add_children(&parts);
    info!("[ATTO I] all'orizzonte: l'isola a sud, l'Altopiano a nord");
}

/// Il passo della tappa raggiunto (a missione finita, il numero di tappe).
fn reached(missions: &Missions, id: &str, step: usize) -> bool {
    missions
        .step_if_started(id, true)
        .is_some_and(|s| s >= step)
}

/// Sistema: le casse della trama compaiono dalla loro tappa in poi.
fn story_chests(
    mut commands: Commands,
    missions: Res<Missions>,
    field: Option<Res<TerrainField>>,
    chests: Query<&StoryChest>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    if crate::region::current() != Region::Nord {
        return;
    }
    let Some(field) = field.filter(|f| f.is_current()) else {
        return;
    };
    for (key, at, sunken, id, step) in CHESTS {
        if chests.iter().any(|c| c.0 == key) || !(reached(&missions, id, step) || !missions.enabled)
        {
            continue;
        }
        let ground = field.height_at(at.x, at.y);
        let wood = materials.add(StandardMaterial {
            base_color: if sunken {
                Color::srgb(0.28, 0.32, 0.26)
            } else {
                Color::srgb(0.42, 0.29, 0.17)
            },
            perceptual_roughness: 0.9,
            ..default()
        });
        let copper = materials.add(StandardMaterial {
            base_color: Color::srgb(0.62, 0.38, 0.2),
            metallic: 0.7,
            perceptual_roughness: 0.45,
            ..default()
        });
        let root = commands
            .spawn((
                StoryChest(key),
                crate::scene::SceneNode,
                Transform::from_xyz(at.x, ground, at.y).with_rotation(Quat::from_rotation_y(0.4)),
                Visibility::default(),
            ))
            .with_children(|c| {
                c.spawn((
                    Mesh3d(meshes.add(Cuboid::new(0.9, 0.5, 0.6))),
                    MeshMaterial3d(wood),
                    Transform::from_xyz(0.0, 0.25, 0.0),
                ));
                for x in [-0.28f32, 0.28] {
                    c.spawn((
                        Mesh3d(meshes.add(Cuboid::new(0.06, 0.53, 0.63))),
                        MeshMaterial3d(copper.clone()),
                        Transform::from_xyz(x, 0.25, 0.0),
                    ));
                }
            })
            .id();
        let e = commands
            .spawn(crate::containers::bundle(
                crate::containers::ContainerKind::Chest,
                Vec3::new(0.0, 0.4, 0.0),
                key.to_string(),
                "atto1",
            ))
            .id();
        commands.entity(root).add_child(e);
        info!("[ATTO I] cassa {key} a {:.1} {:.1}", at.x, at.y);
    }
}

/// Sistema: il cilindro accordato sull'altare delle Nove Querce (MP-A1-03 compiuta) e il lume in
/// cima alla Torre Muschiosa (cielo aperto, MP-A1-04).
fn story_marks(
    mut commands: Commands,
    missions: Res<Missions>,
    field: Option<Res<TerrainField>>,
    cylinders: Query<(), With<AltarCylinder>>,
    beacons: Query<(), With<TowerBeacon>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    if crate::region::current() != Region::Nord {
        return;
    }
    let Some(field) = field.filter(|f| f.is_current()) else {
        return;
    };
    if cylinders.is_empty() && missions.done("mpa103") {
        let y = field.height_at(NINE_OAKS.x, NINE_OAKS.y);
        commands.spawn((
            AltarCylinder,
            crate::scene::SceneNode,
            Mesh3d(meshes.add(Cylinder::new(0.14, 0.5))),
            MeshMaterial3d(materials.add(StandardMaterial {
                base_color: Color::srgb(0.9, 0.6, 0.2),
                emissive: LinearRgba::rgb(3.0, 1.6, 0.4),
                ..default()
            })),
            Transform::from_xyz(NINE_OAKS.x, y + 1.35, NINE_OAKS.y),
        ));
        info!("[ATTO I] il cilindro è sull'altare delle Nove Querce");
    }
    if beacons.is_empty() && missions.unlocked("cielo-aperto") {
        let y = field.height_at(MOSSY_TOWER.x, MOSSY_TOWER.y)
            + crate::places::ruined_tower_top(Region::Nord)
            + 0.9;
        commands.spawn((
            TowerBeacon,
            crate::scene::SceneNode,
            Mesh3d(meshes.add(Sphere::new(0.1))),
            MeshMaterial3d(materials.add(StandardMaterial {
                base_color: Color::srgb(1.0, 0.75, 0.35),
                emissive: LinearRgba::rgb(40.0, 22.0, 6.0),
                unlit: true,
                ..default()
            })),
            PointLight {
                intensity: 400_000.0,
                range: 25.0,
                color: Color::srgb(1.0, 0.95, 0.8),
                shadow_maps_enabled: false,
                ..default()
            },
            Transform::from_xyz(MOSSY_TOWER.x + 1.0, y, MOSSY_TOWER.y + 1.0),
        ));
        info!("[ATTO I] il lume della Torre Muschiosa è acceso");
    }
}

/// I banditi dei campi (non quelli messi dalla storia).
type CampBandit = (
    With<crate::entities::Enemy>,
    Without<crate::story::StoryFoe>,
);

/// Sistema: quando i disertori prendono il Bivacco, i predoni che c'erano se ne vanno.
fn bivouac_changes_hands(
    mut commands: Commands,
    missions: Res<Missions>,
    enemies: Query<(Entity, &crate::entities::PatrolState), CampBandit>,
) {
    if !camp_held(BIVOUAC, &missions) {
        return;
    }
    for (e, patrol) in &enemies {
        if patrol
            .waypoints
            .first()
            .is_some_and(|p| p.xz().distance(BIVOUAC) < 20.0)
        {
            commands.entity(e).despawn();
            info!("[ATTO I] un predone lascia il Bivacco ai disertori");
        }
    }
}

pub fn plugin(app: &mut App) {
    app.add_systems(
        Update,
        (story_chests, story_marks, bivouac_changes_hands, horizon)
            .run_if(in_state(crate::AppState::Playing)),
    );
}
