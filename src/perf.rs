//! Misure delle prestazioni per la riga `[PERF]` del log (una al minuto, anche giocando).
//!
//! Il 27-11-2026 su Windows gli FPS sono scesi da 122 a 18 in un'ora e mezza mentre entità, mesh,
//! materiali e luci restavano fermi; il log diceva che il contatore dei tick del mondo del render
//! aveva superato i 3,26 miliardi. Qui si misura ciò che allora mancava:
//! - fotogrammi, tempo medio e massimo del fotogramma nell'ultimo minuto;
//! - quanti tick avanzano per fotogramma il mondo principale e quello del render (un tick per ogni
//!   sistema eseguito: se crescono, qualcosa gira sempre più volte);
//! - quante viste disegna il render (camera e ombre).

use bevy::prelude::*;
use bevy::render::view::ExtractedView;
use bevy::render::{Render, RenderApp, RenderSystems};
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

/// Eventi della sessione che potrebbero far crescere il costo di un fotogramma: si contano e si
/// scrivono nel log come `[EVENTO]`, con l'ora reale e quella di gioco.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    /// Attesa con T (o `salta` nella shell).
    Wait,
    /// Viaggio fra le regioni.
    Travel,
    /// Mappa aperta.
    Map,
    /// Opzioni grafiche cambiate.
    Graphics,
    /// Segnalazione F12.
    Report,
}

impl Event {
    const ALL: [Event; 5] = [
        Event::Wait,
        Event::Travel,
        Event::Map,
        Event::Graphics,
        Event::Report,
    ];

    fn label(self) -> &'static str {
        match self {
            Event::Wait => "attese",
            Event::Travel => "viaggi",
            Event::Map => "mappa aperta",
            Event::Graphics => "grafica cambiata",
            Event::Report => "segnalazioni F12",
        }
    }
}

static EVENTS: [AtomicU32; 5] = [const { AtomicU32::new(0) }; 5];

/// Conta un evento e lo scrive nel log.
pub fn event(kind: Event, detail: &str) {
    let i = Event::ALL.iter().position(|k| *k == kind).unwrap_or(0);
    let n = EVENTS[i].fetch_add(1, Ordering::Relaxed) + 1;
    info!("[EVENTO] {} n. {n}: {detail}", kind.label());
}

/// Riassunto degli eventi della sessione, per `prestazioni.txt`.
pub fn events_summary() -> String {
    Event::ALL
        .iter()
        .enumerate()
        .map(|(i, k)| format!("{} {}", k.label(), EVENTS[i].load(Ordering::Relaxed)))
        .collect::<Vec<_>>()
        .join(", ")
}

/// Righe da tenere per tutta la partita (le altre del log si perdono dopo 400 righe).
const HISTORY_TAGS: [&str; 4] = ["[PERF]", "[EVENTO]", "[DIAGNOSI]", "[GRAFICA]"];
/// Al massimo: più di un giorno di partita a una riga `[PERF]` al minuto.
const HISTORY_KEEP: usize = 4000;
static HISTORY: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// Dal log: tiene le righe utili a capire un calo di FPS.
pub fn remember(line: &str) {
    if HISTORY_TAGS.iter().any(|t| line.contains(t))
        && let Ok(mut h) = HISTORY.lock()
    {
        if h.len() >= HISTORY_KEEP {
            h.remove(0);
        }
        h.push(line.to_string());
    }
}

/// Lo storico delle righe utili della partita.
pub fn history() -> Vec<String> {
    HISTORY.lock().map(|h| h.clone()).unwrap_or_default()
}

/// Valori scritti dal mondo del render e letti dal principale.
#[derive(Resource, Clone, Default)]
pub struct RenderProbe(Arc<RenderCounters>);

#[derive(Default)]
pub struct RenderCounters {
    /// Tick del mondo del render alla fine dell'ultimo fotogramma.
    tick: AtomicU32,
    /// Fotogrammi disegnati dal render.
    frames: AtomicU64,
    /// Viste estratte nell'ultimo fotogramma (camere e viste delle ombre).
    views: AtomicU32,
    /// Il massimo di viste in un fotogramma dall'ultima lettura.
    views_max: AtomicU32,
}

/// Fotogrammi del mondo principale dall'ultima riga `[PERF]`.
#[derive(Resource, Default)]
pub struct FrameWindow {
    frames: u32,
    sum: f64,
    max: f64,
}

/// Valori del minuto precedente, per le differenze.
#[derive(Default)]
pub struct PerfMarks {
    main_tick: u32,
    render_tick: u32,
    render_frames: u64,
}

/// Riassunto di un minuto, già pronto per la riga `[PERF]`.
pub struct Sample {
    pub frames: u32,
    pub ms_avg: f64,
    pub ms_max: f64,
    pub main_ticks_per_frame: f64,
    pub render_ticks_per_frame: f64,
    pub views: u32,
    pub views_max: u32,
}

