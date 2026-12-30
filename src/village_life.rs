//! Paese vissuto: fumo dai comignoli e torce sulle mura accese di notte.
//!
//! Carretti, botti, casse, panni e reti sono piazzamenti normali (`buildings::model`,
//! `scripts/gen_paese.py`): si spostano con F4 e i contenitori funzionano come gli altri.

use crate::ambience::daylight;
use crate::audio::AudioSettings;
use crate::daynight::GameClock;
use crate::hut::{SmokePalette, SmokePuff, SmokeTone};
use crate::player::Player;
use crate::scene::SceneNode;
use crate::village::VillageInfo;
use crate::weather::WeatherState;
use one_engine::asset::RenderAssetUsages;
use one_engine::light::NotShadowCaster;
use one_engine::mesh::{Indices, PrimitiveTopology};
use one_engine::prelude::*;

/// Fin dove (m) si vede il fumo dei camini.
const SMOKE_RANGE: f32 = 75.0;
const MAX_SMOKING: usize = 10;
const MAX_PUFFS: usize = 70;
/// Una torcia ogni tanti metri di camminamento.
const TORCH_SPACING: f32 = 15.0;
const TORCH_LUMENS: f32 = 90_000.0;

/// Bocca di un camino. `works`: bottega che tiene il fuoco acceso tutto il giorno.
#[derive(Component)]
pub struct TownChimney {
    pub works: bool,
    /// Falò all'aperto: fuma sempre.
    pub always: bool,
    /// Focolare sotto il camino: se c'è, il fumo segue il suo stato.
    pub hearth: Option<Entity>,
}

/// Focolare della casa del giocatore (`true`): lo accende e lo spegne solo lui, non l'orario.
#[derive(Component)]
pub struct OwnHearth(pub bool);

/// Luce del focolare di una casa: segue lo stato del focolare.
#[derive(Component)]
pub struct HearthLight {
    pub state: Entity,
    pub seed: f32,
}

/// L'orologio è saltato (caricamento di un salvataggio, teletrasporto nel tempo)? In quel caso
/// gli stati salvati di focolari e scuri valgono più dell'orario.
fn clock_jumped(hour: f32, last: &mut Option<f32>) -> bool {
    let jumped = last.is_some_and(|l| (hour - l).rem_euclid(24.0) > 0.5);
    *last = Some(hour);
    jumped
}

/// Sistema: di giorno e di sera i focolari si accendono da soli ai cambi d'ora; il giocatore può
/// spegnerli o accenderli fino al prossimo cambio.
fn hearth_schedule(
    clock: Res<GameClock>,
    weather: Res<WeatherState>,
    mut hearths: Query<(
        Ref<crate::hut::PropKind>,
        &mut crate::hut::PropState,
        Option<&OwnHearth>,
    )>,
    mut last: Local<Option<bool>>,
    mut last_hour: Local<Option<f32>>,
) {
    let want = fire_lit(false, clock.hour, weather.temp);
    let jumped = clock_jumped(clock.hour, &mut last_hour);
    let changed = *last != Some(want) && !jumped;
    *last = Some(want);
    for (k, mut st, own) in &mut hearths {
        let own = own.is_some_and(|o| o.0);
        if *k == crate::hut::PropKind::Hearth && (changed && !own || k.is_added()) && st.on != want
        {
            st.on = want;
        }
    }
}

/// Scuri di una casa con un abitante: li apre e chiude lui (`villagers`), non l'orario.
#[derive(Component)]
pub struct ResidentShutter;

/// Sistema: gli scuri delle case senza abitanti e li chiudono la sera (e col maltempo forte).
fn shutter_schedule(
    clock: Res<GameClock>,
    weather: Res<WeatherState>,
    mut windows: Query<(
        Ref<crate::hut::PropKind>,
        &crate::hut::PropId,
        &mut crate::hut::PropState,
        Has<ResidentShutter>,
    )>,
    mut last: Local<Option<bool>>,
    mut last_hour: Local<Option<f32>>,
) {
    let open = (7.0..19.5).contains(&clock.hour) && weather.cloud < 0.95;
    let jumped = clock_jumped(clock.hour, &mut last_hour);
    let changed = *last != Some(open) && !jumped;
    *last = Some(open);
    for (k, id, mut st, resident) in &mut windows {
        if *k == crate::hut::PropKind::Window
            && id.0.starts_with("scuri:")
            && (changed && !resident || k.is_added())
            && st.on != open
        {
            st.on = open;
        }
    }
}

/// Sistema: bagliore tremolante del focolare acceso (senza ricalcolare a ogni frame le case spente
/// o lontane dalla camera).
fn hearth_glow(
    time: Res<Time>,
    states: Query<&crate::hut::PropState>,
    cameras: Query<&GlobalTransform, With<Camera3d>>,
    mut lights: Query<(&HearthLight, &GlobalTransform, &mut PointLight)>,
) {
    let t = time.elapsed_secs();
    let step = (time.delta_secs() * 4.0).min(1.0);
    let cam = cameras
        .single()
        .map(|c| c.translation())
        .unwrap_or_default();
    for (h, gt, mut l) in &mut lights {
        let on = states.get(h.state).is_ok_and(|s| s.on);
        let cur = l.as_ref().intensity;
        if !on {
            if cur > 0.0 {
                let next = cur * (1.0 - step);
                l.intensity = if next < 25.0 { 0.0 } else { next };
            }
            continue;
        }
        if gt.translation().distance_squared(cam) > 36.0 * 36.0 {
            if (cur - 70_000.0).abs() > 50.0 {
                l.intensity = 70_000.0;
            }
            continue;
        }
        let target = 70_000.0 * (0.85 + 0.15 * (t * 9.0 + h.seed).sin() * (t * 3.7 + h.seed).cos());
        l.intensity = cur + (target - cur) * step;
    }
}

