//! Furtività e percezione sensoriale realistica dei PNG (ADR 0066):
//! barra `Nascosto → Sospetto → Visto`, indicatore di luce/ombra e karma.
//!
//! Ogni nemico, guardia e abitante sveglio percepisce il giocatore combinando vista e udito:
//! - **Settore visivo anatomico (`ViewSector`)**:
//!   - **Davanti (`Front`, 0°..55°)**: visione centrale foveale a portata piena e riconoscimento rapido;
//!   - **Di fianco (`Side`, 55°..105°)**: visione periferica a portata ridotta, molto sensibile al
//!     movimento rapido ma debole contro una sagoma immobile o accovacciata nell'ombra;
//!   - **Dietro (`Behind`, > 105°)**: angolo cieco visivo totale (`vista = 0`), dove conta solo l'udito
//!     o lo sfioramento ravvicinato.
//! - **Luce, buio, ombre proiettate e meteo**: notte profonda fino a `0,06`, chiarore lunare, ombra
//!   di edifici/scogliere col sole, caduta quadratica reale con occlusione dei muri per torce,
//!   lampioni e falò, sfera magica/lanterna impugnata come faro nel buio, nebbia/pioggia e
//!   mimetismo nell'erba alta da accovacciati o sdraiati.
//! - **Postura e vicinanza**: in piedi (`1,0`), accovacciati (`C`, profilo e portata ridotti, passi
//!   felpati), sdraiati (`X`, quasi invisibili nel buio o nell'erba e totalmente silenziosi), con
//!   impennata percettiva a distanza intima davanti al volto del PNG.
//! - **Livello, grado continuo di Furtività (1..100), ranghi talento, Agilità e armatura**:
//!   ogni livello del personaggio e ogni grado di `Furtività` riducono progressivamente distanza e
//!   velocità di avvistamento e rumore dei passi, mentre un'armatura pesante aumenta leggermente
//!   visibilità e rumore.

use crate::entities::{Enemy, Npc};
use crate::player::Player;
use crate::stance::Stance;
use one_engine::physics::prelude::*;
use one_engine::prelude::*;
use one_engine::ui::egui;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU8, Ordering};

/// Portata visiva base (m) di un osservatore di fronte, in pieno giorno, contro chi sta in piedi.
const SIGHT: f32 = 23.0;
/// Coseno del cono frontale pieno (~55°, `cos 55° ≈ 0,57`) e limite periferico laterale (~105°, `cos 105° ≈ -0,26`).
const CONE_FULL: f32 = 0.57;
const CONE_SIDE: f32 = -0.26;
/// Velocità base di salita della consapevolezza (al secondo) e di discesa fuori vista.
const RISE: f32 = 1.45;
const FALL: f32 = 0.22;
/// Portata uditiva della corsa e del passo in piedi alle spalle (m).
const HEAR_RUN: f32 = 8.6;
const HEAR_WALK: f32 = 2.9;
const HEAR_CROUCH: f32 = 1.35;
/// Soglia di pieno avvistamento («Visto»).
const SEEN: f32 = 0.98;

/// Livello di luce corrente sul giocatore (`0..=100`), letto dall'HUD per la gemma ombra/luce.
static CURRENT_LIGHT_PCT: AtomicU8 = AtomicU8::new(100);

/// Luce attuale sul giocatore in `0.0..=1.0` (per l'indicatore d'ombra sulla barra HUD).
pub fn current_light() -> f32 {
    f32::from(CURRENT_LIGHT_PCT.load(Ordering::Relaxed)) / 100.0
}

/// Settore angolare rispetto allo sguardo del PNG: davanti, di fianco o alle spalle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ViewSector {
    /// Davanti (`0°..55°`): visione centrale nitida a piena portata.
    Front,
    /// Di fianco (`55°..105°`): visione periferica più corta, sensibile soprattutto al movimento.
    Side,
    /// Dietro (`> 105°`): fuori dal campo visivo umano; percepibile solo tramite udito/contatto.
    Behind,
}

impl ViewSector {
    pub fn from_cone(cone: f32) -> Self {
        if cone >= CONE_FULL {
            Self::Front
        } else if cone >= CONE_SIDE {
            Self::Side
        } else {
            Self::Behind
        }
    }
}

/// Profilo di maestria furtiva del personaggio (livello, grado abilità, talenti, Agilità, armatura).
#[derive(Clone, Copy, Debug)]
pub struct StealthProfile {
    /// Livello globale del personaggio (`1..`).
    pub level: u32,
    /// Grado continuo dell'abilità `Furtività` (`1..=100`).
    pub stealth_grade: u8,
    /// Ranghi talento `Figlio della Bruma` + bonus reliquie (es. `Mantello del Navigatore`).
    pub stealth_rank: f32,
    /// Statistica `Agilità` (`1..=20`, neutro `10`).
    pub agility: u8,
    /// Indossa un'armatura che appesantisce sagoma e passi?
    pub wearing_armor: bool,
}