fn count_frames(time: Res<Time<Real>>, mut w: ResMut<FrameWindow>) {
    let ms = time.delta_secs_f64() * 1000.0;
    w.frames += 1;
    w.sum += ms;
    w.max = w.max.max(ms);
}

/// Nel mondo del render, a fine fotogramma: tick e viste.
fn probe_render(
    probe: Res<RenderProbe>,
    tick: bevy::ecs::system::SystemChangeTick,
    views: Query<(), With<ExtractedView>>,
) {
    let c = &probe.0;
    c.tick.store(tick.this_run().get(), Ordering::Relaxed);
    c.frames.fetch_add(1, Ordering::Relaxed);
    let n = views.iter().count() as u32;
    c.views.store(n, Ordering::Relaxed);
    c.views_max.fetch_max(n, Ordering::Relaxed);
}

/// Chiude il minuto: medie dei fotogrammi e tick per fotogramma dei due mondi.
pub fn take_sample(world: &mut World, marks: &mut PerfMarks) -> Sample {
    let main_tick = world.change_tick().get();
    let window = std::mem::take(&mut *world.resource_mut::<FrameWindow>());
    let probe = world.resource::<RenderProbe>().0.clone();
    let render_tick = probe.tick.load(Ordering::Relaxed);
    let render_frames = probe.frames.load(Ordering::Relaxed);
    let views_max = probe.views_max.swap(0, Ordering::Relaxed);
    let frames = window.frames.max(1);
    let rframes = (render_frames - marks.render_frames).max(1);
    let per = |now: u32, before: u32, n: f64| {
        if before == 0 {
            0.0
        } else {
            now.wrapping_sub(before) as f64 / n
        }
    };
    let sample = Sample {
        frames: window.frames,
        ms_avg: window.sum / frames as f64,
        ms_max: window.max,
        main_ticks_per_frame: per(main_tick, marks.main_tick, frames as f64),
        render_ticks_per_frame: per(render_tick, marks.render_tick, rframes as f64),
        views: probe.views.load(Ordering::Relaxed),
        views_max,
    };
    *marks = PerfMarks {
        main_tick,
        render_tick,
        render_frames,
    };
    sample
}

/// I componenti di un oggetto, senza quelli comuni a tutti (per raggruppare nelle misure).
fn kinds_of(world: &World, e: Entity) -> String {
    let Ok(ent) = world.get_entity(e) else {
        return String::new();
    };
    let mut kinds: Vec<String> = ent
        .archetype()
        .components()
        .iter()
        .filter_map(|id| world.components().get_info(*id))
        .map(|i| i.name().to_string())
        .map(|n| {
            n.rsplit("::")
                .next()
                .unwrap_or(&n)
                .trim_end_matches('>')
                .to_string()
        })
        .filter(|n| {
            !matches!(
                n.as_str(),
                "Transform"
                    | "GlobalTransform"
                    | "TransformTreeChanged"
                    | "InheritedVisibility"
                    | "ViewVisibility"
                    | "Visibility"
                    | "ChildOf"
                    | "Children"
                    | "VisibilityClass"
            )
        })
        .collect();
    kinds.sort();
    kinds.truncate(6);
    kinds.join(",")
}

/// Fase 5, solo per le misure (`PLANET_ONE_CONTA_MESH=1`): ogni 5 secondi scrive nel log quante
/// mesh sono visibili dalla camera e quanti triangoli hanno, raggruppate per tipo (i componenti
/// dell'oggetto, o del genitore per le parti senza nome). Serve a vedere cosa disegna la scheda.
/// I triangoli delle mesh già passate al render (solo GPU) non si contano.
#[allow(clippy::type_complexity)]
fn count_meshes(
    world: &mut World,
    state: &mut bevy::ecs::system::SystemState<
        Query<(
            Entity,
            &Mesh3d,
            &ViewVisibility,
            Option<&ChildOf>,
            Has<bevy::mesh::skinning::SkinnedMesh>,
        )>,
    >,
    mut acc: Local<f32>,
) {
    *acc += world.resource::<Time<Real>>().delta_secs();
    if *acc < 5.0 {
        return;
    }
    *acc = 0.0;
    let seen: Vec<(Entity, Option<Entity>, bool, usize)> = {
        let Ok(q) = state.get(world) else {
            return;
        };
        let meshes = world.resource::<Assets<Mesh>>();
        q.iter()
            .filter(|(_, _, v, _, _)| v.get())
            .map(|(e, m, _, parent, skinned)| {
                // Le mesh solo GPU (`pbr::gpu_only`) non si leggono più qui: contano zero.
                let tris = meshes
                    .get(&m.0)
                    .map_or(0, |m| match m.try_indices_option() {
                        Ok(Some(i)) => i.len() / 3,
                        _ => 0,
                    });
                (e, parent.map(|p| p.parent()), skinned, tris)
            })
            .collect()
    };
    let mut groups: std::collections::HashMap<String, (u32, usize)> = Default::default();
    let (mut n, mut total) = (0u32, 0usize);
    for (e, parent, skinned, tris) in seen {
        let own = kinds_of(world, e);
        let mut key = match parent {
            Some(p) if own.starts_with("Mesh3d,MeshMaterial3d") || own.is_empty() => {
                format!("figlio di [{}]", kinds_of(world, p))
            }
            _ => own,
        };
        if skinned {
            key = format!("animata {key}");
        }
        let g = groups.entry(key).or_default();
        g.0 += 1;
        g.1 += tris;
        n += 1;
        total += tris;
    }
    let mut rows: Vec<_> = groups.into_iter().collect();
    rows.sort_by_key(|r| std::cmp::Reverse(r.1.1));
    info!("[MESH] {n} mesh visibili, {total} triangoli");
    for (k, (n, t)) in rows.into_iter().take(15) {
        info!("[MESH]   {t:8} triangoli in {n:4} mesh  {k}");
    }
}