/// Pale del mulino.
#[derive(Component)]
pub struct MillSails;

/// Fuoco di un falò: fiamma e luce tremolano.
#[derive(Component)]
pub struct Campfire {
    seed: f32,
}

/// Favilla incandescente che sale a spirale dal falò.
#[derive(Component)]
struct CampfireSpark {
    from: Vec3,
    phase: f32,
    rate: f32,
    radius: f32,
    height: f32,
    spin: f32,
}

/// Sbuffo uscito da un camino del paese (non conta nel limite della stufa della casetta).
#[derive(Component)]
pub struct TownPuff;

#[derive(Component)]
struct WallTorch {
    seed: f32,
}

#[derive(Component)]
struct TorchFlame;

/// Aggiunge una lingua di fuoco organica a goccia affusolata e incurvata in `positions`/`indices`.
fn push_flame_tongue(
    positions: &mut Vec<[f32; 3]>,
    uvs: &mut Vec<[f32; 2]>,
    indices: &mut Vec<u32>,
    offset: Vec3,
    radius: f32,
    height: f32,
    lean: Vec2,
) {
    use std::f32::consts::TAU;
    const RINGS: usize = 10;
    const SIDES: usize = 12;
    let base_v = positions.len() as u32;
    for ir in 0..RINGS {
        let u = ir as f32 / (RINGS - 1) as f32;
        let prof = if u < 0.26 {
            0.36 + 0.64 * (u / 0.26).sqrt()
        } else {
            let t = (u - 0.26) / 0.74;
            ((1.0 - t * t).max(0.03)).powf(0.85) * (1.0 - t * 0.72)
        };
        let r = radius * prof;
        let curve = u * u;
        let cy = offset.y + (u - 0.44) * height;
        let cx = offset.x + lean.x * curve;
        let cz = offset.z + lean.y * curve;
        for is in 0..SIDES {
            let ang = is as f32 / SIDES as f32 * TAU;
            let (s, c) = ang.sin_cos();
            let flute = 1.0 + 0.07 * (ang * 2.0 + u * 2.8).sin();
            positions.push([cx + c * r * flute, cy, cz + s * r * flute]);
            uvs.push([is as f32 / SIDES as f32, u]);
        }
    }
    let tip = positions.len() as u32;
    positions.push([
        offset.x + lean.x * 1.05,
        offset.y + 0.56 * height,
        offset.z + lean.y * 1.05,
    ]);
    uvs.push([0.5, 1.0]);

    let stride = SIDES as u32;
    for ir in 0..(RINGS - 1) as u32 {
        for is in 0..stride {
            let next = (is + 1) % stride;
            let a = base_v + ir * stride + is;
            let b = base_v + ir * stride + next;
            let c = base_v + (ir + 1) * stride + is;
            let d = base_v + (ir + 1) * stride + next;
            indices.extend_from_slice(&[a, b, c, b, d, c]);
        }
    }
    let top_ring = base_v + (RINGS as u32 - 1) * stride;
    for is in 0..stride {
        let next = (is + 1) % stride;
        indices.extend_from_slice(&[top_ring + is, top_ring + next, tip]);
    }
}

