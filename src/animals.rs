//! Animali dell'isola (ADR 0028). Non si salvano: si ricreano secondo ora e stagione.
//!
//! Mucche e pecore sono modelli glTF animati generati da `examples/forge_assets.rs`; gabbiani,
//! uccelli, galline, pesci e farfalle sono fatti nel codice. Dove stanno lo dice
//! `assets/world/isola.txt` (`gregge`, `pollaio`, `gabbiani`).

use crate::ambience::daylight;
use crate::daynight::GameClock;
use crate::debug_place::DebugPlace;
use crate::nature::{Blocked, blocked_map};
use crate::player::Player;
use crate::scene::SceneNode;
use crate::seasons::SeasonLook;
use crate::terrain::{SEA_LEVEL, TerrainField};
use crate::village::VillageInfo;
use crate::water::IslandSpec;
use crate::weather::{Noise, WeatherState};
use crate::world_props::hash01;
use one_engine::asset::RenderAssetUsages;
use one_engine::light::NotShadowCaster;
use one_engine::mesh::{Indices, PrimitiveTopology};
use one_engine::physics::prelude::*;
use one_engine::prelude::*;
use one_engine::world_serialization::WorldInstanceReady;
use std::f32::consts::{PI, TAU};
use std::time::Duration;

/// Clip nei `.glb`, in ordine alfabetico come le scrive `examples/forge_assets.rs`.
pub const CLIPS: [&str; 6] = ["Death", "Idle", "Jump", "Run", "Walk", "WalkSlow"];
const IDLE: usize = 1;
const RUN: usize = 3;
const WALK: usize = 5;

/// (file, scala, velocità al passo, di corsa)
const GRAZERS: [(&str, f32, f32, f32); 2] = [("cow", 0.3, 0.75, 3.2), ("sheep", 0.24, 0.65, 3.4)];
/// Sotto questa distanza (m) gli animali si allontanano dal giocatore.
const SHY: f32 = 3.2;
/// Sotto questa distanza (m) gli uccelli a terra si alzano in volo.
const SCARE: f32 = 7.5;
const BUTTERFLY_ROAM: f32 = 26.0;
const BUTTERFLIES: usize = 14;

/// Ogni animale: serve a ricrearli dopo un reset.
#[derive(Component)]
struct Animal;

#[derive(Resource)]
struct AnimalKit {
    graphs: Vec<(Handle<AnimationGraph>, Vec<AnimationNodeIndex>)>,
    scenes: Vec<Handle<WorldAsset>>,
    /// Mappe di micro-rilievo (normal, ARM) per il manto di `[mucca, pecora]`.
    coats: [(Handle<Image>, Handle<Image>); 2],
    hen_parts: Vec<(Handle<Mesh>, usize, Transform)>,
    hen_colors: Vec<Handle<StandardMaterial>>,
    hen_fixed: Vec<Handle<StandardMaterial>>,
    body: Handle<Mesh>,
    wing: Handle<Mesh>,
    butterfly_wing: Handle<Mesh>,
    gull: [Handle<StandardMaterial>; 2],
    songbird: [Handle<StandardMaterial>; 3],
    butterfly: [Handle<StandardMaterial>; 4],
}

/// Dove gli animali non possono andare.
#[derive(Resource)]
struct Pasture(Blocked);

/// Per il pilota automatico (`/animali`): quanto è fuori dal pascolo l'animale più lontano (m oltre
/// il raggio del suo pascolo, 0 se sono tutti dentro) e quanti scappano.
#[derive(Resource, Default, Debug)]
pub struct GrazerSummary {
    pub outside: f32,
    pub fleeing: usize,
    /// Le mucche (posizione in pianta).
    pub cows: Vec<Vec2>,
}

/// Mucca o pecora.
#[derive(Component)]
struct Grazer {
    kind: usize,
    home: Vec2,
    radius: f32,
    pos: Vec2,
    yaw: f32,
    target: Option<Vec2>,
    wait: f32,
    clip: usize,
    player: Option<Entity>,
    rng: u32,
    /// Non scappa dal giocatore (la pecora smarrita di EC-04, che ti segue).
    tame: bool,
    /// Secondi passati fermi contro un ostacolo o fuori dal pascolo senza riuscire a tornare.
    stuck: f32,
}

/// La pecora smarrita di EC-04 (ADR 0046, aggiornamento): impigliata nei rovi finché non la si
/// libera, poi segue il giocatore fino al pascolo e torna nel gregge.
#[derive(Component)]
struct LostSheep {
    freed: bool,
}

/// Dove si impiglia la pecora, e il centro del pascolo (stesso gregge di `isola.txt`).
pub const BRAMBLES: Vec2 = Vec2::new(46.0, 28.0);
pub const PASTURE: Vec2 = Vec2::new(34.0, 38.0);

/// Gallina che razzola attorno a un punto.
#[derive(Component)]
struct Hen {
    home: Vec2,
    radius: f32,
    pos: Vec2,
    yaw: f32,
    target: Option<Vec2>,
    wait: f32,
    rng: u32,
}

#[derive(Component)]
struct Gull {
    center: Vec2,
    radius: f32,
    height: f32,
    speed: f32,
    phase: f32,
    /// Quota in più per scavalcare faro e tetti.
    lift: f32,
}

/// Uccellino a terra: si alza quando ci si avvicina e torna dopo un po'.
#[derive(Component)]
struct Songbird {
    home: Vec3,
    flight: Option<Vec3>,
    away: f32,
    rng: u32,
}

#[derive(Component)]
struct Butterfly {
    home: Option<Vec3>,
    seed: f32,
}

/// Ampiezza e frequenza del battito d'ali di chi ha delle [`Wing`].
#[derive(Component)]
struct Flap {
    amp: f32,
    rate: f32,
    rest: f32,
}

#[derive(Component)]
struct Wing {
    side: f32,
}

// --- Regole ------------------------------------------------------------------------------------

/// Un animale può mettere le zampe qui?
fn walkable(field: &TerrainField, blocked: &Blocked, p: Vec2) -> bool {
    field.height_at(p.x, p.y) > SEA_LEVEL + 0.6
        && !field.in_fresh_water(p.x, p.y)
        && !blocked.is(p)
        && (field.height_at(p.x + 1.0, p.y) - field.height_at(p.x - 1.0, p.y)).abs() < 1.0
        && (field.height_at(p.x, p.y + 1.0) - field.height_at(p.x, p.y - 1.0)).abs() < 1.0
}

fn uniform(rng: &mut u32) -> f32 {
    (Noise::step(rng) + 1.0) * 0.5
}

/// Prova qualche punto a caso attorno a casa e restituisce il primo buono.
fn pick_spot(rng: &mut u32, home: Vec2, radius: f32, ok: impl Fn(Vec2) -> bool) -> Option<Vec2> {
    (0..10).find_map(|_| {
        let a = uniform(rng) * TAU;
        let r = radius * uniform(rng).sqrt();
        let p = home + Vec2::from_angle(a) * r;
        ok(p).then_some(p)
    })
}

/// Punto lontano dal giocatore in direzione opposta, se ci si può andare: si scappa dovunque
/// sull'isola, poi si torna al pascolo (segnalazione 2026-11-28_20-20-02).
fn flee_spot(pos: Vec2, from: Vec2, ok: impl Fn(Vec2) -> bool) -> Option<Vec2> {
    let away = (pos - from).normalize_or(Vec2::X);
    [10.0f32, 6.0, 3.5].into_iter().find_map(|dist| {
        [0.0f32, 0.5, -0.5, 1.0, -1.0, 1.6, -1.6]
            .into_iter()
            .find_map(|turn| {
                let p = pos + Vec2::from_angle(turn).rotate(away) * dist;
                ok(p).then_some(p)
            })
    })
}

