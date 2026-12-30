//! Le cose nel mondo della trama dell'Atto I, la Piana delle Brume (ADR 0076): le casse dei tre
//! Nodi di Risonanza e il forziere del Bivacco, il cilindro accordato sull'altare delle Nove
//! Querce, la luce in cima alla Torre Muschiosa e il Bivacco che passa ai disertori di Valerio.
//! La storia è in `assets/quests/atto1/missioni.txt`; chi compare solo in un punto della storia ha
//! `presenza:` in `assets/world/nord/abitanti.txt` (`story.rs`).

use crate::quests::missions::Missions;
use crate::region::Region;
use crate::terrain::TerrainField;
use one_engine::prelude::*;

/// Come si presenta una cassa della trama.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Look {
    /// Una cassa di legno cerchiata di rame.
    Chest,
    /// La stessa, verde di alghe, sul fondale.
    Sunken,
    /// Un nido di rametti ai piedi di un albero (la gazza di Barnaba).
    Nest,
    /// Un mucchietto di noduli rossicci sulla riva (il ferro lacustre).
    Ore,
}

/// Le casse della trama: chiave del contenuto, punto, aspetto, da quale tappa di quale missione.
const CHESTS: [(&str, Vec2, Look, &str, usize); 10] = [
    // MP-A1-03: il primo nodo fra i pilastri dell'Acquedotto Sommerso.
    (
        "atto1:acquedotto",
        Vec2::new(-106.5, 258.0),
        Look::Chest,
        "mpa103",
        2,
    ),
    // MP-A1-03: il secondo sul fondale fra il pontile di Olmo e il centro del lago.
    (
        "atto1:lago",
        Vec2::new(-50.0, 160.0),
        Look::Sunken,
        "mpa103",
        2,
    ),
    // MP-A1-03: il terzo nelle casse dell'isolotto, dove discutono Freydis e Vago.
    (
        "atto1:isolotto",
        Vec2::new(-108.0, 154.5),
        Look::Chest,
        "mpa103",
        4,
    ),
    // MP-A1-05: il forziere del capitano al Bivacco del Nord, con gli Ordini Sigillati.
    (
        "atto1:bivacco",
        Vec2::new(33.5, -493.0),
        Look::Chest,
        "mpa105",
        0,
    ),
    // QS-A1-11: il bauletto di Renzo e Sereno sulla riva del Rio, vicino alla foce.
    ("atto1:bauletto", BAULETTO, Look::Chest, "qsa111", 1),
    // QS-A1-08: tre mucchietti di ferro lacustre sulla riva sud del Grande Lago.
    ("atto1:ferro-1", LAKE_IRON[0], Look::Ore, "qsa108", 1),
    ("atto1:ferro-2", LAKE_IRON[1], Look::Ore, "qsa108", 1),
    ("atto1:ferro-3", LAKE_IRON[2], Look::Ore, "qsa108", 1),
    // QS-A1-18: la cassa stagna dei genitori di Pietro, accanto alla prua spezzata.
    ("atto1:palafitta", STILT_CHEST, Look::Sunken, "qsa118", 2),
    // QS-A1-19: il nido della gazza che ha rubato il cucchiaio di Barnaba.
    ("atto1:gazza", MAGPIE_NEST, Look::Nest, "qsa119", 2),
];

/// Il bauletto del Corriere in Rosso (QS-A1-11).
const BAULETTO: Vec2 = Vec2::new(292.0, 405.0);
/// I mucchietti di ferro lacustre (QS-A1-08).
const LAKE_IRON: [Vec2; 3] = [
    Vec2::new(-128.0, 233.0),
    Vec2::new(-110.0, 236.0),
    Vec2::new(-92.0, 233.0),
];
/// La cassa stagna sotto la palafitta grande (QS-A1-18).
const STILT_CHEST: Vec2 = Vec2::new(-186.0, 116.0);
/// Il nido della gazza, ai piedi della grande quercia a ovest della collina (QS-A1-19).
const MAGPIE_NEST: Vec2 = Vec2::new(303.0, 44.0);

