//! Furtività (ADR 0066): la barra Nascosto → Sospetto → Visto e l'indicatore del karma.
//!
//! Ogni nemico, guardia e abitante sveglio ha una consapevolezza del giocatore da 0 a 1. Sale se il
//! giocatore è nel suo campo visivo (±60° pieno, di lato meno, alle spalle niente) e nulla di solido
//! sta in mezzo; più in fretta se è vicino, illuminato, in piedi e se corre. Correndo lo si sente
//! anche alle spalle. Quando nessuno vede, scende. L'abilità Furtività la fa salire più piano.
//!
//! - I nemici inseguono quando la loro arriva a 1 (`combat::enemy_ai`); il colpo alle spalle su chi
//!   non ti ha ancora visto fa il doppio.
//! - Borseggio, scasso e prelievo riescono più spesso se nessuno sta guardando; una guardia che ti
//!   ha visto (≥ 0,5) durante un furto fa la multa (`thievery`).
//! - Il pedinamento è scoperto quando chi segui arriva a 1 (`tailing`).

use crate::entities::{Enemy, Npc};
use crate::player::Player;
use crate::stance::Stance;
use one_engine::physics::prelude::*;
use one_engine::prelude::*;
use one_engine::ui::egui;
use std::collections::HashMap;

/// Quanto vede un osservatore (m) se si è in piedi, alla luce del giorno.
const SIGHT: f32 = 22.0;
/// Coseno della metà del campo visivo pieno (60°) e del limite laterale.
const CONE_FULL: f32 = 0.5;
const CONE_SIDE: f32 = -0.1;
/// Velocità di salita a pieno (al secondo) e di discesa quando non si vede.
const RISE: f32 = 1.4;
const FALL: f32 = 0.22;
/// Da quanto vicino si sente correre (m).
const HEAR_RUN: f32 = 8.0;
/// Da qui si è «visti» (la barra piena, con un filo di tolleranza per la discesa di un fotogramma).
const SEEN: f32 = 0.98;

/// Consapevolezza di ogni osservatore e la più alta.
#[derive(Resource, Default, Debug)]
pub struct Awareness {
    by: HashMap<Entity, f32>,
    /// La più alta di tutte (quella della barra).
    pub max: f32,
    /// Luce sul giocatore (0 buio, 1 pieno giorno).
    pub light: f32,
}

impl Awareness {
    /// Quanto `who` si è accorto del giocatore.
    pub fn of(&self, who: Entity) -> f32 {
        self.by.get(&who).copied().unwrap_or(0.0)
    }

    /// La più alta fra tutti tranne `skip`.
    pub fn max_except(&self, skip: Entity) -> f32 {
        self.by
            .iter()
            .filter(|(e, _)| **e != skip)
            .map(|(_, v)| *v)
            .fold(0.0, f32::max)
    }

    /// `who` ora sa dov'è il giocatore (colpito, derubato davanti ai suoi occhi).
    pub fn alert(&mut self, who: Entity) {
        self.by.insert(who, 1.0);
        self.max = 1.0;
    }

    /// Qualcuno ti ha appena visto del tutto?
    pub fn seen_by(&self, who: Entity) -> bool {
        self.of(who) >= SEEN
    }
}