/// Metà lunghezza del corpo (m) di mucca e pecora.
const GRAZER_HALF_LENGTH: [f32; 2] = [0.95, 0.65];
/// Distanza minima fra i centri di due animali (m).
const GRAZER_SPACE: [f32; 2] = [2.1, 1.5];
/// Dopo quanti secondi incastrato un animale torna al pascolo (se il giocatore non c'è).
const STUCK_SECS: f32 = 20.0;

/// Spinta (m/s) che allontana un animale da quelli troppo vicini.
fn separation(me: Entity, pos: Vec2, kind: usize, others: &[(Entity, Vec2, usize)]) -> Vec2 {
    others
        .iter()
        .filter(|(e, ..)| *e != me)
        .filter_map(|(e, p, k)| {
            let space = (GRAZER_SPACE[kind.min(1)] + GRAZER_SPACE[(*k).min(1)]) / 2.0;
            let d = pos - *p;
            let len = d.length();
            (len < space).then(|| {
                // Due animali nello stesso punto: si separano in versi opposti.
                let dir = if len >= 1e-3 {
                    d / len
                } else if me.to_bits() > e.to_bits() {
                    Vec2::X
                } else {
                    Vec2::NEG_X
                };
                dir * (space - len)
            })
        })
        .fold(Vec2::ZERO, |a, b| a + b)
}

/// Avvicina l'angolo `yaw` a `want` senza fare il giro lungo.
fn turn_to(yaw: f32, want: f32, step: f32) -> f32 {
    let delta = (want - yaw + PI).rem_euclid(TAU) - PI;
    yaw + delta.clamp(-step, step)
}

/// Un ostacolo solido (muro, albero, altro animale, giocatore) sta davanti a `from` entro `dist`,
/// per una sfera di raggio `radius`?
#[allow(clippy::too_many_arguments)]
fn blocked_ahead(
    spatial: &SpatialQuery,
    grounds: &Query<(), With<crate::scene::Ground>>,
    parents: &Query<&ChildOf>,
    me: Entity,
    from: Vec3,
    dir: Vec2,
    dist: f32,
    radius: f32,
) -> bool {
    let Ok(d) = Dir3::new(Vec3::new(dir.x, 0.0, dir.y)) else {
        return false;
    };
    // Una sfera invece di un raggio: il raggio passava di sbieco sugli spigoli e accanto agli altri
    // animali.
    spatial
        .cast_shape_predicate(
            &Collider::sphere(radius),
            from,
            Quat::IDENTITY,
            d,
            &ShapeCastConfig::from_max_distance(dist),
            &SpatialQueryFilter::from_excluded_entities([me]),
            // Il corpo dell'animale (un collider figlio) non è un ostacolo per sé stesso.
            &|e| !grounds.contains(e) && parents.get(e).map_or(true, |p| p.parent() != me),
        )
        .is_some()
}

// --- Mesh e materiali --------------------------------------------------------------------------

/// Ala d'uccello sagomata a due sezioni con curvatura portante e punte sfumate.
fn wing_mesh() -> Mesh {
    let pos = vec![
        [0.0, 0.00, -0.44],
        [0.48, 0.045, -0.34],
        [1.00, 0.01, -0.06],
        [1.00, 0.00, 0.18],
        [0.52, 0.03, 0.36],
        [0.0, 0.00, 0.46],
    ];
    let col = vec![
        [1.0, 1.0, 1.0, 1.0],
        [0.98, 0.98, 0.98, 1.0],
        [0.52, 0.52, 0.55, 1.0],
        [0.48, 0.48, 0.52, 1.0],
        [0.94, 0.94, 0.94, 1.0],
        [1.0, 1.0, 1.0, 1.0],
    ];
    let uv = vec![
        [0.0, 0.0],
        [0.5, 0.1],
        [1.0, 0.35],
        [1.0, 0.65],
        [0.5, 0.85],
        [0.0, 1.0],
    ];
    let mut m = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    );
    m.insert_attribute(Mesh::ATTRIBUTE_POSITION, pos);
    m.insert_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 1.0, 0.0]; 6]);
    m.insert_attribute(Mesh::ATTRIBUTE_UV_0, uv);
    m.insert_attribute(Mesh::ATTRIBUTE_COLOR, col);
    m.insert_indices(Indices::U32(vec![0, 4, 1, 0, 5, 4, 1, 4, 2, 2, 4, 3]));
    m.compute_smooth_normals();
    m
}

/// Doppia ala arrotondata di farfalla (anteriore + posteriore) con bordatura scura sui margini.
fn butterfly_wing_mesh() -> Mesh {
    let pos = vec![
        [0.0, 0.0, 0.04],
        [0.55, 0.02, 0.54],
        [0.98, 0.01, 0.36],
        [0.86, 0.0, 0.04],
        [0.42, 0.0, -0.02],
        [0.74, 0.01, -0.24],
        [0.52, 0.0, -0.52],
        [0.0, 0.0, -0.26],
    ];
    let col = vec![
        [0.65, 0.62, 0.58, 1.0],
        [0.82, 0.78, 0.75, 1.0],
        [0.35, 0.32, 0.30, 1.0],
        [0.42, 0.38, 0.36, 1.0],
        [1.0, 1.0, 1.0, 1.0],
        [0.45, 0.42, 0.40, 1.0],
        [0.38, 0.34, 0.32, 1.0],
        [0.75, 0.72, 0.68, 1.0],
    ];
    let mut m = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    );
    let n = pos.len();
    m.insert_attribute(Mesh::ATTRIBUTE_POSITION, pos);
    m.insert_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 1.0, 0.0]; n]);
    m.insert_attribute(Mesh::ATTRIBUTE_UV_0, vec![[0.5, 0.5]; n]);
    m.insert_attribute(Mesh::ATTRIBUTE_COLOR, col);
    m.insert_indices(Indices::U32(vec![
        0, 4, 1, 1, 4, 3, 1, 3, 2, 0, 7, 4, 4, 7, 6, 4, 6, 5,
    ]));
    m
}

/// Corpo affusolato ad anelli per uccelli (gabbiani e passeri): becco/capo, petto, dorso e coda a ventaglio.
fn bird_body_mesh() -> Mesh {
    let rings: [(f32, f32, f32, f32, f32); 7] = [
        // (z, y_center, rx, ry, shade)
        (1.05, 0.14, 0.08, 0.08, 0.75),
        (0.76, 0.24, 0.36, 0.34, 1.00),
        (0.42, 0.12, 0.56, 0.52, 1.02),
        (0.00, 0.00, 0.68, 0.62, 1.00),
        (-0.48, 0.02, 0.44, 0.38, 0.94),
        (-0.82, 0.10, 0.26, 0.16, 0.88),
        (-1.12, 0.16, 0.44, 0.06, 0.82),
    ];
    lofted_body_mesh(&rings, 10)
}

/// Corpo anatomico della gallina ad anelli continui: coda alta arcuata, groppa tonda, petto pieno,
/// collo eretto e capo (una sola mesh morbida invece di sfere staccate).
fn hen_body_mesh() -> Mesh {
    let rings: [(f32, f32, f32, f32, f32); 9] = [
        (0.205, 0.395, 0.042, 0.044, 0.98),
        (0.160, 0.415, 0.064, 0.066, 1.02),
        (0.125, 0.345, 0.074, 0.078, 1.00),
        (0.065, 0.260, 0.118, 0.122, 1.00),
        (-0.015, 0.245, 0.132, 0.134, 0.98),
        (-0.105, 0.265, 0.106, 0.118, 0.94),
        (-0.165, 0.315, 0.068, 0.095, 0.90),
        (-0.215, 0.375, 0.044, 0.088, 0.85),
        (-0.255, 0.425, 0.022, 0.055, 0.80),
    ];
    lofted_body_mesh(&rings, 12)
}