/// L'«edificio» della cassa stagna sotto la palafitta: aperta, perché si apre in apnea.
pub const OPEN_SUNKEN: &str = "atto1-fondale";

/// I sassi parlanti di Barnaba (QS-A1-19): nome, punto, e la tappa che ne raddrizza l'asta.
pub const TALKING_STONES: [(&str, Vec2, usize); 3] = [
    ("Sasso Severo", Vec2::new(372.0, 38.0), 3),
    ("Zio Muschio", Vec2::new(344.0, 30.0), 4),
    ("Sasso Muto", Vec2::new(364.0, 58.0), 5),
];

/// Il contenuto delle casse della trama (`containers::initial`).
pub fn chest_contents(key: &str) -> Option<Vec<(crate::inventory::ItemKind, u32)>> {
    use crate::inventory::{ItemKind::*, Relic};
    Some(match key {
        "atto1:acquedotto" => vec![(Relic(Relic::ResonanceNode), 1), (Coin, 12)],
        "atto1:lago" => vec![(Relic(Relic::ResonanceNode), 1), (HealthPotion, 1)],
        "atto1:isolotto" => vec![(Relic(Relic::ResonanceNode), 1), (Arrow, 6)],
        "atto1:bivacco" => vec![(Relic(Relic::SealedOrders), 1), (Coin, 30)],
        "atto1:bauletto" => vec![(Relic(Relic::CipherCasket), 1)],
        "atto1:ferro-1" | "atto1:ferro-2" | "atto1:ferro-3" => vec![(Relic(Relic::LakeIron), 1)],
        "atto1:palafitta" => vec![(Relic(Relic::TwinCompass), 1), (Coin, 6)],
        "atto1:gazza" => vec![(Relic(Relic::SilverSpoon), 1), (Coin, 3)],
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
    // La muraglia: picchi di basalto con la neve in cima.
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
                    Mesh3d(meshes.add(Cone::new(radius * 0.355, cap))),
                    MeshMaterial3d(snow.clone()),
                    Transform::from_xyz(x, height - 10.0 - cap / 2.0 + 1.0, z),
                ))
                .id(),
        );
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
    for (key, at, look, id, step) in CHESTS {
        if chests.iter().any(|c| c.0 == key) || !(reached(&missions, id, step) || !missions.enabled)
        {
            continue;
        }
        let ground = field.height_at(at.x, at.y);
        let mat = |materials: &mut Assets<StandardMaterial>, c: Color, metal: f32| {
            materials.add(StandardMaterial {
                base_color: c,
                metallic: metal,
                perceptual_roughness: if metal > 0.0 { 0.45 } else { 0.9 },
                ..default()
            })
        };
        let root = commands
            .spawn((
                StoryChest(key),
                crate::scene::SceneNode,
                Transform::from_xyz(at.x, ground, at.y).with_rotation(Quat::from_rotation_y(0.4)),
                Visibility::default(),
            ))
            .id();
        let mut parts = Vec::new();
        let kind = match look {
            Look::Chest | Look::Sunken => {
                let wood = mat(
                    &mut materials,
                    if look == Look::Sunken {
                        Color::srgb(0.28, 0.32, 0.26)
                    } else {
                        Color::srgb(0.42, 0.29, 0.17)
                    },
                    0.0,
                );
                let copper = mat(&mut materials, Color::srgb(0.62, 0.38, 0.2), 0.7);
                parts.push(
                    commands
                        .spawn((
                            Mesh3d(meshes.add(Cuboid::new(0.9, 0.5, 0.6))),
                            MeshMaterial3d(wood),
                            Transform::from_xyz(0.0, 0.25, 0.0),
                        ))
                        .id(),
                );
                for x in [-0.28f32, 0.28] {
                    parts.push(
                        commands
                            .spawn((
                                Mesh3d(meshes.add(Cuboid::new(0.06, 0.53, 0.63))),
                                MeshMaterial3d(copper.clone()),
                                Transform::from_xyz(x, 0.25, 0.0),
                            ))
                            .id(),
                    );
                }
                crate::containers::ContainerKind::Chest
            }
            Look::Nest => {
                // Un cerchio di rametti schiacciato, con la conca scura al centro.
                let twigs = mat(&mut materials, Color::srgb(0.36, 0.27, 0.17), 0.0);
                let dark = mat(&mut materials, Color::srgb(0.16, 0.12, 0.08), 0.0);
                parts.push(
                    commands
                        .spawn((
                            Mesh3d(meshes.add(Torus::new(0.14, 0.3))),
                            MeshMaterial3d(twigs),
                            Transform::from_xyz(0.0, 0.1, 0.0).with_scale(Vec3::new(1.0, 0.8, 1.0)),
                        ))
                        .id(),
                );
                parts.push(
                    commands
                        .spawn((
                            Mesh3d(meshes.add(Cylinder::new(0.2, 0.06))),
                            MeshMaterial3d(dark),
                            Transform::from_xyz(0.0, 0.05, 0.0),
                        ))
                        .id(),
                );
                crate::containers::ContainerKind::Nest
            }
            Look::Ore => {
                // Tre o quattro noduli rossicci mezzo affondati nella sabbia.
                let rust = mat(&mut materials, Color::srgb(0.45, 0.22, 0.12), 0.3);
                for (k, (x, z, r)) in [(0.0, 0.0, 0.16), (0.22, 0.1, 0.11), (-0.15, 0.16, 0.12)]
                    .into_iter()
                    .enumerate()
                {
                    parts.push(
                        commands
                            .spawn((
                                Mesh3d(meshes.add(Sphere::new(r).mesh().ico(1).unwrap())),
                                MeshMaterial3d(rust.clone()),
                                Transform::from_xyz(x, r * 0.5, z)
                                    .with_rotation(Quat::from_rotation_y(k as f32)),
                            ))
                            .id(),
                    );
                }
                crate::containers::ContainerKind::Heap
            }
        };
        parts.push(
            commands
                .spawn(crate::containers::bundle(
                    kind,
                    Vec3::new(0.0, if look == Look::Ore { 0.2 } else { 0.4 }, 0.0),
                    key.to_string(),
                    if key == "atto1:palafitta" {
                        OPEN_SUNKEN
                    } else {
                        "atto1"
                    },
                ))
                .id(),
        );
        commands.entity(root).add_children(&parts);
        info!("[ATTO I] cassa {key} a {:.1} {:.1}", at.x, at.y);
    }
}