/// Fiamma esterna multi-lingua (tre lingue organiche intrecciate, pensata per `AlphaMode::Add`).
pub fn flame_outer_mesh(radius: f32, height: f32) -> Mesh {
    let mut positions = Vec::new();
    let mut uvs = Vec::new();
    let mut indices = Vec::new();
    push_flame_tongue(
        &mut positions,
        &mut uvs,
        &mut indices,
        Vec3::ZERO,
        radius * 0.88,
        height,
        Vec2::new(radius * 0.14, -radius * 0.08),
    );
    push_flame_tongue(
        &mut positions,
        &mut uvs,
        &mut indices,
        Vec3::new(-radius * 0.34, -height * 0.07, radius * 0.18),
        radius * 0.64,
        height * 0.82,
        Vec2::new(-radius * 0.22, radius * 0.16),
    );
    push_flame_tongue(
        &mut positions,
        &mut uvs,
        &mut indices,
        Vec3::new(radius * 0.30, -height * 0.09, -radius * 0.20),
        radius * 0.58,
        height * 0.76,
        Vec2::new(radius * 0.24, -radius * 0.14),
    );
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

/// Cuore luminoso giallo-bianco a due lingue interne.
pub fn flame_core_mesh(radius: f32, height: f32) -> Mesh {
    let mut positions = Vec::new();
    let mut uvs = Vec::new();
    let mut indices = Vec::new();
    push_flame_tongue(
        &mut positions,
        &mut uvs,
        &mut indices,
        Vec3::new(0.0, -height * 0.05, 0.0),
        radius * 0.88,
        height,
        Vec2::new(-radius * 0.10, radius * 0.08),
    );
    push_flame_tongue(
        &mut positions,
        &mut uvs,
        &mut indices,
        Vec3::new(radius * 0.22, -height * 0.10, radius * 0.14),
        radius * 0.58,
        height * 0.78,
        Vec2::new(radius * 0.16, -radius * 0.10),
    );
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

/// Unisce una mesh secondaria trasformata dentro `(positions, normals, uvs, indices)`.
fn append_transformed_mesh(
    positions: &mut Vec<[f32; 3]>,
    normals: &mut Vec<[f32; 3]>,
    uvs: &mut Vec<[f32; 2]>,
    indices: &mut Vec<u32>,
    part: Mesh,
    tf: Transform,
) {
    let Some(one_engine::mesh::VertexAttributeValues::Float32x3(p_attr)) =
        part.attribute(Mesh::ATTRIBUTE_POSITION)
    else {
        return;
    };
    let n_attr = match part.attribute(Mesh::ATTRIBUTE_NORMAL) {
        Some(one_engine::mesh::VertexAttributeValues::Float32x3(n)) => Some(n),
        _ => None,
    };
    let uv_attr = match part.attribute(Mesh::ATTRIBUTE_UV_0) {
        Some(one_engine::mesh::VertexAttributeValues::Float32x2(u)) => Some(u),
        _ => None,
    };
    let base = positions.len() as u32;
    let rot = tf.rotation;
    for (i, &p) in p_attr.iter().enumerate() {
        let wp = tf.transform_point(Vec3::from_array(p));
        positions.push(wp.to_array());
        let wn = n_attr.and_then(|n| n.get(i)).map_or(Vec3::Y, |&n| {
            (rot * Vec3::from_array(n)).normalize_or_zero()
        });
        normals.push(wn.to_array());
        uvs.push(
            uv_attr
                .and_then(|u| u.get(i))
                .copied()
                .unwrap_or([0.0, 0.0]),
        );
    }
    match part.indices() {
        Some(Indices::U32(idx)) => indices.extend(idx.iter().map(|&i| base + i)),
        Some(Indices::U16(idx)) => indices.extend(idx.iter().map(|&i| base + i as u32)),
        None => indices.extend(0..p_attr.len() as u32),
    }
}

fn finish_merged(
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    uvs: Vec<[f32; 2]>,
    indices: Vec<u32>,
) -> Mesh {
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
    .with_inserted_indices(Indices::U32(indices))
}

/// Costruisce asta di legno tornita, cestello di ferro battuto e braciere per le torce delle mura.
fn wall_torch_meshes() -> (Mesh, Mesh, Mesh) {
    use std::f32::consts::TAU;
    // 1. Asta di legno affusolata.
    let mut wp = Vec::new();
    let mut wn = Vec::new();
    let mut wu = Vec::new();
    let mut wi = Vec::new();
    append_transformed_mesh(
        &mut wp,
        &mut wn,
        &mut wu,
        &mut wi,
        Cylinder::new(0.030, 1.46).mesh().resolution(10).build(),
        Transform::from_xyz(0.0, 0.73, 0.0),
    );
    append_transformed_mesh(
        &mut wp,
        &mut wn,
        &mut wu,
        &mut wi,
        Cylinder::new(0.042, 0.14).mesh().resolution(10).build(),
        Transform::from_xyz(0.0, 0.07, 0.0),
    );
    let wood_mesh = finish_merged(wp, wn, wu, wi);

    // 2. Ferro battuto: fasce d'ancoraggio e cestello svasato a quattro costole.
    let mut ip = Vec::new();
    let mut inorm = Vec::new();
    let mut iu = Vec::new();
    let mut ii = Vec::new();
    for y in [0.46, 1.18, 1.45] {
        append_transformed_mesh(
            &mut ip,
            &mut inorm,
            &mut iu,
            &mut ii,
            Cylinder::new(0.038, 0.032).mesh().resolution(10).build(),
            Transform::from_xyz(0.0, y, 0.0),
        );
    }
    append_transformed_mesh(
        &mut ip,
        &mut inorm,
        &mut iu,
        &mut ii,
        Torus::new(0.072, 0.092)
            .mesh()
            .minor_resolution(6)
            .major_resolution(14)
            .build(),
        Transform::from_xyz(0.0, 1.58, 0.0),
    );
    for k in 0..4 {
        let ang = k as f32 * TAU / 4.0 + 0.35;
        let dir = Vec3::new(ang.cos(), 0.0, ang.sin());
        let rot = Quat::from_rotation_y(-ang) * Quat::from_rotation_z(-0.34);
        append_transformed_mesh(
            &mut ip,
            &mut inorm,
            &mut iu,
            &mut ii,
            Cuboid::new(0.014, 0.19, 0.014).mesh().build(),
            Transform::from_translation(dir * 0.056 + Vec3::Y * 1.52).with_rotation(rot),
        );
    }
    let iron_mesh = finish_merged(ip, inorm, iu, ii);

    // 3. Letto di tizzoni nel cestello.
    let coals = Sphere::new(0.068).mesh().ico(1).expect("braci torcia");
    (wood_mesh, iron_mesh, coals)
}

/// Costruisce cerchio di pietre spigolose, ceppi incrociati carbonizzati e tizzoni del falò.
fn campfire_base_meshes() -> (Mesh, Mesh, Mesh) {
    use std::f32::consts::{FRAC_PI_2, TAU};
    // 1. Anello di 9 pietre grezze sfaccettate.
    let mut sp = Vec::new();
    let mut sn = Vec::new();
    let mut su = Vec::new();
    let mut si = Vec::new();
    for k in 0..9 {
        let ang = k as f32 * TAU / 9.0 + (k as f32 * 1.7).sin() * 0.07;
        let r = 0.35 + (k as f32 * 2.3).cos() * 0.024;
        let mut stone = Sphere::new(0.088).mesh().ico(1).expect("pietra falo");
        if let Some(one_engine::mesh::VertexAttributeValues::Float32x3(pos)) =
            stone.attribute_mut(Mesh::ATTRIBUTE_POSITION)
        {
            for (vi, p) in pos.iter_mut().enumerate() {
                let jag = 0.80 + ((k * 17 + vi * 31) as f32).sin().abs() * 0.34;
                p[0] *= jag;
                p[1] *= jag * 0.85;
                p[2] *= jag;
            }
        }
        append_transformed_mesh(
            &mut sp,
            &mut sn,
            &mut su,
            &mut si,
            stone,
            Transform::from_xyz(ang.cos() * r, 0.038, ang.sin() * r)
                .with_rotation(Quat::from_rotation_y(ang * 1.3))
                .with_scale(Vec3::new(1.20, 0.68, 0.92)),
        );
    }
    let mut stones = finish_merged(sp, sn, su, si).with_duplicated_vertices();
    stones.compute_flat_normals();

    // 2. Cinque ceppi di legna scura e scanalata, adagiati a capanna bassa.
    let mut lp = Vec::new();
    let mut ln = Vec::new();
    let mut lu = Vec::new();
    let mut li = Vec::new();
    for k in 0..5 {
        let ang = k as f32 * TAU / 5.0 + 0.35;
        let dir = Vec3::new(ang.cos(), 0.0, ang.sin());
        let side = Vec3::new(-dir.z, 0.0, dir.x);
        let rot = Quat::from_rotation_y(-ang) * Quat::from_rotation_z(FRAC_PI_2 - 0.32);
        let mut log = Cylinder::new(0.040, 0.50).mesh().resolution(9).build();
        if let Some(one_engine::mesh::VertexAttributeValues::Float32x3(pos)) =
            log.attribute_mut(Mesh::ATTRIBUTE_POSITION)
        {
            for (vi, p) in pos.iter_mut().enumerate() {
                let bark = 0.88 + ((k * 13 + vi * 23) as f32).cos().abs() * 0.20;
                p[0] *= bark;
                p[2] *= bark;
            }
        }
        append_transformed_mesh(
            &mut lp,
            &mut ln,
            &mut lu,
            &mut li,
            log,
            Transform::from_translation(dir * 0.055 + side * 0.040 + Vec3::Y * 0.082)
                .with_rotation(rot),
        );
    }
    let mut logs = finish_merged(lp, ln, lu, li).with_duplicated_vertices();
    logs.compute_flat_normals();

    // 3. Tizzoni sfaccettati al centro del braciere.
    let mut ep = Vec::new();
    let mut en = Vec::new();
    let mut eu = Vec::new();
    let mut ei = Vec::new();
    for k in 0..10 {
        let ang = k as f32 * TAU / 10.0;
        let rr = if k < 7 { 0.13 } else { 0.05 };
        let chunk = Sphere::new(0.052).mesh().ico(0).expect("tizzone");
        append_transformed_mesh(
            &mut ep,
            &mut en,
            &mut eu,
            &mut ei,
            chunk,
            Transform::from_xyz(ang.cos() * rr, 0.03, ang.sin() * rr)
                .with_rotation(Quat::from_rotation_y(ang * 2.1))
                .with_scale(Vec3::new(1.25, 0.65, 0.95)),
        );
    }
    let mut embers = finish_merged(ep, en, eu, ei).with_duplicated_vertices();
    embers.compute_flat_normals();
    (stones, logs, embers)
}

/// Il fuoco di una casa è acceso a quest'ora con questa temperatura?
pub fn fire_lit(works: bool, hour: f32, temp: f32) -> bool {
    if works {
        return (6.0..21.0).contains(&hour);
    }
    (6.0..9.5).contains(&hour) || (17.0..23.0).contains(&hour) || temp < 9.0
}

/// Punti a passo costante lungo il percorso chiuso `path`.
pub fn points_every(path: &[Vec3], spacing: f32) -> Vec<Vec3> {
    let mut out = Vec::new();
    let mut left = spacing / 2.0;
    for (i, a) in path.iter().enumerate() {
        let b = path[(i + 1) % path.len()];
        let len = a.xz().distance(b.xz());
        // Le torri sono salti di quota: lì non serve una torcia a mezz'aria.
        if len < 1e-3 || (a.y - b.y).abs() > 0.6 {
            continue;
        }
        let mut at = left;
        while at < len {
            out.push(a.lerp(b, at / len));
            at += spacing;
        }
        left = at - len;
    }
    out
}

/// Sistema: sbuffi volumetrici dai camini accesi più vicini al giocatore, a turno (zero allocazioni
/// di mesh o materiali a runtime grazie a [`SmokePalette`]).
#[allow(clippy::too_many_arguments)]
fn town_smoke(
    mut commands: Commands,
    time: Res<Time>,
    clock: Res<GameClock>,
    weather: Res<WeatherState>,
    palette: Res<SmokePalette>,
    player: Query<&Transform, With<Player>>,
    chimneys: Query<(&TownChimney, &GlobalTransform)>,
    hearth_states: Query<&crate::hut::PropState>,
    puffs: Query<(), With<TownPuff>>,
    mut state: Local<(f32, usize, usize)>,
) {
    state.0 -= time.delta_secs();
    if state.0 > 0.0 || puffs.iter().count() >= MAX_PUFFS {
        return;
    }
    state.0 = 0.11;
    let Ok(me) = player.single() else {
        return;
    };
    let me = me.translation;
    let mut lit: Vec<(f32, Vec3, bool)> = chimneys
        .iter()
        .filter(|(c, _)| match c.hearth {
            Some(h) => hearth_states.get(h).is_ok_and(|s| s.on),
            None => c.always || fire_lit(c.works, clock.hour, weather.temp),
        })
        .map(|(c, g)| {
            (
                g.translation().distance_squared(me),
                g.translation(),
                c.always,
            )
        })
        .filter(|(d, ..)| *d < SMOKE_RANGE * SMOKE_RANGE)
        .collect();
    if lit.is_empty() {
        return;
    }
    if state.2 != lit.len() {
        state.2 = lit.len();
        info!("[PAESE] camini accesi vicini: {}", lit.len());
    }
    lit.sort_by(|a, b| a.0.total_cmp(&b.0));
    lit.truncate(MAX_SMOKING);
    state.1 = (state.1 + 1) % lit.len();
    let (_, top, campfire) = lit[state.1];
    let t = time.elapsed_secs();
    let push = 0.14 + weather.wind * 0.075;
    let tone = if campfire {
        SmokeTone::Campfire
    } else {
        SmokeTone::Chimney
    };
    let peak_alpha = if campfire { 0.36 } else { 0.68 };
    let (bin, mat) = palette.level(tone, peak_alpha * 0.22);
    let rot = Quat::from_euler(
        EulerRot::YXZ,
        (t * 7.13 + state.1 as f32).rem_euclid(std::f32::consts::TAU),
        (t * 2.71).sin() * 0.45,
        (t * 3.19).cos() * 0.45,
    );
    let init_s = if campfire { 0.24 } else { 0.46 };
    commands.spawn((
        SceneNode,
        TownPuff,
        SmokePuff {
            age: 0.0,
            life: if campfire { 5.2 } else { 6.4 },
            size: if campfire { 1.35 } else { 3.4 },
            tone,
            alpha: peak_alpha,
            phase: t * 1.9 + state.1 as f32 * 0.8,
            spin: 0.24 * if state.1.is_multiple_of(2) { 1.0 } else { -1.0 },
            bin,
            drift: Vec2::new(
                push + (t * 12.9).sin() * 0.05,
                push * 0.4 + (t * 78.2).cos() * 0.05,
            ),
        },
        Mesh3d(palette.mesh.clone()),
        MeshMaterial3d(mat),
        Transform::from_translation(top)
            .with_rotation(rot)
            .with_scale(Vec3::new(init_s, init_s * 1.15, init_s)),
        NotShadowCaster,
    ));
}

/// Sistema: (ri)crea le torce in ferro battuto quando cambia il percorso sulle mura.
fn sync_torches(
    mut commands: Commands,
    village: Res<VillageInfo>,
    existing: Query<Entity, With<WallTorch>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut built: Local<(usize, Option<Vec3>)>,
) {
    let stamp = (village.patrol.len(), village.patrol.first().copied());
    if village.patrol.is_empty() || (*built == stamp && !existing.is_empty()) {
        return;
    }
    *built = stamp;
    for e in &existing {
        commands.entity(e).despawn();
    }
    let (wood_mesh, iron_mesh, coals_mesh) = wall_torch_meshes();
    let post = meshes.add(wood_mesh);
    let basket = meshes.add(iron_mesh);
    let coals = meshes.add(coals_mesh);
    let flame_outer = meshes.add(flame_outer_mesh(0.092, 0.27));
    let flame_inner = meshes.add(flame_core_mesh(0.050, 0.17));
    let wood = materials.add(StandardMaterial {
        base_color: Color::srgb(0.24, 0.16, 0.10),
        perceptual_roughness: 0.88,
        ..default()
    });
    let iron = materials.add(StandardMaterial {
        base_color: Color::srgb(0.13, 0.12, 0.12),
        metallic: 0.82,
        perceptual_roughness: 0.52,
        ..default()
    });
    let ember_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.32, 0.10, 0.03),
        emissive: LinearRgba::rgb(2.4, 0.55, 0.08),
        perceptual_roughness: 0.85,
        ..default()
    });
    let fire_outer = materials.add(StandardMaterial {
        base_color: Color::srgba(1.0, 0.45, 0.10, 0.72),
        emissive: LinearRgba::rgb(3.6, 1.15, 0.16),
        alpha_mode: AlphaMode::Add,
        unlit: true,
        ..default()
    });
    let fire_core = materials.add(StandardMaterial {
        base_color: Color::srgba(1.0, 0.80, 0.30, 0.75),
        emissive: LinearRgba::rgb(3.2, 1.9, 0.45),
        alpha_mode: AlphaMode::Add,
        unlit: true,
        ..default()
    });
    let spots = points_every(&village.patrol, TORCH_SPACING);
    info!("[PAESE] {} torce sulle mura", spots.len());
    for (i, at) in spots.into_iter().enumerate() {
        // Sul lato verso il paese, per non intralciare la ronda.
        let inward = (village.center - at.xz()).normalize_or_zero() * 0.8;
        let base = at + Vec3::new(inward.x, 0.0, inward.y);
        commands
            .spawn((
                SceneNode,
                WallTorch {
                    seed: i as f32 * 2.3,
                },
                Transform::from_translation(base),
                Visibility::default(),
            ))
            .with_children(|p| {
                p.spawn((
                    Mesh3d(post.clone()),
                    MeshMaterial3d(wood.clone()),
                    Transform::IDENTITY,
                ));
                p.spawn((
                    Mesh3d(basket.clone()),
                    MeshMaterial3d(iron.clone()),
                    Transform::IDENTITY,
                    NotShadowCaster,
                ));
                p.spawn((
                    TorchFlame,
                    Mesh3d(flame_outer.clone()),
                    MeshMaterial3d(fire_outer.clone()),
                    Transform::from_xyz(0.0, 1.66, 0.0),
                    NotShadowCaster,
                    Visibility::Hidden,
                ))
                .with_children(|f| {
                    f.spawn((
                        Mesh3d(flame_inner.clone()),
                        MeshMaterial3d(fire_core.clone()),
                        Transform::from_xyz(0.0, -0.03, 0.0),
                        NotShadowCaster,
                    ));
                    f.spawn((
                        Mesh3d(coals.clone()),
                        MeshMaterial3d(ember_mat.clone()),
                        Transform::from_xyz(0.0, -0.12, 0.0).with_scale(Vec3::new(1.0, 0.65, 1.0)),
                        NotShadowCaster,
                    ));
                });
                p.spawn((
                    PointLight {
                        color: Color::srgb(1.0, 0.68, 0.36),
                        intensity: 0.0,
                        range: 13.0,
                        shadow_maps_enabled: false,
                        ..default()
                    },
                    Transform::from_xyz(0.0, 1.76, 0.0),
                ));
            });
    }
}