fn lofted_body_mesh(rings: &[(f32, f32, f32, f32, f32)], segs: usize) -> Mesh {
    let mut pos = Vec::new();
    let mut col = Vec::new();
    let mut uv = Vec::new();
    let mut idx = Vec::new();
    for (ri, &(z, yc, rx, ry, shade)) in rings.iter().enumerate() {
        for s in 0..=segs {
            let a = s as f32 / segs as f32 * TAU;
            let cy = a.sin();
            let belly = 0.86 + 0.16 * (cy * 0.5 + 0.5);
            let k = shade * belly;
            pos.push([a.cos() * rx, yc + cy * ry, z]);
            col.push([k, k, k * 0.98, 1.0]);
            uv.push([s as f32 / segs as f32, ri as f32 / (rings.len() - 1) as f32]);
        }
    }
    let stride = (segs + 1) as u32;
    for r in 0..(rings.len() - 1) as u32 {
        for s in 0..segs as u32 {
            let i = r * stride + s;
            let next = i + stride;
            idx.extend([i, i + 1, next, i + 1, next + 1, next]);
        }
    }
    // Tappi anteriore e posteriore.
    let front_c = pos.len() as u32;
    let &(zf, yf, _, _, sf) = rings.first().unwrap();
    pos.push([0.0, yf, zf + 0.012]);
    col.push([sf, sf, sf, 1.0]);
    uv.push([0.5, 0.0]);
    for s in 0..segs as u32 {
        idx.extend([front_c, s + 1, s]);
    }
    let back_c = pos.len() as u32;
    let &(zb, yb, _, _, sb) = rings.last().unwrap();
    pos.push([0.0, yb, zb - 0.012]);
    col.push([sb, sb, sb, 1.0]);
    uv.push([0.5, 1.0]);
    let last_ring = (rings.len() as u32 - 1) * stride;
    for s in 0..segs as u32 {
        idx.extend([back_c, last_ring + s, last_ring + s + 1]);
    }
    let n = pos.len();
    let mut m = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    );
    m.insert_attribute(Mesh::ATTRIBUTE_POSITION, pos);
    m.insert_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 1.0, 0.0]; n]);
    m.insert_attribute(Mesh::ATTRIBUTE_UV_0, uv);
    m.insert_attribute(Mesh::ATTRIBUTE_COLOR, col);
    m.insert_indices(Indices::U32(idx));
    m.compute_smooth_normals();
    m
}

/// Cresta dentellata a tre punte e bargigli sotto il becco (una sola mesh).
fn hen_comb_wattle_mesh() -> Mesh {
    let (mut pos, mut nor, mut idx) = (Vec::new(), Vec::new(), Vec::new());
    let mut add_part = |part: Mesh, tf: Transform| {
        use one_engine::mesh::VertexAttributeValues;
        let (Some(VertexAttributeValues::Float32x3(p)), Some(VertexAttributeValues::Float32x3(n))) = (
            part.attribute(Mesh::ATTRIBUTE_POSITION),
            part.attribute(Mesh::ATTRIBUTE_NORMAL),
        ) else {
            return;
        };
        let base = pos.len() as u32;
        for i in 0..p.len() {
            pos.push(tf.transform_point(Vec3::from_array(p[i])).to_array());
            nor.push(
                (tf.rotation * Vec3::from_array(n[i]))
                    .normalize_or(Vec3::Y)
                    .to_array(),
            );
        }
        match part.indices() {
            Some(Indices::U32(ix)) => idx.extend(ix.iter().map(|i| base + *i)),
            Some(Indices::U16(ix)) => idx.extend(ix.iter().map(|i| base + u32::from(*i))),
            None => idx.extend(base..base + p.len() as u32),
        }
    };
    for (z, h, tilt) in [
        (0.135f32, 0.042f32, -0.2f32),
        (0.162, 0.052, 0.0),
        (0.186, 0.040, 0.25),
    ] {
        add_part(
            Cone::new(0.014, h).into(),
            Transform::from_xyz(0.0, 0.476, z)
                .with_rotation(Quat::from_rotation_x(tilt))
                .with_scale(Vec3::new(0.65, 1.0, 1.15)),
        );
    }
    // Bargiglio morbido sotto la gola.
    add_part(
        Sphere::new(0.017).mesh().ico(1).expect("ico"),
        Transform::from_xyz(0.0, 0.365, 0.195).with_scale(Vec3::new(0.7, 1.25, 0.9)),
    );
    let mut m = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    );
    m.insert_attribute(Mesh::ATTRIBUTE_POSITION, pos);
    m.insert_attribute(Mesh::ATTRIBUTE_NORMAL, nor);
    m.insert_indices(Indices::U32(idx));
    m
}

/// Becco conico appuntito e due zampe sottili con tre dita aperte a terra (una sola mesh).
fn hen_beak_legs_mesh() -> Mesh {
    let (mut pos, mut nor, mut idx) = (Vec::new(), Vec::new(), Vec::new());
    let mut add_part = |part: Mesh, tf: Transform| {
        use one_engine::mesh::VertexAttributeValues;
        let (Some(VertexAttributeValues::Float32x3(p)), Some(VertexAttributeValues::Float32x3(n))) = (
            part.attribute(Mesh::ATTRIBUTE_POSITION),
            part.attribute(Mesh::ATTRIBUTE_NORMAL),
        ) else {
            return;
        };
        let base = pos.len() as u32;
        for i in 0..p.len() {
            pos.push(tf.transform_point(Vec3::from_array(p[i])).to_array());
            nor.push(
                (tf.rotation * Vec3::from_array(n[i]))
                    .normalize_or(Vec3::Y)
                    .to_array(),
            );
        }
        match part.indices() {
            Some(Indices::U32(ix)) => idx.extend(ix.iter().map(|i| base + *i)),
            Some(Indices::U16(ix)) => idx.extend(ix.iter().map(|i| base + u32::from(*i))),
            None => idx.extend(base..base + p.len() as u32),
        }
    };
    add_part(
        Cone::new(0.017, 0.056).into(),
        Transform::from_xyz(0.0, 0.402, 0.232)
            .with_rotation(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2 + 0.14)),
    );
    for sx in [-0.048f32, 0.048] {
        add_part(
            Cylinder::new(0.0085, 0.145).into(),
            Transform::from_xyz(sx, 0.072, -0.005),
        );
        for yaw in [-0.42f32, 0.0, 0.42] {
            add_part(
                Cylinder::new(0.0045, 0.044).into(),
                Transform::from_xyz(sx + yaw.sin() * 0.018, 0.006, 0.016).with_rotation(
                    Quat::from_rotation_y(yaw) * Quat::from_rotation_x(std::f32::consts::FRAC_PI_2),
                ),
            );
        }
    }
    let mut m = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    );
    m.insert_attribute(Mesh::ATTRIBUTE_POSITION, pos);
    m.insert_attribute(Mesh::ATTRIBUTE_NORMAL, nor);
    m.insert_indices(Indices::U32(idx));
    m
}