impl Default for StealthProfile {
    fn default() -> Self {
        Self {
            level: 1,
            stealth_grade: 1,
            stealth_rank: 0.0,
            agility: 10,
            wearing_armor: false,
        }
    }
}

impl StealthProfile {
    /// Firma visiva/acustica complessiva (`0,24..1,22`): scende col livello, col grado di Furtività,
    /// coi talenti e con l'Agilità; sale lievemente con un'armatura indosso.
    pub fn signature(self) -> f32 {
        let lvl = 0.015 * (self.level.saturating_sub(1) as f32).min(20.0);
        let grade = 0.36 * (f32::from(self.stealth_grade.saturating_sub(1)) / 99.0).clamp(0.0, 1.0);
        let perks = 0.065 * self.stealth_rank.max(0.0);
        let agi = 0.016 * (f32::from(self.agility) - 10.0);
        let armor = if self.wearing_armor { 0.12 } else { 0.0 };
        (1.0 - lvl - grade - perks - agi + armor).clamp(0.24, 1.22)
    }
}

/// Condizioni ambientali locali attorno al giocatore (luce, meteo, vegetazione).
#[derive(Clone, Copy, Debug)]
pub struct PerceptionEnv {
    /// Illuminazione effettiva sul giocatore (`0,06` buio pesto .. `1,0` pieno sole/torcia addosso).
    pub light: f32,
    /// Il giocatore sta emettendo luce propria (Sfera di luce o Lanterna accesa di notte)?
    pub own_light: bool,
    /// Nebbia atmosferica (`0..1`): accorcia la portata visiva.
    pub fog: f32,
    /// Pioggia (`0..1`): riduce la visibilità lontana e copre il rumore dei passi.
    pub rain: f32,
    /// Sul prato/sottobosco (`Surface::Grass`): mimetizza chi si accovaccia o si sdraia nell'erba.
    pub in_grass: bool,
}

impl Default for PerceptionEnv {
    fn default() -> Self {
        Self {
            light: 1.0,
            own_light: false,
            fog: 0.0,
            rain: 0.0,
            in_grass: false,
        }
    }
}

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