/// Sistema: le torce si accendono al buio e le lingue di fuoco danzano vicino alla camera.
#[allow(clippy::type_complexity)]
fn light_torches(
    time: Res<Time>,
    clock: Res<GameClock>,
    settings: Res<AudioSettings>,
    cameras: Query<&GlobalTransform, With<Camera3d>>,
    torches: Query<(&WallTorch, &GlobalTransform, &Children)>,
    mut flames: Query<(&mut Visibility, &mut Transform), With<TorchFlame>>,
    mut lights: Query<&mut PointLight>,
) {
    let dark = daylight(clock.hour, clock.sunrise, clock.sunset) < 0.45;
    let now = time.elapsed_secs();
    let cam = cameras
        .single()
        .map(|c| c.translation())
        .unwrap_or_default();
    for (torch, gt, children) in &torches {
        let near = dark && gt.translation().distance_squared(cam) <= 52.0 * 52.0;
        let flicker = if near {
            1.0 + 0.16 * (now * 11.0 + torch.seed).sin() * (now * 7.3 + torch.seed).cos()
        } else {
            1.0
        };
        let sway_x = 0.11 * (now * 6.4 + torch.seed).sin();
        let sway_z = 0.11 * (now * 5.1 + torch.seed * 1.3).cos();
        for child in children.iter() {
            if let Ok((mut vis, mut t)) = flames.get_mut(child) {
                vis.set_if_neq(if dark {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                });
                // Di giorno o da lontano non si riscrive la trasformazione a ogni frame (ADR 0056).
                if near {
                    t.scale =
                        Vec3::new(0.92 + flicker * 0.08, flicker * 1.16, 0.92 + flicker * 0.08);
                    t.rotation = Quat::from_euler(EulerRot::XYZ, sway_x, torch.seed, sway_z);
                }
            }
            if let Ok(mut light) = lights.get_mut(child) {
                let target = if dark && settings.gfx.interior_lights {
                    TORCH_LUMENS * flicker
                } else {
                    0.0
                };
                if (light.as_ref().intensity - target).abs() > 1.0 {
                    light.intensity = target;
                } else if target == 0.0 && light.as_ref().intensity != 0.0 {
                    light.intensity = 0.0;
                }
            }
        }
    }
}