fn setup(
    mut commands: Commands,
    server: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    mut graphs: ResMut<Assets<AnimationGraph>>,
) {
    let coats = [
        crate::pbr::coat_detail_maps(&mut images, false),
        crate::pbr::coat_detail_maps(&mut images, true),
    ];
    let mut models = Vec::new();
    let mut scenes = Vec::new();
    for (file, ..) in GRAZERS {
        let path = format!("models/animals/{file}.glb");
        let clips: Vec<Handle<AnimationClip>> = (0..CLIPS.len())
            .map(|i| server.load(GltfAssetLabel::Animation(i).from_asset(path.clone())))
            .collect();
        let (graph, nodes) = AnimationGraph::from_clips(clips);
        models.push((graphs.add(graph), nodes));
        scenes.push(server.load(GltfAssetLabel::Scene(0).from_asset(path)));
    }
    let matte = |materials: &mut Assets<StandardMaterial>, r, g, b| {
        materials.add(StandardMaterial {
            base_color: Color::srgb(r, g, b),
            perceptual_roughness: 0.85,
            double_sided: true,
            cull_mode: None,
            ..default()
        })
    };
    // Parte, colore (0 = piume, 1 = cresta e bargigli, 2 = becco e zampe), posizione (3 mesh unite invece di 7 cubi/sfere).
    let hen_parts = vec![
        (meshes.add(hen_body_mesh()), 0, Transform::IDENTITY),
        (meshes.add(hen_comb_wattle_mesh()), 1, Transform::IDENTITY),
        (meshes.add(hen_beak_legs_mesh()), 2, Transform::IDENTITY),
    ];
    let bird_body = meshes.add(bird_body_mesh());
    let wing = meshes.add(wing_mesh());
    let butterfly_wing = meshes.add(butterfly_wing_mesh());
    let kit = AnimalKit {
        graphs: models,
        scenes,
        coats,
        hen_parts,
        hen_colors: vec![
            matte(&mut materials, 0.88, 0.84, 0.76),
            matte(&mut materials, 0.54, 0.31, 0.16),
            matte(&mut materials, 0.18, 0.16, 0.15),
        ],
        hen_fixed: vec![
            matte(&mut materials, 0.78, 0.14, 0.11),
            matte(&mut materials, 0.84, 0.60, 0.17),
        ],
        body: bird_body,
        wing,
        butterfly_wing,
        gull: [
            matte(&mut materials, 0.92, 0.92, 0.9),
            matte(&mut materials, 0.55, 0.57, 0.6),
        ],
        songbird: [
            matte(&mut materials, 0.38, 0.27, 0.18),
            matte(&mut materials, 0.25, 0.3, 0.42),
            matte(&mut materials, 0.62, 0.42, 0.2),
        ],
        butterfly: [
            matte(&mut materials, 0.95, 0.6, 0.15),
            matte(&mut materials, 0.95, 0.92, 0.75),
            matte(&mut materials, 0.35, 0.5, 0.95),
            matte(&mut materials, 0.9, 0.35, 0.55),
        ],
    };
    commands.insert_resource(kit);
}

/// Morbidezza anatomica sui modelli `.glb` sfaccettati: salda le normali dei vertici coincidenti
/// entro 75° di piega e genera UV corporee + tangenti per la micro-mappa di lana o pelo.
fn smooth_grazer_mesh(mesh: &mut Mesh, assign_body_uv: bool) {
    use one_engine::mesh::VertexAttributeValues;
    let (Some(pos), Some(old_nor)) = (
        mesh.attribute(Mesh::ATTRIBUTE_POSITION).and_then(|a| {
            if let VertexAttributeValues::Float32x3(v) = a {
                Some(v.clone())
            } else {
                None
            }
        }),
        mesh.attribute(Mesh::ATTRIBUTE_NORMAL).and_then(|a| {
            if let VertexAttributeValues::Float32x3(v) = a {
                Some(v.clone())
            } else {
                None
            }
        }),
    ) else {
        return;
    };
    let n = pos.len();
    if n == 0 || old_nor.len() != n {
        return;
    }
    let mut buckets: std::collections::HashMap<(i32, i32, i32), Vec<usize>> =
        std::collections::HashMap::with_capacity(n);
    for (i, p) in pos.iter().enumerate() {
        let key = (
            (p[0] * 2000.0).round() as i32,
            (p[1] * 2000.0).round() as i32,
            (p[2] * 2000.0).round() as i32,
        );
        buckets.entry(key).or_default().push(i);
    }
    let mut new_nor = old_nor.clone();
    for group in buckets.values() {
        if group.len() < 2 {
            continue;
        }
        for &i in group {
            let ni = Vec3::from_array(old_nor[i]);
            let mut sum = Vec3::ZERO;
            for &j in group {
                let nj = Vec3::from_array(old_nor[j]);
                if ni.dot(nj) > 0.25 {
                    sum += nj;
                }
            }
            if let Some(avg) = sum.try_normalize() {
                new_nor[i] = avg.to_array();
            }
        }
    }
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, new_nor);
    if assign_body_uv {
        let uv: Vec<[f32; 2]> = pos
            .iter()
            .map(|p| [(p[0] + p[1] * 0.7) * 0.55, (p[2] + p[1] * 0.5) * 0.55])
            .collect();
        mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uv);
        let _ = mesh.generate_tangents();
    }
}

/// Modello pronto: collega il riproduttore, ammorbidisce le facce poligonali e applica il vello PBR.
#[allow(clippy::too_many_arguments)]
fn on_grazer_ready(
    ready: On<WorldInstanceReady>,
    mut commands: Commands,
    kit: Res<AnimalKit>,
    children: Query<&Children>,
    parents: Query<&ChildOf>,
    mut grazers: Query<&mut Grazer>,
    mut players: Query<(Entity, &mut AnimationPlayer)>,
    mesh_handles: Query<(&Mesh3d, Option<&MeshMaterial3d<StandardMaterial>>)>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut smoothed_meshes: Local<std::collections::HashSet<AssetId<Mesh>>>,
    mut coated_mats: Local<std::collections::HashSet<AssetId<StandardMaterial>>>,
) {
    let root = ready.entity;
    let Some(body) = parents.get(root).ok().map(|p| p.parent()) else {
        return;
    };
    let Ok(mut grazer) = grazers.get_mut(body) else {
        return;
    };
    let kind = grazer.kind.min(1);
    let (coat_nor, coat_arm) = kit.coats[kind].clone();
    let (graph, nodes) = &kit.graphs[grazer.kind];
    for e in children.iter_descendants(root) {
        if let Ok((m3d, mat3d)) = mesh_handles.get(e) {
            let untextured = mat3d
                .and_then(|mh| materials.get(&mh.0))
                .is_some_and(|m| m.base_color_texture.is_none());
            if smoothed_meshes.insert(m3d.0.id())
                && let Some(mut mesh) = meshes.get_mut(&m3d.0)
            {
                smooth_grazer_mesh(&mut mesh, untextured);
            }
            if untextured
                && let Some(mh) = mat3d
                && coated_mats.insert(mh.0.id())
                && let Some(mut mat) = materials.get_mut(&mh.0)
            {
                mat.normal_map_texture = Some(coat_nor.clone());
                mat.metallic_roughness_texture = Some(coat_arm.clone());
                mat.occlusion_texture = Some(coat_arm.clone());
                mat.perceptual_roughness = 1.0;
                // Lana naturale leggermente calda invece di bianco gesso piatto.
                if kind == 1 {
                    let lin = mat.base_color.to_linear();
                    if lin.red > 0.65 && lin.green > 0.65 && lin.blue > 0.65 {
                        mat.base_color = Color::srgb(0.94, 0.92, 0.87);
                    }
                }
            }
        }
        if let Ok((entity, mut player)) = players.get_mut(e) {
            let mut transitions = AnimationTransitions::new();
            transitions
                .play(&mut player, nodes[IDLE], Duration::ZERO)
                .repeat()
                .seek_to(uniform(&mut grazer.rng));
            commands
                .entity(entity)
                .insert((AnimationGraphHandle(graph.clone()), transitions));
            grazer.player = Some(entity);
            grazer.clip = IDLE;
        }
    }
}