/// Calcolo completo e realistico della velocità di percezione (al secondo) di un osservatore.
#[allow(clippy::too_many_arguments)]
pub fn perception_rate(
    cone: f32,
    dist: f32,
    visible: bool,
    env: PerceptionEnv,
    stance: Stance,
    speed: f32,
    profile: StealthProfile,
) -> f32 {
    let sig = profile.signature();
    let sector = ViewSector::from_cone(cone);

    // 1. Acuità angolare e portata per settore (Davanti vs Di fianco vs Dietro).
    let (view_acuity, sector_reach) = match sector {
        ViewSector::Front => {
            let focus = smooth(CONE_FULL, 0.96, cone);
            (0.80 + 0.20 * focus, 0.88 + 0.12 * focus)
        }
        ViewSector::Side => {
            let side_t = smooth(CONE_SIDE, CONE_FULL, cone);
            // La coda dell'occhio nota molto il movimento rapido, pochissimo chi resta immobile!
            let periph_motion = 0.34 + 0.66 * smooth(0.15, 4.8, speed);
            ((0.10 + 0.52 * side_t) * periph_motion, 0.45 + 0.37 * side_t)
        }
        ViewSector::Behind => (0.0, 0.0),
    };

    // 2. Profilo di postura + mimetismo nell'erba da accovacciati o sdraiati.
    let grass_camo = if env.in_grass {
        match stance {
            Stance::Standing => 1.0,
            Stance::Crouch => 0.80,
            Stance::Prone => 0.60,
        }
    } else {
        1.0
    };
    let stance_reach = match stance {
        Stance::Standing => 1.0,
        Stance::Crouch => 0.68,
        Stance::Prone => 0.42,
    };
    let stance_vis = stance.visibility() * grass_camo;

    // 3. Luce, buio e meteo: nel buio profondo (`light ~ 0,07`) portata e velocità crollano davvero;
    // chi porta una sfera magica o lanterna nel buio diventa invece ben visibile da lontano.
    let light = env.light.clamp(0.05, 1.0);
    let beacon_boost = if env.own_light { 1.25 } else { 1.0 };
    let weather_vis = (1.0 - 0.48 * env.fog - 0.22 * env.rain).clamp(0.35, 1.0);
    let light_reach = 0.24 + 0.76 * light.sqrt();
    let mastery_reach = 0.64 + 0.36 * sig;
    let reach = (SIGHT
        * sector_reach
        * light_reach
        * stance_reach
        * weather_vis
        * mastery_reach
        * beacon_boost)
        .max(1.35);

    // 4. Vicinanza al PNG: curva continua con forte impennata a distanza ravvicinata (< 6,8 m).
    let seen = if visible && view_acuity > 0.0 && dist < reach {
        let near = smooth(reach, 1.4, dist);
        let close_surge = 1.0 + 1.55 * smooth(6.8, 1.4, dist) * view_acuity;
        let motion = if speed < 0.25 {
            0.66
        } else if speed < 5.2 {
            1.0 + 0.15 * smooth(1.5, 5.2, speed)
        } else {
            1.65
        };
        let light_exp = match stance {
            Stance::Standing => 0.56,
            Stance::Crouch => 0.82,
            Stance::Prone => 1.08,
        };
        let light_vis = (0.05 + 0.95 * light.powf(light_exp)) * beacon_boost;
        RISE * 1.04 * view_acuity * near * close_surge * light_vis * stance_vis * motion * sig
    } else {
        0.0
    };

    // 5. Percezione uditiva e di prossimità alle spalle / dietro ostacoli:
    // - correre in piedi si sente da ~8,6 m;
    // - camminare in piedi si sente solo invadendo lo spazio personale (< ~2,9 m, quindi a 8 m
    //   nei pedinamenti è 100% silenzioso!);
    // - muoversi accovacciati fruscia solo sfiorando il PNG (< ~1,3 m, azzerato ad alta Furtività);
    // - strisciare sdraiati o restare immobili è totalmente silenzioso.
    let rain_muffle = 1.0 - 0.45 * env.rain;
    let noise_sig = (sig * rain_muffle).clamp(0.20, 1.30);
    let heard = match stance {
        Stance::Standing if speed >= 5.2 => {
            let r = HEAR_RUN * (0.65 + 0.35 * noise_sig);
            1.02 * smooth(r, 1.3, dist) * noise_sig
        }
        Stance::Standing if speed >= 1.7 => {
            let r = HEAR_WALK * (0.55 + 0.45 * noise_sig);
            0.48 * smooth(r, 0.85, dist) * noise_sig
        }
        Stance::Crouch if speed >= 0.35 && noise_sig > 0.55 => {
            let r = HEAR_CROUCH * noise_sig;
            0.22 * smooth(r, 0.45, dist) * noise_sig
        }
        _ => 0.0,
    };

    seen + heard
}

/// Funzione compatibile a 7 argomenti per i test: delega al modello percettivo completo [`perception_rate`].
#[cfg(test)]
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
    perception_rate(
        cone,
        dist,
        visible,
        PerceptionEnv {
            light,
            ..PerceptionEnv::default()
        },
        stance,
        speed,
        StealthProfile {
            stealth_rank,
            ..StealthProfile::default()
        },
    )
}

/// Luce sul giocatore da cielo/luna (`day` in `0..1`, `moon` in `0..1`), contributo continuo delle
/// lampade/torce vicine (`lamp_irr`) e luce propria impugnata (`own_light`).
pub fn light_level_continuous(day: f32, moon: f32, lamp_irr: f32, own_light: bool) -> f32 {
    let sky_base = 0.06 + 0.09 * moon.clamp(0.0, 1.0) + 0.85 * day.clamp(0.0, 1.0);
    let own = if own_light { 0.58 } else { 0.0 };
    (sky_base + lamp_irr.clamp(0.0, 0.82) + own).clamp(0.06, 1.0)
}

#[cfg(test)]
fn light_level(day: f32, lamps_near: usize, own_light: bool) -> f32 {
    light_level_continuous(day, 0.35, (lamps_near as f32 * 0.32).min(0.75), own_light)
}