/// Aggiunge a un luogo un falò acceso con pietre, ceppi carbonizzati, braci, lingue di fuoco,
/// faville ascendenti, fumo e luce.
pub fn spawn_campfire(
    parent: &mut ChildSpawnerCommands,
    at: Vec3,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
) {
    // Sottoterra (gallerie della grotta) il fumo non ha dove uscire: niente sbuffi.
    if at.y > -0.5 {
        parent.spawn((
            TownChimney {
                works: true,
                always: true,
                hearth: None,
            },
            Transform::from_translation(at + Vec3::Y * 0.65),
        ));
    }
    let (stones_mesh, logs_mesh, embers_mesh) = campfire_base_meshes();
    let stone_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.14, 0.13, 0.12),
        perceptual_roughness: 0.96,
        reflectance: 0.18,
        ..default()
    });
    let charred_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.045, 0.032, 0.024),
        emissive: LinearRgba::rgb(0.08, 0.015, 0.002),
        perceptual_roughness: 0.95,
        reflectance: 0.12,
        ..default()
    });
    let ember_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.18, 0.04, 0.01),
        emissive: LinearRgba::rgb(2.6, 0.52, 0.05),
        perceptual_roughness: 0.88,
        ..default()
    });
    let base_y = at - Vec3::Y * 0.16;
    parent.spawn((
        Mesh3d(meshes.add(stones_mesh)),
        MeshMaterial3d(stone_mat),
        Transform::from_translation(base_y),
        NotShadowCaster,
    ));
    parent.spawn((
        Mesh3d(meshes.add(logs_mesh)),
        MeshMaterial3d(charred_mat),
        Transform::from_translation(base_y),
        NotShadowCaster,
    ));
    parent.spawn((
        Mesh3d(meshes.add(embers_mesh)),
        MeshMaterial3d(ember_mat),
        Transform::from_translation(base_y),
        NotShadowCaster,
    ));

    let outer_mat = materials.add(StandardMaterial {
        base_color: Color::srgba(1.0, 0.42, 0.08, 0.68),
        emissive: LinearRgba::rgb(3.2, 0.98, 0.12),
        alpha_mode: AlphaMode::Add,
        unlit: true,
        ..default()
    });
    let core_mat = materials.add(StandardMaterial {
        base_color: Color::srgba(1.0, 0.78, 0.28, 0.72),
        emissive: LinearRgba::rgb(3.0, 1.75, 0.38),
        alpha_mode: AlphaMode::Add,
        unlit: true,
        ..default()
    });
    let spark_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(1.0, 0.82, 0.36),
        emissive: LinearRgba::rgb(6.0, 3.4, 0.7),
        unlit: true,
        ..default()
    });
    let spark_mesh = meshes.add(Sphere::new(0.011).mesh().ico(0).expect("favilla falo"));
    for i in 0..6u32 {
        let f = i as f32 / 6.0;
        parent.spawn((
            CampfireSpark {
                from: at,
                phase: f + (at.x * 0.17).fract(),
                rate: 0.48 + (i % 3) as f32 * 0.14,
                radius: 0.07 + (i % 4) as f32 * 0.035,
                height: 0.85 + (i % 3) as f32 * 0.28,
                spin: if i.is_multiple_of(2) { 3.4 } else { -3.1 },
            },
            Mesh3d(spark_mesh.clone()),
            MeshMaterial3d(spark_mat.clone()),
            Transform::from_translation(at),
            NotShadowCaster,
        ));
    }

    let inner_mesh = meshes.add(flame_core_mesh(0.125, 0.36));
    parent
        .spawn((
            Campfire { seed: at.x * 3.1 },
            Mesh3d(meshes.add(flame_outer_mesh(0.22, 0.56))),
            MeshMaterial3d(outer_mat),
            PointLight {
                color: Color::srgb(1.0, 0.62, 0.3),
                intensity: 60_000.0,
                range: 11.0,
                shadow_maps_enabled: false,
                ..default()
            },
            Transform::from_translation(at + Vec3::Y * 0.06),
            NotShadowCaster,
        ))
        .with_children(|f| {
            f.spawn((
                Mesh3d(inner_mesh),
                MeshMaterial3d(core_mat),
                Transform::from_xyz(0.0, -0.04, 0.0),
                NotShadowCaster,
            ));
        });
}