fn spawn_flyer(
    commands: &mut Commands,
    kit: &AnimalKit,
    root: impl Bundle,
    material: Handle<StandardMaterial>,
    body: Vec3,
    span: f32,
    is_butterfly: bool,
) {
    let wing_h = if is_butterfly {
        kit.butterfly_wing.clone()
    } else {
        kit.wing.clone()
    };
    let wing_z = if is_butterfly {
        span * 0.85
    } else {
        span * 0.55
    };
    commands
        .spawn((SceneNode, Animal, Visibility::Hidden, NotShadowCaster, root))
        .with_children(|p| {
            p.spawn((
                Mesh3d(kit.body.clone()),
                MeshMaterial3d(material.clone()),
                Transform::from_scale(body),
                NotShadowCaster,
            ));
            for side in [-1.0, 1.0] {
                p.spawn((
                    Wing { side },
                    Mesh3d(wing_h.clone()),
                    MeshMaterial3d(material.clone()),
                    Transform::from_scale(Vec3::new(side * span, 1.0, wing_z)),
                    NotShadowCaster,
                ));
            }
        });
}

/// Crea tutti gli animali dai dati dell'isola.
fn populate(
    commands: &mut Commands,
    kit: &AnimalKit,
    spec: &IslandSpec,
    field: &TerrainField,
    blocked: &Blocked,
) {
    let mut seed = 0x51ED_270B_u32;
    for herd in &spec.herds {
        let (file, scale, ..) = GRAZERS[herd.kind];
        for _ in 0..herd.count {
            let pos = pick_spot(&mut seed, herd.center, herd.radius, |p| {
                walkable(field, blocked, p)
            });
            let Some(pos) = pos else {
                warn!(
                    "[ANIMALI] nessun posto per un animale «{file}» attorno a {}",
                    herd.center
                );
                continue;
            };
            let yaw = uniform(&mut seed) * TAU;
            commands
                .spawn((
                    SceneNode,
                    Animal,
                    Grazer {
                        kind: herd.kind,
                        home: herd.center,
                        radius: herd.radius,
                        pos,
                        yaw,
                        target: None,
                        wait: uniform(&mut seed) * 8.0,
                        clip: IDLE,
                        player: None,
                        rng: seed.wrapping_add(1) | 1,
                        tame: false,
                        stuck: 0.0,
                    },
                    Transform::from_xyz(pos.x, field.height_at(pos.x, pos.y), pos.y),
                    Visibility::default(),
                    RigidBody::Kinematic,
                ))
                .with_children(|p| {
                    let (w, l) = if herd.kind == 0 {
                        (0.9, 1.9)
                    } else {
                        (0.75, 1.3)
                    };
                    p.spawn((
                        Collider::cuboid(w, 1.1, l),
                        Transform::from_xyz(0.0, 0.6, 0.0),
                    ));
                    p.spawn((
                        WorldAssetRoot(kit.scenes[herd.kind].clone()),
                        Transform::from_scale(Vec3::splat(scale)),
                    ))
                    .observe(on_grazer_ready);
                });
        }
    }
    for coop in &spec.coops {
        for i in 0..coop.count {
            let pos = coop.center + Vec2::from_angle(i as f32 * 2.4) * coop.radius * 0.5;
            let feathers = kit.hen_colors[i % kit.hen_colors.len()].clone();
            commands
                .spawn((
                    SceneNode,
                    Animal,
                    Hen {
                        home: coop.center,
                        radius: coop.radius,
                        pos,
                        yaw: i as f32,
                        target: None,
                        wait: uniform(&mut seed) * 4.0,
                        rng: seed.wrapping_add(i as u32 * 2 + 1) | 1,
                    },
                    Transform::from_xyz(pos.x, field.height_at(pos.x, pos.y), pos.y),
                    Visibility::Hidden,
                    RigidBody::Kinematic,
                ))
                .with_children(|p| {
                    p.spawn((
                        Collider::cuboid(0.3, 0.5, 0.45),
                        Transform::from_xyz(0.0, 0.28, 0.0),
                    ));
                    for (mesh, color, at) in &kit.hen_parts {
                        let material = match color {
                            0 => feathers.clone(),
                            c => kit.hen_fixed[c - 1].clone(),
                        };
                        p.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(material), *at));
                    }
                });
        }
    }
    if let Some((center, count)) = spec.gulls {
        for i in 0..count {
            let k = i as f32;
            spawn_flyer(
                commands,
                kit,
                (
                    Gull {
                        center: center + Vec2::from_angle(k * 2.1) * (2.0 + k),
                        radius: 11.0 + k * 3.0,
                        height: 7.0 + (k * 1.7) % 7.0,
                        speed: 5.5 + (k * 0.7) % 2.0,
                        phase: k * 1.9,
                        lift: 0.0,
                    },
                    Flap {
                        amp: 0.35,
                        rate: 4.5,
                        rest: 0.15,
                    },
                    Transform::from_xyz(center.x, 10.0, center.y),
                ),
                kit.gull[i % 2].clone(),
                Vec3::new(0.11, 0.10, 0.25),
                0.56,
                false,
            );
        }
    }
    // Un piccolo stormo al margine di ogni bosco.
    for (f, forest) in spec.forests.iter().enumerate() {
        let edge = forest.center + Vec2::from_angle(f as f32 * 1.7) * forest.radius * 0.8;
        for i in 0..4 {
            let at = edge
                + Vec2::new(
                    hash01(edge, i as f32) * 5.0 - 2.5,
                    hash01(edge, i as f32 + 9.0) * 5.0 - 2.5,
                );
            if !walkable(field, blocked, at) {
                continue;
            }
            let home = at.extend(field.height_at(at.x, at.y) + 0.06).xzy();
            spawn_flyer(
                commands,
                kit,
                (
                    Songbird {
                        home,
                        flight: None,
                        away: 0.0,
                        rng: seed.wrapping_add(f as u32 * 17 + i) | 1,
                    },
                    Flap {
                        amp: 0.0,
                        rate: 42.0,
                        rest: 1.2,
                    },
                    Transform::from_translation(home),
                ),
                kit.songbird[(f + i as usize) % 3].clone(),
                Vec3::new(0.042, 0.042, 0.075),
                0.095,
                false,
            );
        }
    }
    // I pesci del laghetto sono in `fish.rs`.
    for i in 0..BUTTERFLIES {
        spawn_flyer(
            commands,
            kit,
            (
                Butterfly {
                    home: None,
                    seed: i as f32 * 3.7,
                },
                Flap {
                    amp: 1.0,
                    rate: 22.0,
                    rest: 0.3,
                },
                Transform::default(),
            ),
            kit.butterfly[i % 4].clone(),
            Vec3::new(0.008, 0.008, 0.032),
            0.078,
            true,
        );
    }
}

/// Sistema: (ri)crea gli animali quando il mondo è pronto.
#[allow(clippy::too_many_arguments)]
fn sync_animals(
    mut commands: Commands,
    field: Option<Res<TerrainField>>,
    dbg: Res<DebugPlace>,
    village: Res<VillageInfo>,
    kit: Option<Res<AnimalKit>>,
    existing: Query<Entity, With<Animal>>,
    mut built: Local<Option<u32>>,
) {
    let (Some(field), Some(kit)) = (field, kit) else {
        return;
    };
    if village.poly.len() < 3 {
        return;
    }
    let want = dbg.revision();
    if *built == Some(want) && !existing.is_empty() {
        return;
    }
    *built = Some(want);
    for e in &existing {
        commands.entity(e).despawn();
    }
    let spec = crate::water::load_spec();
    // Dove nascono: lontano da tutto (la mappa della vegetazione); dove camminano: quasi ovunque.
    let blocked = blocked_map(&dbg, &village, &spec);
    populate(&mut commands, &kit, &spec, &field, &blocked);
    let roam = crate::nature::animal_map(&dbg, &village);
    info!(
        "[ANIMALI] {} mandrie, {} pollai, stormi in {} boschi",
        spec.herds.len(),
        spec.coops.len(),
        spec.forests.len()
    );
    commands.insert_resource(Pasture(roam));
}