fn smooth(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Quanto sale in un secondo la consapevolezza di chi guarda: `cone` è il coseno fra dove guarda e
/// la direzione del giocatore, `dist` la distanza, `visible` se nulla sta in mezzo.
#[allow(clippy::too_many_arguments)]
pub fn rise_rate(
    cone: f32,
    dist: f32,
    visible: bool,
    light: f32,
    stance: Stance,
    speed: f32,
    stealth_rank: f32,
) -> f32 {
    let view = if cone >= CONE_FULL {
        1.0
    } else if cone >= CONE_SIDE {
        0.35
    } else {
        0.0
    };
    let reach = SIGHT * (0.45 + 0.55 * light) * (0.5 + 0.5 * stance.visibility());
    let near = smooth(reach, 2.0, dist);
    let motion = if speed < 0.3 {
        0.6
    } else if speed < 5.5 {
        1.0
    } else {
        1.6
    };
    let skill = (1.0 - 0.07 * stealth_rank).max(0.5);
    let seen = if visible {
        RISE * view * near * light.max(0.2) * stance.visibility() * motion * skill
    } else {
        0.0
    };
    // Correndo in piedi ti si sente anche alle spalle, e dietro un muro.
    let heard = if speed >= 5.5 && stance == Stance::Standing {
        0.9 * smooth(HEAR_RUN, 1.5, dist)
    } else {
        0.0
    };
    seen + heard * skill
}

/// Luce sul giocatore: il giorno, più lume magico, lanterna e lampade accese vicine.
fn light_level(day: f32, lamps_near: usize, own_light: bool) -> f32 {
    let lamps = (lamps_near as f32 * 0.35).min(0.7);
    (0.18 + 0.82 * day + lamps + if own_light { 0.45 } else { 0.0 }).clamp(0.18, 1.0)
}

/// Sistema: aggiorna la consapevolezza di chi può vedere il giocatore.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn observe(
    time: Res<Time>,
    clock: Res<crate::daynight::GameClock>,
    cheats: Res<crate::shell::Cheats>,
    magic: Res<crate::magic::Magic>,
    (equip, inventory): (
        Res<crate::inventory::Equipment>,
        Res<crate::inventory::Inventory>,
    ),
    spatial: SpatialQuery,
    mut awareness: ResMut<Awareness>,
    players: Query<
        (
            Entity,
            &GlobalTransform,
            &one_engine::physics::prelude::LinearVelocity,
        ),
        With<Player>,
    >,
    observers: Query<
        (
            Entity,
            &GlobalTransform,
            Option<&crate::entities::EnemyMind>,
        ),
        (
            Or<(With<Enemy>, With<Npc>)>,
            Without<crate::companions::Companion>,
            Without<Player>,
        ),
    >,
    npcs: Query<&Npc>,
    lights: Query<(&GlobalTransform, &PointLight)>,
) {
    let Ok((me, player, velocity)) = players.single() else {
        return;
    };
    let dt = time.delta_secs();
    let p = player.translation();
    let stance = crate::stance::current();
    let head = p + Vec3::Y * (0.7 - 0.8 * stance.eye_drop());
    let speed = Vec2::new(velocity.x, velocity.z).length();
    let elev = crate::daynight::sun_dir(clock.day_fraction().floor(), clock.hour).y;
    let day = smooth(-0.08, 0.25, elev);
    let lamps = lights
        .iter()
        .filter(|(g, l)| l.intensity > 2000.0 && g.translation().distance(p) < 7.0)
        .count();
    let night = day < 0.3;
    let own = magic.light > 0.0 || (equip.lantern && night);
    let light = light_level(day, lamps, own);
    awareness.light = light;
    // Il Mantello del Navigatore (QS-11) vale qualche rango di Furtività in più.
    let rank = crate::skills::rank(crate::skills::Skill::Stealth)
        + crate::inventory::gear_perk(&inventory, crate::inventory::Relic::NavigatorCloak);
    let mut seen: HashMap<Entity, f32> = HashMap::new();
    let mut near_watcher = false;
    for (e, g, mind) in &observers {
        let at = g.translation();
        let dist = at.distance(p);
        if dist > SIGHT * 1.3 {
            continue;
        }
        // Chi dorme non vede (`Npc` a letto, corpo disteso).
        // Invisibili (shell): nessuno vede, da subito; prima la barra calava piano e chi ti aveva
        // già notato vedeva ancora il furto qualche secondo dopo `invisibile on`.
        if cheats.invisible
            || g.up().y < 0.5
            || npcs
                .get(e)
                .is_ok_and(|n| n.mode == crate::entities::NpcMode::Asleep)
        {
            continue;
        }
        let before = awareness.of(e);
        // Chi ti insegue già ti ha visto del tutto.
        if mind.is_some_and(|m| m.chase) {
            seen.insert(e, 1.0);
            continue;
        }
        let eye = at + Vec3::Y * 1.5;
        let to = (head - eye).normalize_or_zero();
        let cone = g.forward().dot(to.with_y(0.0).normalize_or_zero());
        let visible = cone >= CONE_SIDE
            && Dir3::new(head - eye).is_ok_and(|dir| {
                spatial
                    .cast_ray(
                        eye,
                        dir,
                        (head - eye).length(),
                        true,
                        &SpatialQueryFilter::from_excluded_entities([me, e]),
                    )
                    .is_none()
            });
        let rate = rise_rate(cone, dist, visible, light, stance, speed, rank);
        let next = if rate > 0.0 {
            (before + rate * dt).min(1.0)
        } else {
            (before - FALL * dt).max(0.0)
        };
        if dist < 15.0 {
            near_watcher = true;
        }
        if next > 0.0 {
            seen.insert(e, next);
        }
    }
    awareness.max = seen.values().copied().fold(0.0, f32::max);
    awareness.by = seen;
    // Muoversi nascosti vicino a chi guarda allena la Furtività (ADR 0038).
    if near_watcher && awareness.max < 0.5 && stance != Stance::Standing && speed > 0.3 {
        crate::skills::train(crate::skills::Skill::Stealth, dt * 0.35);
    }
}