/// Sistema: aggiorna la consapevolezza di chi può vedere o sentire il giocatore.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn observe(
    time: Res<Time>,
    clock: Res<crate::daynight::GameClock>,
    weather: Res<crate::weather::WeatherState>,
    cheats: Res<crate::shell::Cheats>,
    magic: Res<crate::magic::Magic>,
    character: Res<crate::character::Character>,
    progress: Res<crate::skills::Progress>,
    field: Option<Res<crate::terrain::TerrainField>>,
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

    let sun_v = crate::daynight::sun_dir(clock.day_fraction().floor(), clock.hour);
    let elev = sun_v.y;
    let mut day = smooth(-0.10, 0.26, elev) * (1.0 - 0.25 * weather.cloud);
    // Di giorno con sole diretto: se il giocatore si ripara nell'ombra portata di un edificio,
    // di un muro o di una parete rocciosa, l'illuminazione sul corpo cala sensibilmente!
    if day > 0.28
        && elev > 0.08
        && weather.cloud < 0.72
        && let Ok(sdir) = Dir3::new(sun_v)
        && spatial
            .cast_ray(
                head,
                sdir,
                16.0,
                true,
                &SpatialQueryFilter::from_excluded_entities([me]),
            )
            .is_some()
    {
        day *= 0.64;
    }
    let moon = smooth(-0.04, 0.34, -elev) * (1.0 - 0.78 * weather.cloud.max(weather.fog));

    // Illuminazione puntiforme fisica con caduta quadratica e verifica d'occlusione dei muri:
    // una lampada accesa dentro una casa non illumina chi striscia fuori nel buio dietro il muro!
    let mut lamp_irr = 0.0f32;
    let night = day < 0.32;
    let own = magic.light > 0.0 || (equip.lantern && night);
    for (lg, pl) in &lights {
        if pl.intensity <= 1500.0 || pl.range <= 0.5 {
            continue;
        }
        let lp = lg.translation();
        let d = lp.distance(head);
        if d >= pl.range || d >= 14.0 {
            continue;
        }
        // Ignora la propria sfera/lanterna (già contata in `own`).
        if own && d < 1.8 && pl.intensity >= 75_000.0 {
            continue;
        }
        let ratio = (d / pl.range.max(1.0)).clamp(0.0, 1.0);
        let falloff = (1.0 - ratio * ratio).powi(2) / (1.0 + d * d * 0.14);
        let contrib = (pl.intensity / 62_000.0) * falloff;
        if contrib < 0.025 {
            continue;
        }
        let blocked = Dir3::new(lp - head).is_ok_and(|dir| {
            d > 0.6
                && spatial
                    .cast_ray(
                        head,
                        dir,
                        d - 0.25,
                        true,
                        &SpatialQueryFilter::from_excluded_entities([me]),
                    )
                    .is_some()
        });
        if !blocked {
            lamp_irr += contrib;
        }
    }

    let light = light_level_continuous(day, moon, lamp_irr, own);
    awareness.light = light;
    CURRENT_LIGHT_PCT.store(
        (light * 100.0).round().clamp(0.0, 100.0) as u8,
        Ordering::Relaxed,
    );

    let in_grass = field
        .as_deref()
        .is_some_and(|f| f.surface_at(p.x, p.z) == crate::terrain::Surface::Grass);

    let env = PerceptionEnv {
        light,
        own_light: own,
        fog: weather.fog,
        rain: weather.rain,
        in_grass,
    };

    // Profilo completo: livello del personaggio, grado 1..100 di Furtività, ranghi talento +
    // Mantello del Navigatore (QS-11), Agilità e peso dell'armatura.
    let rank = crate::skills::rank(crate::skills::Skill::Stealth)
        + crate::inventory::gear_perk(&inventory, crate::inventory::Relic::NavigatorCloak);
    let profile = StealthProfile {
        level: progress.level,
        stealth_grade: progress.grade(crate::skills::Skill::Stealth),
        stealth_rank: rank,
        agility: character.stats.get(crate::character::Stat::Agility),
        wearing_armor: equip.armor.is_some(),
    };
    let sig = profile.signature();
    // Chi è più abile e nascosto nel buio fa perdere più in fretta le proprie tracce.
    let fall_speed = FALL * (1.0 + 0.50 * (1.0 - light) + 0.45 * (1.0 - sig).max(0.0));

    let mut seen: HashMap<Entity, f32> = HashMap::new();
    let mut near_watcher = false;
    for (e, g, mind) in &observers {
        let at = g.translation();
        let dist = at.distance(p);
        if dist > SIGHT * 1.35 {
            continue;
        }
        // Chi dorme non vede (`Npc` a letto, corpo disteso).
        // Invisibili (shell): nessuno vede, da subito.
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
        let to_flat = (head - eye).with_y(0.0).normalize_or_zero();
        let fwd_flat = g.forward().with_y(0.0).normalize_or_zero();
        let cone = fwd_flat.dot(to_flat);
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
        let rate = perception_rate(cone, dist, visible, env, stance, speed, profile);
        let next = if rate > 0.0 {
            (before + rate * dt).min(1.0)
        } else {
            (before - fall_speed * dt).max(0.0)
        };
        if dist < 16.0 {
            near_watcher = true;
        }
        if next > 0.0 {
            seen.insert(e, next);
        }
    }
    awareness.max = seen.values().copied().fold(0.0, f32::max);
    awareness.by = seen;
    // Muoversi nascosti vicino a chi guarda (o sgattaiolare nel buio) allena la Furtività (ADR 0038).
    if near_watcher
        && awareness.max < 0.5
        && (stance != Stance::Standing || light < 0.25)
        && speed > 0.25
    {
        crate::skills::train(crate::skills::Skill::Stealth, dt * 0.40);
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
        // A 8 m alle spalle camminando normalmente non ti si vede né ti si sente (pedinamento!).
        let behind = rise_rate(-0.9, 8.0, true, 1.0, Stance::Standing, 2.0, 0.0);
        assert!(night < day * 0.25, "notte {night} giorno {day}");
        assert!(prone < day * 0.25, "sdraiati {prone} giorno {day}");
        assert_eq!(behind, 0.0);
        // Dietro un muro a 5 m non si vede né si sente il passo lento, ma correndo vicino ti si sente.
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
    fn front_side_behind_level_and_proximity_diversify_perception() {
        let env_day = PerceptionEnv::default();
        let env_dark = PerceptionEnv {
            light: 0.07,
            in_grass: true,
            ..PerceptionEnv::default()
        };
        let novice = StealthProfile::default();
        let veteran = StealthProfile {
            level: 14,
            stealth_grade: 75,
            stealth_rank: 3.0,
            agility: 16,
            wearing_armor: false,
        };

        // 1. Davanti > Di fianco > Dietro (fermi a 6 m).
        let front = perception_rate(1.0, 6.0, true, env_day, Stance::Standing, 0.0, novice);
        let side = perception_rate(0.05, 6.0, true, env_day, Stance::Standing, 0.0, novice);
        let back = perception_rate(-0.85, 6.0, true, env_day, Stance::Standing, 0.0, novice);
        assert!(front > side * 3.0, "davanti {front} vs fianco {side}");
        assert_eq!(back, 0.0);

        // 2. Di fianco la visione periferica nota molto più chi corre rispetto a chi resta immobile.
        let side_moving = perception_rate(0.05, 6.0, true, env_day, Stance::Standing, 5.5, novice);
        assert!(
            side_moving > side * 2.5,
            "fianco in corsa {side_moving} vs fermo {side}"
        );

        // 3. Vicinanza al PNG: a 2 m davanti si viene notati molto più rapidamente che a 10 m;
        //    e a 5 m davanti al crepuscolo (Agnese alle 18:10) bastano < 2 s per essere visti!
        let close_2m = perception_rate(1.0, 2.0, true, env_day, Stance::Standing, 1.5, novice);
        let mid_10m = perception_rate(1.0, 10.0, true, env_day, Stance::Standing, 1.5, novice);
        assert!(close_2m > mid_10m * 3.0, "2m {close_2m} vs 10m {mid_10m}");
        let dusk_agnese = perception_rate(
            1.0,
            5.0,
            true,
            PerceptionEnv {
                light: 0.30,
                ..PerceptionEnv::default()
            },
            Stance::Standing,
            0.0,
            novice,
        );
        assert!(
            dusk_agnese * 1.9 >= SEEN,
            "crepuscolo a 5 m davanti: {dusk_agnese}/s deve riempire la barra in < 2 s"
        );

        // 4. Livello + grado Furtività + Agilità riducono drasticamente la percezione, mentre
        //    sdraiati nell'erba al buio si è quasi invisibili anche a 5 m davanti al PNG!
        let vet_front = perception_rate(1.0, 6.0, true, env_day, Stance::Standing, 0.0, veteran);
        assert!(
            vet_front < front * 0.48,
            "veterano {vet_front} vs novizio {front}"
        );
        let prone_dark = perception_rate(1.0, 5.0, true, env_dark, Stance::Prone, 0.2, veteran);
        assert!(
            prone_dark < 0.02,
            "sdraiato nell'erba al buio da veterano deve essere quasi invisibile: {prone_dark}"
        );

        // 5. Alle spalle a 1,6 m: camminando in piedi un novizio fa rumore, accovacciato un veterano è muto!
        let walk_behind_close =
            perception_rate(-0.9, 1.6, false, env_dark, Stance::Standing, 2.5, novice);
        let sneak_behind_close =
            perception_rate(-0.9, 1.2, false, env_dark, Stance::Crouch, 1.5, veteran);
        assert!(
            walk_behind_close > 0.15,
            "passo alle spalle {walk_behind_close}"
        );
        assert_eq!(sneak_behind_close, 0.0);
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