/// Sistema: mucche e pecore pascolano, di notte stanno ferme, si scostano se ci si avvicina.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn move_grazers(
    time: Res<Time>,
    clock: Res<GameClock>,
    field: Option<Res<TerrainField>>,
    pasture: Option<Res<Pasture>>,
    kit: Option<Res<AnimalKit>>,
    player: Query<&Transform, (With<Player>, Without<Grazer>)>,
    spatial: SpatialQuery,
    grounds: Query<(), With<crate::scene::Ground>>,
    parents: Query<&ChildOf>,
    mut grazers: Query<(Entity, &mut Grazer, &mut Transform)>,
    mut anim: Query<(&mut AnimationPlayer, &mut AnimationTransitions)>,
    mut summary: ResMut<GrazerSummary>,
) {
    let (Some(field), Some(pasture), Some(kit), Ok(me)) = (field, pasture, kit, player.single())
    else {
        return;
    };
    let dt = time.delta_secs();
    let me = me.translation.xz();
    let awake = daylight(clock.hour, clock.sunrise, clock.sunset) > 0.3;
    // Dove stanno tutti, per scostarsi l'uno dall'altro: corpi cinematici, la fisica non li separa
    // e le mucche restavano compenetrate e incastrate (segnalazione 2026-11-28_20-18-39).
    let others: Vec<(Entity, Vec2, usize)> =
        grazers.iter().map(|(e, g, _)| (e, g.pos, g.kind)).collect();
    *summary = GrazerSummary {
        outside: grazers
            .iter()
            .filter(|(_, g, _)| !g.tame)
            .map(|(_, g, _)| (g.pos.distance(g.home) - g.radius).max(0.0))
            .fold(0.0, f32::max),
        fleeing: grazers.iter().filter(|(_, g, _)| g.clip == RUN).count(),
        cows: grazers
            .iter()
            .filter(|(_, g, _)| g.kind == 0)
            .map(|(_, g, _)| g.pos)
            .collect(),
    };
    for (entity, mut g, mut t) in &mut grazers {
        let (_, _, walk, run) = GRAZERS[g.kind];
        let ok = |p: Vec2| walkable(&field, &pasture.0, p);
        let push = separation(entity, g.pos, g.kind, &others);
        if push != Vec2::ZERO {
            let next = g.pos + push * dt * 2.5;
            if ok(next) {
                g.pos = next;
            }
        }
        let scared = !g.tame && g.pos.distance(me) < SHY;
        if scared && g.clip != RUN {
            let from = g.pos;
            g.target = flee_spot(from, me, ok);
        }
        let mut clip = IDLE;
        if let Some(target) = g.target {
            let to = target - g.pos;
            // La pecora che ti segue corre per non restare indietro.
            let running = (g.pos.distance(me) < SHY * 2.0 && (scared || g.clip == RUN))
                || (g.tame && g.pos.distance(me) > 5.0);
            let speed = if running { run } else { walk };
            clip = if running { RUN } else { WALK };
            if to.length() < 0.3 {
                g.target = None;
                g.wait = 4.0 + uniform(&mut g.rng) * 11.0;
                clip = IDLE;
            } else {
                let step = to.normalize() * speed * dt;
                let next = g.pos + step;
                let from = Vec3::new(g.pos.x, t.translation.y + 0.7, g.pos.y);
                // Si guarda avanti oltre il muso (mezzo corpo più quasi un metro), con una sfera
                // larga: prima si guardava 35 cm oltre il naso con una sfera di 12 cm.
                let reach = GRAZER_HALF_LENGTH[g.kind.min(1)] + 0.9;
                let stuck =
                    blocked_ahead(&spatial, &grounds, &parents, entity, from, step, reach, 0.3);
                if ok(next) && !stuck {
                    g.pos = next;
                    let yaw = g.yaw;
                    g.yaw = turn_to(yaw, to.x.atan2(to.y), dt * 2.2);
                    g.stuck = 0.0;
                } else {
                    g.target = None;
                    g.wait = 2.0;
                    g.stuck += 2.0;
                    clip = IDLE;
                }
            }
        } else {
            g.wait -= dt;
            // Fuori dal pascolo (dopo una fuga) si conta il tempo per tornare.
            if g.pos.distance(g.home) > g.radius + 2.0 {
                g.stuck += dt;
            }
            if g.wait <= 0.0 && awake {
                let (home, radius) = (g.home, g.radius);
                g.target = pick_spot(&mut g.rng, home, radius, ok);
                g.wait = 3.0;
            }
        }
        // Incastrato da tempo e il giocatore lontano: torna al suo posto, senza che nessuno lo veda.
        if g.stuck > STUCK_SECS && g.pos.distance(me) > 40.0 {
            let (home, radius) = (g.home, g.radius);
            if let Some(spot) = pick_spot(&mut g.rng, home, radius, ok) {
                info!("[ANIMALI] tornato al pascolo dopo essere rimasto incastrato");
                g.pos = spot;
                g.target = None;
            }
            g.stuck = 0.0;
        }
        t.translation = Vec3::new(g.pos.x, field.height_at(g.pos.x, g.pos.y), g.pos.y);
        t.rotation = Quat::from_rotation_y(g.yaw);
        if clip != g.clip
            && let Some(entity) = g.player
            && let Ok((mut p, mut tr)) = anim.get_mut(entity)
        {
            tr.play(
                &mut p,
                kit.graphs[g.kind].1[clip],
                Duration::from_millis(250),
            )
            .repeat();
            g.clip = clip;
        }
    }
}