/// Fase 5, solo per le misure: `PLANET_ONE_PERSONAGGI=senza-ombra` toglie l'ombra a tutte le mesh
/// animate, `nascosti` le nasconde. Per sapere quanto costano i personaggi alla scheda.
#[allow(clippy::type_complexity)]
fn probe_characters(
    mut commands: Commands,
    mut skinned: Query<
        (Entity, &mut Visibility),
        (
            With<bevy::mesh::skinning::SkinnedMesh>,
            Without<bevy::light::NotShadowCaster>,
        ),
    >,
) {
    let mode = std::env::var("PLANET_ONE_PERSONAGGI").unwrap_or_default();
    for (e, mut vis) in &mut skinned {
        commands.entity(e).insert(bevy::light::NotShadowCaster);
        if mode == "nascosti" {
            *vis = Visibility::Hidden;
        }
    }
}

/// Fase 5, solo per le misure (`PLANET_ONE_CONTA_MOSSI=1`): ogni 5 secondi scrive nel log quanti
/// oggetti hanno la trasformazione cambiata a ogni fotogramma, raggruppati per tipo (i componenti
/// dell'oggetto, senza quelli comuni a tutti). Serve a trovare chi fa lavorare la propagazione.
fn count_moved(
    world: &mut World,
    state: &mut bevy::ecs::system::SystemState<Query<(Entity, Ref<Transform>)>>,
    mut acc: Local<(f32, u32, std::collections::HashMap<String, u32>)>,
) {
    let dt = world.resource::<Time<Real>>().delta_secs();
    let moved: Vec<Entity> = {
        let Ok(q) = state.get(world) else {
            return;
        };
        q.iter()
            .filter(|(_, t)| t.is_changed() && !t.is_added())
            .map(|(e, _)| e)
            .collect()
    };
    acc.1 += 1;
    for e in moved {
        let Ok(ent) = world.get_entity(e) else {
            continue;
        };
        *acc.2.entry(kinds_of(world, ent.id())).or_default() += 1;
    }
    acc.0 += dt;
    if acc.0 >= 5.0 {
        let frames = acc.1.max(1) as f32;
        let total: u32 = acc.2.values().sum();
        let mut rows: Vec<_> = acc.2.drain().collect();
        rows.sort_by_key(|r| std::cmp::Reverse(r.1));
        info!(
            "[MOSSI] {:.0} trasformazioni cambiate per fotogramma",
            total as f32 / frames
        );
        for (k, n) in rows.into_iter().take(12) {
            info!("[MOSSI]   {:6.0}  {k}", n as f32 / frames);
        }
        *acc = (0.0, 0, Default::default());
    }
}

pub fn plugin(app: &mut App) {
    let probe = RenderProbe::default();
    app.insert_resource(probe.clone())
        .init_resource::<FrameWindow>()
        .add_systems(Last, count_frames);
    if std::env::var_os("PLANET_ONE_PERSONAGGI").is_some() {
        app.add_systems(Update, probe_characters);
    }
    if std::env::var_os("PLANET_ONE_CONTA_MESH").is_some() {
        app.add_systems(Last, count_meshes);
    }
    if std::env::var_os("PLANET_ONE_CONTA_MOSSI").is_some() {
        app.add_systems(
            PostUpdate,
            count_moved.before(bevy::transform::TransformSystems::Propagate),
        );
    }
    if let Some(render) = app.get_sub_app_mut(RenderApp) {
        render
            .insert_resource(probe)
            .add_systems(Render, probe_render.in_set(RenderSystems::Cleanup));
    }
}