/// Testo e colore della barra secondo il valore.
pub fn status(value: f32) -> (&'static str, egui::Color32) {
    let grey = egui::Color32::from_rgb(150, 158, 170);
    let yellow = egui::Color32::from_rgb(232, 196, 70);
    let red = egui::Color32::from_rgb(214, 64, 52);
    if value >= SEEN {
        ("Visto", red)
    } else if value >= 0.35 {
        ("Sospetto", lerp_color(yellow, red, (value - 0.35) / 0.65))
    } else {
        ("Nascosto", lerp_color(grey, yellow, value / 0.35))
    }
}

fn lerp_color(a: egui::Color32, b: egui::Color32, t: f32) -> egui::Color32 {
    let t = t.clamp(0.0, 1.0);
    let mix = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    egui::Color32::from_rgb(mix(a.r(), b.r()), mix(a.g(), b.g()), mix(a.b(), b.b()))
}

/// Colore e parola del karma: azzurro se buono, grigio chiaro se neutro, rosso se cattivo.
pub fn karma_look(karma: i32) -> (&'static str, egui::Color32) {
    let grey = egui::Color32::from_rgb(205, 210, 218);
    let blue = egui::Color32::from_rgb(96, 186, 238);
    let red = egui::Color32::from_rgb(222, 72, 64);
    let k = karma as f32;
    if k >= 15.0 {
        ("Buono", lerp_color(grey, blue, (k - 5.0) / 35.0))
    } else if k <= -15.0 {
        ("Cattivo", lerp_color(grey, red, (-k - 5.0) / 35.0))
    } else {
        (
            "Neutro",
            lerp_color(grey, if k >= 0.0 { blue } else { red }, k.abs() / 40.0),
        )
    }
}

/// La barra va mostrata? Accovacciati, sdraiati o se qualcuno ti sta notando.
pub fn bar_visible(max: f32) -> bool {
    crate::stance::current() != Stance::Standing || max > 0.02
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Awareness>().add_systems(
        Update,
        observe
            .before(crate::combat::enemy_ai)
            .run_if(in_state(crate::AppState::Playing)),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn darkness_lying_down_and_the_back_hide_you() {
        let day = rise_rate(1.0, 8.0, true, 1.0, Stance::Standing, 2.0, 0.0);
        let night = rise_rate(
            1.0,
            8.0,
            true,
            light_level(0.0, 0, false),
            Stance::Standing,
            2.0,
            0.0,
        );
        let prone = rise_rate(1.0, 8.0, true, 1.0, Stance::Prone, 0.5, 0.0);
        let behind = rise_rate(-0.9, 8.0, true, 1.0, Stance::Standing, 2.0, 0.0);
        assert!(night < day * 0.35, "notte {night} giorno {day}");
        assert!(prone < day * 0.4, "sdraiati {prone}");
        assert_eq!(behind, 0.0);
        // Dietro un muro non si vede, ma correndo vicino ti si sente.
        assert_eq!(
            rise_rate(1.0, 5.0, false, 1.0, Stance::Standing, 2.0, 0.0),
            0.0
        );
        assert!(rise_rate(-0.9, 4.0, false, 1.0, Stance::Standing, 7.0, 0.0) > 0.3);
        // La Furtività rallenta, la lontananza annulla.
        assert!(rise_rate(1.0, 8.0, true, 1.0, Stance::Standing, 2.0, 5.0) < day);
        assert_eq!(
            rise_rate(1.0, 30.0, true, 1.0, Stance::Standing, 2.0, 0.0),
            0.0
        );
    }

    #[test]
    fn the_bar_and_the_karma_have_their_colours() {
        assert_eq!(status(0.0).0, "Nascosto");
        assert_eq!(status(0.6).0, "Sospetto");
        assert_eq!(status(1.0).0, "Visto");
        assert_eq!(karma_look(30).0, "Buono");
        assert_eq!(karma_look(0).0, "Neutro");
        assert_eq!(karma_look(-30).0, "Cattivo");
        let (_, blue) = karma_look(60);
        let (_, red) = karma_look(-60);
        assert!(blue.b() > blue.r() && red.r() > red.b());
    }
}