#[derive(Component)]
struct TalkingStone(usize);

/// Sistema: i sassi parlanti di Barnaba sulla collina (QS-A1-19), con l'asta di rame piegata dalla
/// burrasca finché la sua tappa non la raddrizza.
#[allow(clippy::too_many_arguments)]
fn talking_stones(
    mut commands: Commands,
    missions: Res<Missions>,
    field: Option<Res<TerrainField>>,
    stones: Query<(Entity, &TalkingStone, &Children)>,
    mut rods: Query<&mut Transform>,
    pbr: Option<Res<crate::pbr::PbrMaterials>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    if crate::region::current() != Region::Nord {
        return;
    }
    let Some(field) = field.filter(|f| f.is_current()) else {
        return;
    };
    let straight = |step: usize| missions.done("qsa119") || reached(&missions, "qsa119", step + 1);
    // L'asta: 2,4 m di rame, piegata di 50° finché non è raddrizzata.
    let rod = |straight: bool| {
        let tilt = if straight { 0.0 } else { 0.9 };
        Transform::from_xyz(0.0, 0.8, 0.0).with_rotation(Quat::from_rotation_z(tilt))
            * Transform::from_xyz(0.0, 1.2, 0.0)
    };
    if stones.is_empty() {
        // La pietra degli edifici (PBR); prima che sia pronta, un grigio scuro qualunque.
        let rock = pbr.map_or_else(
            || {
                materials.add(StandardMaterial {
                    base_color: Color::srgb(0.36, 0.37, 0.34),
                    perceptual_roughness: 0.95,
                    ..default()
                })
            },
            |p| p.get(crate::pbr::Mat::Stone),
        );
        let copper = materials.add(StandardMaterial {
            base_color: Color::srgb(0.62, 0.38, 0.2),
            metallic: 0.8,
            perceptual_roughness: 0.4,
            ..default()
        });
        for (i, (name, at, step)) in TALKING_STONES.into_iter().enumerate() {
            let ground = field.height_at(at.x, at.y);
            let stone = commands
                .spawn((
                    TalkingStone(i),
                    Name::new(name),
                    crate::scene::SceneNode,
                    Transform::from_xyz(at.x, ground, at.y)
                        .with_rotation(Quat::from_rotation_y(i as f32 * 1.7)),
                    Visibility::default(),
                    one_engine::physics::prelude::RigidBody::Static,
                    one_engine::physics::prelude::Collider::sphere(0.7),
                ))
                .id();
            let body = commands
                .spawn((
                    Mesh3d(meshes.add(crate::nature::rock(1.3 + i as f32 * 2.1))),
                    MeshMaterial3d(rock.clone()),
                    Transform::from_xyz(0.0, 0.15, 0.0).with_scale(Vec3::new(1.0, 1.1, 0.85)),
                ))
                .id();
            let bar = commands
                .spawn((
                    Mesh3d(meshes.add(Cylinder::new(0.035, 2.4))),
                    MeshMaterial3d(copper.clone()),
                    rod(straight(step)),
                ))
                .id();
            commands.entity(stone).add_children(&[body, bar]);
        }
        info!("[ATTO I] i sassi parlanti di Barnaba sono sulla collina");
        return;
    }
    for (_, stone, children) in &stones {
        let (_, _, step) = TALKING_STONES[stone.0];
        if let Some(mut t) = children.get(1).and_then(|c| rods.get_mut(*c).ok()) {
            let want = rod(straight(step));
            if t.rotation != want.rotation {
                *t = want;
            }
        }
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
        (
            story_chests,
            story_marks,
            talking_stones,
            bivouac_changes_hands,
            horizon,
        )
            .run_if(in_state(crate::AppState::Playing)),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::inventory::{ItemKind, Relic};

    #[test]
    fn every_story_chest_has_its_contents() {
        for (key, ..) in CHESTS {
            assert!(chest_contents(key).is_some(), "{key} senza contenuto");
        }
        // Corrado chiede tre noduli di ferro lacustre (QS-A1-08): sulla riva ce ne sono tre.
        let iron: u32 = CHESTS
            .iter()
            .filter_map(|(key, ..)| chest_contents(key))
            .flatten()
            .filter(|(k, _)| *k == ItemKind::Relic(Relic::LakeIron))
            .map(|(_, n)| n)
            .sum();
        assert_eq!(iron, 3);
    }

    #[test]
    fn the_talking_stones_follow_the_steps_of_barnaba() {
        let steps: Vec<usize> = TALKING_STONES.iter().map(|(_, _, s)| *s).collect();
        assert_eq!(steps, [3, 4, 5]);
        let m = crate::quests::missions::Missions::default();
        let q = m.list.iter().find(|q| q.id == "qsa119").expect("qsa119");
        for (name, at, step) in TALKING_STONES {
            assert!(
                q.steps[step].goal.contains(name),
                "la tappa {step} raddrizza {name}"
            );
            assert!(
                q.steps[step]
                    .when
                    .contains(&crate::quests::missions::When::Near(at, 2.5)),
                "{name} è dove dice la tappa"
            );
        }
    }
}
