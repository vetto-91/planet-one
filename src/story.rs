//! La storia scritta nei file che mette cose nel mondo (Atto I, ADR 0076): chi c'è e chi no
//! (`presenza:`/`assenza:` in `abitanti.txt`) e i nemici delle tappe (`nemici:` nelle missioni).

use crate::quests::missions::Missions;
use crate::villagers::Villager;
use one_engine::platform::collections::HashMap;
use one_engine::prelude::*;
use std::sync::atomic::{AtomicBool, Ordering};

/// La nebbia della Piana delle Brume è stata diradata (MP-A1-04, `cielo-aperto`).
static SKY_OPEN: AtomicBool = AtomicBool::new(false);
/// Dopo, la nebbia resta oltre questa distanza dal centro, lungo i crinali est e ovest.
const VEIL_EDGE: f32 = 410.0;

/// Nella Piana delle Brume, in `at` c'è ancora la nebbia perenne?
pub fn veiled(at: Vec3) -> bool {
    !SKY_OPEN.load(Ordering::Relaxed) || at.x.abs() > VEIL_EDGE
}

/// Sistema: tiene `SKY_OPEN` al passo con la storia.
fn track_sky(missions: Res<Missions>, karma: Res<crate::karma::Karma>) {
    let open = missions.unlocked("cielo-aperto") || karma.unlocks.contains("cielo-aperto");
    if SKY_OPEN.swap(open, Ordering::Relaxed) != open {
        info!(
            "[STORIA] cielo della piana {}",
            if open { "aperto" } else { "velato" }
        );
    }
}

/// Fin dove escono i nemici di una tappa, quando ci si avvicina.
const FOES_RANGE: f32 = 45.0;
/// Quanto si allontanano dal loro punto.
const FOES_SPREAD: f32 = 4.0;

/// Sistema: toglie dal mondo chi in questo punto della storia non c'è, e ce lo rimette.
pub fn story_presence(
    missions: Res<Missions>,
    karma: Res<crate::karma::Karma>,
    quest: Res<crate::quests::denaro_rubato::QuestState>,
    clock: Res<crate::daynight::GameClock>,
    weather: Res<crate::weather::WeatherState>,
    mut villagers: Query<&mut Villager>,
) {
    let flags = crate::karma::story_flags(&karma, &quest);
    let done = quest.stage == crate::quests::denaro_rubato::QuestStage::Completed;
    for mut v in &mut villagers {
        let def = v.def();
        if def.presence.is_empty() && def.absence.is_empty() {
            continue;
        }
        let here = def.present(
            |id| missions.step_if_started(id, done),
            |what| missions.unlocked(what) || flags.iter().any(|f| f == what),
        ) && def
            .presence_hours
            .is_none_or(|h| crate::island_events::in_hours(clock.hour, h))
            && def.presence_weather.is_none_or(|w| weather.shown() == w);
        if v.away() == here {
            info!(
                "[STORIA] {} {}",
                v.name(),
                if here { "arriva" } else { "se ne va" }
            );
            v.set_away(!here);
        }
    }
}

/// Oltre questa distanza dal posto della chiamata non si va a piedi: si compare lì, se il
/// giocatore non vede né chi parte né dove arriva (Vieri dalla piazza all'Arco, 300 m).
const CALL_WALK: f32 = 80.0;
const CALL_UNSEEN: f32 = 40.0;

/// Sistema: chi ha una `chiamata:` va al suo posto durante quella tappa, e poi torna alla sua
/// giornata.
pub fn story_calls(
    missions: Res<Missions>,
    players: Query<&GlobalTransform, With<crate::player::Player>>,
    mut villagers: Query<(&mut Villager, &GlobalTransform)>,
) {
    // Con le missioni spente (prove) le tappe sono ferme: niente chiamate.
    if !missions.enabled {
        return;
    }
    let player = players.single().ok().map(|p| p.translation().xz());
    for (mut v, at) in &mut villagers {
        if v.def().calls.is_empty() {
            continue;
        }
        let want = v
            .def()
            .calls
            .iter()
            .find(|(id, step, _)| missions.step_of(id) == Some(*step))
            .map(|(.., spot)| *spot);
        let mine = v
            .def()
            .calls
            .iter()
            .any(|(.., spot)| v.called() == Some(*spot));
        if let Some(spot) = want
            && v.called() != want
        {
            info!("[STORIA] {} chiamato dalla storia", v.name());
            v.call_to(want);
            let here = at.translation().xz();
            let unseen = player.is_none_or(|p| {
                p.distance(here) > CALL_UNSEEN && p.distance(spot.0) > CALL_UNSEEN * 0.6
            });
            if here.distance(spot.0) > CALL_WALK && unseen {
                // Fuori e dentro il mondo: la routine lo rimette direttamente al posto chiamato.
                v.set_away(true);
                v.set_away(false);
                info!("[STORIA] {} è già al suo posto", v.name());
            }
        } else if want.is_none() && mine {
            v.call_to(None);
        }
    }
}

