//! Misure delle prestazioni per la riga `[PERF]` del log (una al minuto, anche giocando).
//!
//! Su OneEngine non esiste duplicazione `MainWorld -> RenderWorld`: il renderer `wgpu` disegna
//! direttamente dai buffer GPU persistenti ed espone `RenderFrameStats` (viste attive, cascate CSM,
//! draw call istanziate ed entità scartate dal frustum culling).

use one_engine::prelude::*;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    Wait,
    Travel,
    Map,
    Graphics,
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

pub fn event(kind: Event, detail: &str) {
    let i = Event::ALL.iter().position(|k| *k == kind).unwrap_or(0);
    let n = EVENTS[i].fetch_add(1, Ordering::Relaxed) + 1;
    info!("[EVENTO] {} n. {n}: {detail}", kind.label());
}

pub fn events_summary() -> String {
    Event::ALL
        .iter()
        .enumerate()
        .map(|(i, k)| format!("{} {}", k.label(), EVENTS[i].load(Ordering::Relaxed)))
        .collect::<Vec<_>>()
        .join(", ")
}

const HISTORY_TAGS: [&str; 4] = ["[PERF]", "[EVENTO]", "[DIAGNOSI]", "[GRAFICA]"];
const HISTORY_KEEP: usize = 4000;
static HISTORY: Mutex<Vec<String>> = Mutex::new(Vec::new());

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

pub fn history() -> Vec<String> {
    HISTORY.lock().map(|h| h.clone()).unwrap_or_default()
}

#[derive(Resource, Clone, Default)]
pub struct RenderProbe(Arc<RenderCounters>);

#[derive(Default)]
pub struct RenderCounters {
    draw_calls: AtomicU32,
    frames: AtomicU64,
    views: AtomicU32,
    views_max: AtomicU32,
}

#[derive(Resource, Default)]
pub struct FrameWindow {
    frames: u32,
    sum: f64,
    max: f64,
}

#[derive(Default)]
pub struct PerfMarks {
    main_tick: u32,
}

pub struct Sample {
    pub frames: u32,
    pub ms_avg: f64,
    pub ms_max: f64,
    pub main_ticks_per_frame: f64,
    pub render_ticks_per_frame: f64,
    pub views: u32,
    pub views_max: u32,
}

fn count_frames(
    time: Res<Time<Real>>,
    mut w: ResMut<FrameWindow>,
    probe: Res<RenderProbe>,
    stats: Option<Res<RenderFrameStats>>,
) {
    let ms = time.delta_secs_f64() * 1000.0;
    w.frames += 1;
    w.sum += ms;
    w.max = w.max.max(ms);
    if let Some(st) = stats {
        let c = &probe.0;
        c.frames.fetch_add(1, Ordering::Relaxed);
        c.draw_calls.store(st.draw_calls, Ordering::Relaxed);
        c.views.store(st.active_views, Ordering::Relaxed);
        c.views_max.fetch_max(st.active_views, Ordering::Relaxed);
    }
}

pub fn take_sample(world: &mut World, marks: &mut PerfMarks) -> Sample {
    let main_tick = world.change_tick();
    let window = std::mem::take(&mut *world.resource_mut::<FrameWindow>());
    let probe = world.resource::<RenderProbe>().0.clone();
    let views_max = probe.views_max.swap(0, Ordering::Relaxed);
    let frames = window.frames.max(1);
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
        render_ticks_per_frame: f64::from(probe.draw_calls.load(Ordering::Relaxed)),
        views: probe.views.load(Ordering::Relaxed),
        views_max,
    };
    *marks = PerfMarks { main_tick };
    sample
}

#[allow(clippy::type_complexity)]
fn probe_characters(
    mut commands: Commands,
    mut skinned: Query<(Entity, &mut Visibility), (With<SkinnedMesh>, Without<NotShadowCaster>)>,
) {
    let mode = std::env::var("PLANET_ONE_PERSONAGGI").unwrap_or_default();
    for (e, mut vis) in &mut skinned {
        commands.entity(e).insert(NotShadowCaster);
        if mode == "nascosti" {
            *vis = Visibility::Hidden;
        }
    }
}

pub fn plugin(app: &mut App) {
    app.init_resource::<RenderProbe>()
        .init_resource::<FrameWindow>()
        .add_systems(Last, count_frames);
    if std::env::var_os("PLANET_ONE_PERSONAGGI").is_some() {
        app.add_systems(Update, probe_characters);
    }
}