/// Sistema: le fiamme dei falò vicini danzano e le faville salgono a spirale.
#[allow(clippy::type_complexity)]
fn flicker_fires(
    time: Res<Time>,
    cameras: Query<&GlobalTransform, With<Camera3d>>,
    mut fires: Query<
        (&Campfire, &GlobalTransform, &mut Transform, &mut PointLight),
        Without<CampfireSpark>,
    >,
    mut sparks: Query<(&CampfireSpark, &GlobalTransform, &mut Transform), Without<Campfire>>,
) {
    let now = time.elapsed_secs();
    let cam = cameras
        .single()
        .map(|c| c.translation())
        .unwrap_or_default();
    for (fire, gt, mut t, mut light) in &mut fires {
        if gt.translation().distance_squared(cam) > 55.0 * 55.0 {
            continue;
        }
        let k = 1.0 + 0.18 * (now * 9.0 + fire.seed).sin() * (now * 6.1 + fire.seed).cos();
        let sway_x = 0.10 * (now * 5.4 + fire.seed).sin();
        let sway_z = 0.10 * (now * 4.3 + fire.seed * 1.4).cos();
        t.scale = Vec3::new(0.92 + k * 0.08, k * 1.14, 0.92 + k * 0.08);
        t.rotation = Quat::from_euler(EulerRot::XYZ, sway_x, fire.seed, sway_z);
        light.intensity = 60_000.0 * k;
    }
    for (s, gt, mut tf) in &mut sparks {
        if gt.translation().distance_squared(cam) > 45.0 * 45.0 {
            continue;
        }
        let u = (now * s.rate + s.phase).fract();
        let ang = u * s.spin * 2.4 + s.phase * std::f32::consts::TAU;
        let r = s.radius * (0.35 + u * 0.95);
        tf.translation = s.from + Vec3::new(ang.cos() * r, 0.06 + u * s.height, ang.sin() * r);
        tf.scale = Vec3::splat((1.12 - u).clamp(0.15, 1.0));
    }
}