/// Un nemico messo nel mondo da una tappa (`nemici:`): il nome del gruppo.
#[derive(Component)]
pub struct StoryFoe(pub String);

/// Sistema: i nemici delle tappe. Escono quando ci si avvicina; a terra tutti, si sblocca
/// `<nome>-vinti`; se la tappa passa prima (li si è aggirati), se ne vanno.
#[allow(clippy::too_many_arguments)]
pub fn step_foes(
    mut commands: Commands,
    missions: Res<Missions>,
    karma: Res<crate::karma::Karma>,
    quest: Res<crate::quests::denaro_rubato::QuestState>,
    server: Res<AssetServer>,
    field: Option<Res<crate::terrain::TerrainField>>,
    players: Query<&GlobalTransform, With<crate::player::Player>>,
    foes: Query<(Entity, &StoryFoe, &crate::combat::EnemyHealth)>,
    mut out: Local<HashMap<String, bool>>,
) {
    let (Some(field), Ok(player)) = (field, players.single()) else {
        return;
    };
    let done = quest.stage == crate::quests::denaro_rubato::QuestStage::Completed;
    let groups = missions.current_foes(crate::region::current(), done);
    // Gruppi non più in corso: chi è ancora in piedi se ne va.
    for (e, foe, _) in &foes {
        if !groups.iter().any(|(_, g)| g.name == foe.0) {
            commands.entity(e).despawn();
        }
    }
    out.retain(|name, _| groups.iter().any(|(_, g)| &g.name == name));
    for (_, g) in groups {
        let beaten = g.beaten();
        let unlocked = |u: &str| karma.unlocks.contains(u) || missions.unlocked(u);
        if unlocked(&beaten) || g.only_if.as_deref().is_some_and(|u| !unlocked(u)) {
            continue;
        }
        match out.get(&g.name).copied() {
            None if player.translation().xz().distance(g.at) <= FOES_RANGE => {
                for k in 0..g.count {
                    let a = k as f32 / g.count as f32 * std::f32::consts::TAU;
                    let from = g.at + Vec2::from_angle(a) * FOES_SPREAD * 0.5;
                    let to = g.at + Vec2::from_angle(a + 2.0) * FOES_SPREAD;
                    let start = Vec3::new(from.x, field.height_at(from.x, from.y) + 1.0, from.y);
                    let end = Vec3::new(to.x, field.height_at(to.x, to.y) + 1.0, to.y);
                    let e = crate::entities::spawn_enemy(&mut commands, &server, start, end);
                    commands
                        .entity(e)
                        .insert((StoryFoe(g.name.clone()), crate::combat::NoRespawn));
                }
                info!("[STORIA] nemici {}: {}", g.name, g.count);
                out.insert(g.name, false);
            }
            // Visti nel mondo almeno una volta, poi tutti a terra.
            Some(false) if foes.iter().any(|(_, f, _)| f.0 == g.name) => {
                out.insert(g.name, true);
            }
            Some(true)
                if foes
                    .iter()
                    .filter(|(_, f, _)| f.0 == g.name)
                    .all(|(.., hp)| hp.current <= 0.0) =>
            {
                crate::karma::flag(&beaten);
                info!("[STORIA] nemici {}: vinti", g.name);
                out.insert(g.name, true);
            }
            _ => {}
        }
    }
}

pub fn plugin(app: &mut App) {
    app.add_systems(
        Update,
        (
            story_presence.before(crate::villagers::villager_routine),
            story_calls.before(crate::villagers::villager_routine),
            step_foes,
            track_sky,
        )
            .run_if(in_state(crate::AppState::Playing)),
    );
}

#[cfg(test)]
#[test]
fn the_veil_stays_on_the_edges_once_the_sky_opens() {
    SKY_OPEN.store(false, Ordering::Relaxed);
    assert!(veiled(Vec3::new(0.0, 0.0, -250.0)));
    SKY_OPEN.store(true, Ordering::Relaxed);
    assert!(!veiled(Vec3::new(0.0, 0.0, -250.0)));
    assert!(veiled(Vec3::new(-450.0, 0.0, 100.0)));
    SKY_OPEN.store(false, Ordering::Relaxed);
}