/// Sistema: galline in giro di giorno, al chiuso di notte.
#[allow(clippy::type_complexity)]
#[allow(clippy::too_many_arguments)]
fn move_hens(
    time: Res<Time>,
    clock: Res<GameClock>,
    field: Option<Res<TerrainField>>,
    player: Query<&Transform, (With<Player>, Without<Hen>)>,
    spatial: SpatialQuery,
    grounds: Query<(), With<crate::scene::Ground>>,
    parents: Query<&ChildOf>,
    mut hens: Query<(Entity, &mut Hen, &mut Transform, &mut Visibility)>,
    buildings: Query<(&GlobalTransform, &crate::world_props::BuildingFootprint), Without<Hen>>,
) {
    let (Some(field), Ok(me)) = (field, player.single()) else {
        return;
    };
    // Le galline non vanno dentro le case: nessuna meta nell'impronta di un edificio
    // (segnalazione 2026-11-19_21-59-45).
    let outdoors = |p: Vec2| {
        !buildings.iter().any(|(g, fp)| {
            let local =
                g.affine()
                    .inverse()
                    .transform_point3(Vec3::new(p.x, g.translation().y, p.y));
            local.x.abs() < fp.half.x + 0.3 && local.z.abs() < fp.half.y + 0.3
        })
    };
    let dt = time.delta_secs();
    let now = time.elapsed_secs();
    let me = me.translation.xz();
    let out = daylight(clock.hour, clock.sunrise, clock.sunset) > 0.25;
    for (entity, mut h, mut t, mut vis) in &mut hens {
        vis.set_if_neq(if out {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
        if !out {
            continue;
        }
        let mut peck = 0.0;
        if h.pos.distance(me) < 1.4 {
            let (home, radius, pos) = (h.home, h.radius, h.pos);
            h.target = flee_spot(pos, me, |p| p.distance(home) <= radius && outdoors(p));
        }
        if let Some(target) = h.target {
            let to = target - h.pos;
            if to.length() < 0.1 {
                h.target = None;
                h.wait = 1.0 + uniform(&mut h.rng) * 5.0;
            } else {
                let step = to.normalize() * 0.55 * dt;
                let from = Vec3::new(h.pos.x, t.translation.y + 0.3, h.pos.y);
                if blocked_ahead(&spatial, &grounds, &parents, entity, from, step, 0.55, 0.12) {
                    h.target = None;
                    h.wait = 0.5;
                } else {
                    h.pos += step;
                    h.yaw = turn_to(h.yaw, to.x.atan2(to.y), dt * 6.0);
                }
            }
        } else {
            let far = h.pos.distance_squared(me) > 55.0 * 55.0;
            if !far {
                peck = ((now * 7.0 + h.home.x).sin().max(0.0)) * 0.55;
            }
            h.wait -= dt;
            if h.wait <= 0.0 {
                let (home, radius) = (h.home, h.radius);
                h.target = pick_spot(&mut h.rng, home, radius, outdoors);
                h.wait = 2.0;
            }
            if far {
                continue;
            }
        }
        t.translation = Vec3::new(h.pos.x, field.height_at(h.pos.x, h.pos.y), h.pos.y);
        t.rotation = Quat::from_rotation_y(h.yaw) * Quat::from_rotation_x(peck);
    }
}

/// Sistema: gabbiani che girano sul porto, di giorno e senza tempesta.
fn move_gulls(
    time: Res<Time>,
    clock: Res<GameClock>,
    weather: Res<WeatherState>,
    spatial: SpatialQuery,
    grounds: Query<(), With<crate::scene::Ground>>,
    mut gulls: Query<(&mut Gull, &mut Transform, &mut Visibility)>,
) {
    let now = time.elapsed_secs();
    let out = daylight(clock.hour, clock.sunrise, clock.sunset) > 0.2 && weather.rain < 0.6;
    for (mut g, mut t, mut vis) in &mut gulls {
        vis.set_if_neq(if out {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
        if !out {
            continue;
        }
        let a = now * g.speed / g.radius + g.phase;
        let r = g.radius * (1.0 + 0.25 * (a * 0.37).sin());
        let (x, z) = (g.center.x + r * a.cos(), g.center.y + r * a.sin());
        // Ciò che sta sotto (faro, tetti, torri): il gabbiano sale per passarci sopra.
        let ceiling = spatial
            .cast_ray_predicate(
                Vec3::new(x, 60.0, z),
                Dir3::NEG_Y,
                70.0,
                true,
                &SpatialQueryFilter::default(),
                &|e| !grounds.contains(e),
            )
            .map_or(f32::MIN, |h| 60.0 - h.distance);
        let want = (ceiling + 3.0 - g.height).max(0.0);
        let k = 1.0 - (-time.delta_secs() * 1.2).exp();
        g.lift += (want - g.lift) * k;
        t.translation = Vec3::new(x, g.height + g.lift + (a * 0.8).sin() * 1.3, z);
        // Tangente all'orbita e ali inclinate nella virata.
        t.rotation = Quat::from_rotation_y(-a + PI) * Quat::from_rotation_z(0.28);
    }
}

/// Sistema: uccellini che zampettano e si alzano in volo se il giocatore si avvicina.
#[allow(clippy::type_complexity)]
fn move_songbirds(
    time: Res<Time>,
    clock: Res<GameClock>,
    player: Query<&Transform, (With<Player>, Without<Songbird>)>,
    mut birds: Query<(&mut Songbird, &mut Flap, &mut Transform, &mut Visibility)>,
) {
    let Ok(me) = player.single() else {
        return;
    };
    let dt = time.delta_secs();
    let day = daylight(clock.hour, clock.sunrise, clock.sunset) > 0.2;
    for (mut b, mut flap, mut t, mut vis) in &mut birds {
        if b.away > 0.0 {
            b.away -= dt;
            vis.set_if_neq(Visibility::Hidden);
            if b.away <= 0.0 {
                b.flight = None;
                t.translation = b.home;
            }
            continue;
        }
        vis.set_if_neq(if day {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
        if !day {
            continue;
        }
        match b.flight {
            Some(dir) => {
                t.translation += dir * dt;
                flap.amp = 0.9;
                if t.translation.y > b.home.y + 22.0 {
                    b.away = 25.0 + uniform(&mut b.rng) * 40.0;
                }
            }
            None if t.translation.distance(me.translation) < SCARE => {
                let away = (t.translation - me.translation).xz().normalize_or(Vec2::X);
                let turn = uniform(&mut b.rng) - 0.5;
                let side = Vec2::from_angle(turn).rotate(away) * 6.0;
                let dir = Vec3::new(side.x, 5.0 + uniform(&mut b.rng) * 2.0, side.y);
                b.flight = Some(dir);
                t.rotation = Quat::from_rotation_y(dir.x.atan2(dir.z));
            }
            None => {
                if flap.as_ref().amp != 0.0 {
                    flap.amp = 0.0;
                }
                // Ogni tanto un saltello sul posto; fermo non riscrive `Transform`.
                let hop = (time.elapsed_secs() * 1.3 + b.home.x * 3.0).sin();
                let want_y = b.home.y + (hop - 0.93).max(0.0) * 0.8;
                if (t.as_ref().translation.y - want_y).abs() > 1e-4 {
                    t.translation.y = want_y;
                }
            }
        }
    }
}

/// Sistema: pesci che girano nel laghetto muovendo la coda.
/// Sistema: farfalle attorno al giocatore quando ci sono i fiori, di giorno e col bello.
#[allow(clippy::type_complexity)]
fn move_butterflies(
    time: Res<Time>,
    clock: Res<GameClock>,
    weather: Res<WeatherState>,
    season: Res<SeasonLook>,
    field: Option<Res<TerrainField>>,
    player: Query<&Transform, (With<Player>, Without<Butterfly>)>,
    mut flies: Query<(&mut Butterfly, &mut Transform, &mut Visibility)>,
) {
    let (Some(field), Ok(me)) = (field, player.single()) else {
        return;
    };
    let now = time.elapsed_secs();
    let on = season.0.flowers > 0.3
        && daylight(clock.hour, clock.sunrise, clock.sunset) > 0.6
        && weather.rain < 0.05
        && weather.wind < 7.0
        && weather.sheltered < 0.5;
    let center = me.translation.xz();
    for (mut b, mut t, mut vis) in &mut flies {
        if !on {
            vis.set_if_neq(Visibility::Hidden);
            b.home = None;
            continue;
        }
        let far = b
            .home
            .is_none_or(|h| h.xz().distance(center) > BUTTERFLY_ROAM);
        if far {
            let k = now.floor() * 0.17 + b.seed;
            let p = center
                + Vec2::from_angle(k * 2.3)
                    * (BUTTERFLY_ROAM * 0.35 + (k * 7.1).sin().abs() * 12.0);
            if field.surface_at(p.x, p.y) != crate::terrain::Surface::Grass {
                vis.set_if_neq(Visibility::Hidden);
                b.home = None;
                continue;
            }
            b.home = Some(Vec3::new(p.x, field.height_at(p.x, p.y) + 0.7, p.y));
        }
        vis.set_if_neq(Visibility::Inherited);
        let Some(home) = b.home else {
            continue;
        };
        let s = b.seed;
        let offset = Vec3::new(
            (now * 0.7 + s).sin() + (now * 1.9 + s * 2.0).sin() * 0.35,
            (now * 2.3 + s).sin() * 0.3,
            (now * 0.9 + s * 3.0).cos() + (now * 1.5 + s).cos() * 0.35,
        ) * 1.3;
        t.translation = home + offset;
        t.rotation = Quat::from_rotation_y(now * 0.8 + s);
    }
}

/// Sistema: battito d'ali (salta volatili e farfalle nascosti o appollaiati fermi).
fn flap_wings(
    time: Res<Time>,
    flaps: Query<(&Flap, &Visibility)>,
    mut wings: Query<(&Wing, &ChildOf, &mut Transform)>,
) {
    let now = time.elapsed_secs();
    for (wing, parent, mut t) in &mut wings {
        let Ok((f, vis)) = flaps.get(parent.parent()) else {
            continue;
        };
        if *vis == Visibility::Hidden {
            continue;
        }
        let angle = if f.amp == 0.0 {
            f.rest
        } else {
            f.rest + f.amp * (now * f.rate + parent.parent().index_u32() as f32).sin()
        };
        let want = Quat::from_rotation_z(wing.side * angle);
        if t.as_ref().rotation != want {
            t.rotation = want;
        }
    }
}

pub fn plugin(app: &mut App) {
    app.init_resource::<GrazerSummary>();
    app.add_systems(Startup, setup).add_systems(
        Update,
        (
            sync_animals,
            move_grazers,
            move_hens,
            move_gulls,
            move_songbirds,
            move_butterflies,
            flap_wings,
            lost_sheep,
        ),
    );
}

/// Sistema: la pecora smarrita di EC-04. Compare fra i rovi di giorno finché l'evento è aperto;
/// toccandola si libera e ti segue; al pascolo torna nel gregge.
#[allow(clippy::too_many_arguments)]
fn lost_sheep(
    mut commands: Commands,
    clock: Res<GameClock>,
    kit: Option<Res<AnimalKit>>,
    field: Option<Res<TerrainField>>,
    pasture: Option<Res<Pasture>>,
    missions: Res<crate::quests::missions::Missions>,
    karma: Res<crate::karma::Karma>,
    mut session: ResMut<crate::save::Session>,
    player: Query<&Transform, (With<Player>, Without<Grazer>)>,
    mut sheep: Query<(Entity, &mut Grazer, &mut LostSheep)>,
) {
    let (Some(kit), Some(field), Some(pasture), Ok(me)) = (kit, field, pasture, player.single())
    else {
        return;
    };
    let me = me.translation.xz();
    let freed = karma.unlocks.contains("pecora-liberata");
    let open = missions.enabled
        && crate::region::current() == crate::region::Region::Isola
        && !missions.done("ec04")
        && !karma.unlocks.contains("pecora-al-gregge");
    if sheep.is_empty() {
        let daytime = (8.0..18.0).contains(&clock.hour);
        if open && (freed || daytime) && me.distance(BRAMBLES) < 40.0 {
            // Al margine dei rovi, dove si può camminare (fra gli alberi resterebbe bloccata).
            let mut rng = 0x5EE9_u32;
            let pos = pick_spot(&mut rng, BRAMBLES, 7.0, |p| walkable(&field, &pasture.0, p))
                .unwrap_or(BRAMBLES);
            commands
                .spawn((
                    SceneNode,
                    Animal,
                    LostSheep { freed },
                    Grazer {
                        kind: 1,
                        home: pos,
                        radius: 0.01,
                        pos,
                        yaw: 2.0,
                        target: None,
                        wait: 1.0,
                        clip: IDLE,
                        player: None,
                        rng: 0x5EE9 | 1,
                        tame: true,
                        stuck: 0.0,
                    },
                    Transform::from_xyz(pos.x, field.height_at(pos.x, pos.y), pos.y),
                    Visibility::default(),
                    RigidBody::Kinematic,
                ))
                .with_children(|p| {
                    p.spawn((
                        Collider::cuboid(0.75, 1.1, 1.3),
                        Transform::from_xyz(0.0, 0.6, 0.0),
                    ));
                    p.spawn((
                        WorldAssetRoot(kit.scenes[1].clone()),
                        Transform::from_scale(Vec3::splat(GRAZERS[1].1)),
                    ))
                    .observe(on_grazer_ready);
                });
            info!("[ANIMALI] una pecora smarrita fra i rovi a {pos}");
        }
        return;
    }
    for (entity, mut g, mut lost) in &mut sheep {
        if !lost.freed {
            if me.distance(g.pos) < 1.8 {
                lost.freed = true;
                crate::karma::flag("pecora-liberata");
                session.notify("Liberi la pecora dai rovi: ti segue");
                info!("[ANIMALI] pecora liberata");
            }
            continue;
        }
        if g.pos.distance(PASTURE) < 6.0 {
            // A casa: torna una pecora del gregge come le altre.
            g.home = PASTURE;
            g.radius = 9.0;
            g.tame = false;
            commands.entity(entity).remove::<LostSheep>();
            crate::karma::flag("pecora-al-gregge");
            info!("[ANIMALI] la pecora è tornata al gregge");
            continue;
        }
        // Ti segue a un paio di passi.
        let to = me - g.pos;
        if to.length() > 2.5 {
            g.home = me - to.normalize() * 1.5;
            g.radius = 0.5;
            if g.target.is_none_or(|t| t.distance(g.home) > 1.5) {
                g.target = Some(g.home);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clips_are_in_the_models_in_order() {
        for (file, ..) in GRAZERS {
            let path = format!(
                "{}/assets/models/animals/{file}.glb",
                env!("CARGO_MANIFEST_DIR")
            );
            let data = std::fs::read(path).unwrap();
            let len = u32::from_le_bytes(data[12..16].try_into().unwrap()) as usize;
            let json: serde_json::Value = serde_json::from_slice(&data[20..20 + len]).unwrap();
            let names: Vec<&str> = json["animations"]
                .as_array()
                .unwrap()
                .iter()
                .map(|a| a["name"].as_str().unwrap())
                .collect();
            assert_eq!(names, CLIPS, "{file}");
        }
    }

    /// Due mucche una dentro l'altra si allontanano; lontane non si spingono.
    #[test]
    fn grazers_push_each_other_apart() {
        let (a, b) = (Entity::from_bits(5), Entity::from_bits(9));
        let herd = [(a, Vec2::ZERO, 0), (b, Vec2::new(0.5, 0.0), 0)];
        let push = separation(a, Vec2::ZERO, 0, &herd);
        assert!(push.x < -1.0, "{push:?}");
        let far = [(a, Vec2::ZERO, 0), (b, Vec2::new(5.0, 0.0), 0)];
        assert_eq!(separation(a, Vec2::ZERO, 0, &far), Vec2::ZERO);
        // Nello stesso punto, in versi opposti.
        let same = [(a, Vec2::ZERO, 0), (b, Vec2::ZERO, 0)];
        let (pa, pb) = (
            separation(a, Vec2::ZERO, 0, &same),
            separation(b, Vec2::ZERO, 0, &same),
        );
        assert!(pa.dot(pb) < 0.0);
    }

    #[test]
    fn turning_takes_the_short_way() {
        assert!((turn_to(0.1, TAU - 0.1, 1.0) - (-0.1)).abs() < 1e-4);
        assert!((turn_to(0.0, 3.0, 0.5) - 0.5).abs() < 1e-4);
    }

    #[test]
    fn pick_spot_stays_home_and_gives_up_when_nothing_fits() {
        let mut rng = 7u32;
        let home = Vec2::new(3.0, -2.0);
        for _ in 0..50 {
            let p = pick_spot(&mut rng, home, 4.0, |_| true).unwrap();
            assert!(p.distance(home) <= 4.0 + 1e-3);
        }
        assert!(pick_spot(&mut rng, home, 4.0, |_| false).is_none());
    }

    #[test]
    fn fleeing_moves_away_from_the_player() {
        let spot = flee_spot(Vec2::ZERO, Vec2::new(0.0, 2.0), |_| true).unwrap();
        assert!(spot.y < -5.0);
        assert!(flee_spot(Vec2::ZERO, Vec2::new(0.0, 2.0), |_| false).is_none());
    }
}