/// Sistema: girano le pale del mulino, più in fretta col vento.
fn turn_sails(
    time: Res<Time>,
    weather: Res<WeatherState>,
    mut sails: Query<&mut Transform, With<MillSails>>,
) {
    let speed = 0.25 + weather.wind * 0.08;
    for mut t in &mut sails {
        t.rotate_local_z(-speed * time.delta_secs());
    }
}

pub fn plugin(app: &mut App) {
    app.add_systems(
        Update,
        (
            town_smoke,
            sync_torches,
            light_torches,
            flicker_fires,
            turn_sails,
            hearth_schedule,
            shutter_schedule,
            hearth_glow,
        ),
    )
    .add_systems(
        Update,
        burn_player.run_if(in_state(crate::AppState::Playing)),
    );
}

/// Danno di una scottatura (vita) e ogni quanti secondi si ripete restando nel fuoco (ADR 0064).
pub const BURN_DAMAGE: f32 = 4.0;
pub const BURN_EVERY: f32 = 0.8;
/// Raggio (m) delle fiamme di un falò e di un focolare, attorno al loro centro.
const CAMPFIRE_RADIUS: f32 = 0.45;
const HEARTH_RADIUS: f32 = 0.35;

/// I piedi del giocatore (centro del corpo `center`, capsula larga 0,35 m) sono nelle fiamme che
/// stanno in `fire` con raggio `radius`? Le fiamme salgono di 0,9 m dal loro centro.
pub fn in_flames(center: Vec3, fire: Vec3, radius: f32) -> bool {
    let feet = center.y - crate::player::FEET_BELOW_CENTER;
    let flat = Vec2::new(center.x - fire.x, center.z - fire.z).length();
    flat < radius + 0.2 && feet > fire.y - 0.6 && feet < fire.y + 0.9
}

/// Sistema: stare nelle fiamme di un falò o di un focolare acceso toglie vita a intervalli, con
/// uno sfrigolio e un avviso (segnalazione 2026-11-27_12-37-35, «il fuoco non fa danno»).
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn burn_player(
    time: Res<Time>,
    cheats: Res<crate::shell::Cheats>,
    mut session: ResMut<crate::save::Session>,
    mut player: Query<
        (&GlobalTransform, &mut crate::player::PlayerHealth),
        With<crate::player::Player>,
    >,
    fires: Query<&GlobalTransform, With<Campfire>>,
    hearths: Query<(&GlobalTransform, &crate::world_props::HearthFlame)>,
    states: Query<&crate::hut::PropState>,
    mut wait: Local<f32>,
) {
    let Ok((body, mut hp)) = player.single_mut() else {
        return;
    };
    let p = body.translation();
    let burning = fires
        .iter()
        .any(|f| in_flames(p, f.translation(), CAMPFIRE_RADIUS))
        || hearths.iter().any(|(f, h)| {
            states.get(h.state).is_ok_and(|s| s.on) && in_flames(p, f.translation(), HEARTH_RADIUS)
        });
    if !burning {
        // Uscito dal fuoco: la prossima volta brucia subito.
        *wait = 0.0;
        return;
    }
    *wait -= time.delta_secs();
    if *wait > 0.0 {
        return;
    }
    *wait = BURN_EVERY;
    if cheats.god || hp.current <= 0.0 {
        return;
    }
    hp.current = (hp.current - BURN_DAMAGE).max(0.0);
    crate::sfx::play(crate::sfx::Sfx::Burn);
    crate::fire_sound::ouch();
    session.notify("Ti stai bruciando!");
    info!("[FUOCO] scottatura, vita {:.0}", hp.current);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Il falò della grotta delle stele (segnalazione 2026-11-27_12-37-35): in piedi nel fuoco
    /// si brucia, accanto no, e nemmeno saltandoci sopra in alto.
    #[test]
    fn standing_in_a_fire_burns_but_beside_it_does_not() {
        let fire = Vec3::new(10.0, 1.0, 5.0);
        let stand = |dx: f32, dy: f32| Vec3::new(10.0 + dx, 1.0 + 0.85 + dy, 5.0);
        assert!(in_flames(stand(0.0, 0.0), fire, CAMPFIRE_RADIUS));
        assert!(in_flames(stand(0.6, 0.0), fire, CAMPFIRE_RADIUS));
        assert!(!in_flames(stand(1.0, 0.0), fire, CAMPFIRE_RADIUS));
        assert!(!in_flames(stand(0.0, 1.5), fire, CAMPFIRE_RADIUS));
        // Il focolare è più piccolo.
        assert!(!in_flames(stand(0.6, 0.0), fire, HEARTH_RADIUS));
    }

    #[test]
    fn clock_jumps_are_told_from_normal_time() {
        let mut last = None;
        assert!(!clock_jumped(8.0, &mut last));
        assert!(!clock_jumped(8.01, &mut last));
        assert!(clock_jumped(19.0, &mut last));
        assert!(clock_jumped(3.0, &mut last));
        assert!(clock_jumped(23.99, &mut last));
        assert!(
            !clock_jumped(0.01, &mut last),
            "la mezzanotte non è un salto"
        );
    }

    #[test]
    fn houses_light_the_fire_morning_and_evening_or_when_cold() {
        assert!(fire_lit(false, 7.0, 20.0));
        assert!(fire_lit(false, 20.0, 20.0));
        assert!(!fire_lit(false, 13.0, 20.0));
        assert!(fire_lit(false, 13.0, 4.0));
        assert!(!fire_lit(false, 3.0, 20.0));
    }

    #[test]
    fn workshops_burn_all_day() {
        assert!(fire_lit(true, 13.0, 25.0));
        assert!(!fire_lit(true, 23.0, 25.0));
    }

    #[test]
    fn torches_are_evenly_spaced_and_skip_jumps() {
        let square = [
            Vec3::new(0.0, 1.0, 0.0),
            Vec3::new(30.0, 1.0, 0.0),
            Vec3::new(30.0, 1.0, 30.0),
            Vec3::new(0.0, 1.0, 30.0),
        ];
        let pts = points_every(&square, 15.0);
        assert_eq!(pts.len(), 8);
        for w in pts.windows(2) {
            assert!(w[0].distance(w[1]) <= 15.0 + 1e-3);
        }
        let jump = [Vec3::ZERO, Vec3::new(20.0, 3.0, 0.0)];
        assert!(points_every(&jump, 5.0).is_empty());
    }
}
