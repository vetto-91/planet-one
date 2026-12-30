//! Le guardie difendono il giocatore e non si lasciano aggredire (segnalazione 2026-11-28_19-44-18):
//! - un bandito che insegue il giocatore vicino a una guardia (anche dentro il paese) se la trova
//!   addosso: la guardia corre e lo colpisce finché non cade o non scappa;
//! - chi colpisce una guardia (arma, freccia, dardo) mette in allarme tutte le guardie: lo inseguono e
//!   lo colpiscono; quando gli resta poca vita lo arrestano invece di ucciderlo. Cella alla caserma,
//!   multa di metà delle monete, qualche ora che passa, poi lo rimettono in strada davanti alla
//!   caserma. Se scappa lontano dalle guardie per un po', l'allarme cessa.
//!
//! Le guardie a piedi e sveglie (`Villager::guard_on_foot`) sono quelle che corrono; quelle di ronda
//! sulle mura restano al loro posto. Il movimento è in `villagers` (`charge`).

use crate::combat::EnemyHealth;
use crate::entities::{Enemy, EnemyMind};
use crate::player::{Player, PlayerHealth};
use crate::villagers::Villager;
use one_engine::prelude::*;
use std::collections::{HashMap, HashSet};
use std::sync::Mutex;

/// Distanza (m) da cui una guardia vede un bandito che insegue il giocatore.
const ALERT: f32 = 28.0;
/// Distanza (m) da cui le guardie in allarme corrono dietro al giocatore.
const HUNT: f32 = 32.0;
/// Oltre questa distanza da ogni guardia, l'allarme si spegne dopo `CALM_AFTER` secondi.
const LOST: f32 = 45.0;
const CALM_AFTER: f32 = 20.0;
/// Velocità di corsa delle guardie (m/s) e distanza a cui si fermano per colpire.
pub const RUN: f32 = 4.8;
pub const STRIKE_KEEP: f32 = 1.4;
/// Portata del colpo di lancia, cadenza (s) e danno su un bandito e sul giocatore.
const REACH: f32 = 2.4;
const STRIKE_EVERY: f32 = 1.2;
const DAMAGE_BANDIT: f32 = 12.0;
const DAMAGE_PLAYER: f32 = 9.0;
/// Sotto questa parte della vita, con una guardia accanto, il giocatore viene arrestato.
pub const ARREST_AT: f32 = 0.3;
/// Vita delle guardie: non muoiono, ma non scendono sotto `GUARD_FLOOR`.
const GUARD_HP: f32 = 120.0;
const GUARD_FLOOR: f32 = 30.0;
/// Ore passate in cella.
const CELL_HOURS: f32 = 6.0;

/// Vita di una guardia (colpita dal giocatore).
#[derive(Component, Debug)]
pub struct GuardHealth {
    pub current: f32,
    pub max: f32,
}

/// L'allarme delle guardie contro il giocatore.
#[derive(Resource, Default, Debug)]
pub struct GuardAlarm {
    pub hostile: bool,
    /// Secondi passati lontano da ogni guardia.
    lost: f32,
}

/// L'arresto in corso: la scena raccontata, e quello che succede quando lo schermo è nero.
#[derive(Resource, Default, Debug)]
pub struct Arrest {
    pub pending: bool,
    applied: bool,
}

static HITS: Mutex<Vec<(Entity, f32)>> = Mutex::new(Vec::new());
static BANDITS: Mutex<u32> = Mutex::new(0);

/// Shell (`bandito`): un bandito compare a otto passi dal giocatore, già all'inseguimento.
pub fn request_bandit() {
    if let Ok(mut b) = BANDITS.lock() {
        *b += 1;
    }
}

/// Sistema: i banditi chiesti dalla shell.
fn spawn_bandits(
    mut commands: Commands,
    server: Res<AssetServer>,
    player: Query<&GlobalTransform, With<Player>>,
) {
    let n = BANDITS
        .lock()
        .map(|mut b| std::mem::take(&mut *b))
        .unwrap_or(0);
    let Ok(me) = player.single() else {
        return;
    };
    for k in 0..n {
        let at = me.translation() + Vec3::new(8.0, 0.0, 1.5 * k as f32);
        let e = crate::entities::spawn_enemy(&mut commands, &server, at, at + Vec3::X * 4.0);
        // Di prova: una volta abbattuto non ricompare.
        commands.entity(e).insert((
            EnemyMind {
                chase: true,
                ..default()
            },
            crate::combat::NoRespawn,
        ));
        info!("[GUARDIE] bandito di prova in ({:.1}, {:.1})", at.x, at.z);
    }
}

/// Il giocatore ha colpito una guardia: la ferita e l'allarme al prossimo fotogramma.
pub fn hit(guard: Entity, damage: f32) {
    if let Ok(mut h) = HITS.lock() {
        h.push((guard, damage));
    }
}

/// La battuta di una guardia, se c'è in `battute.txt` (con la voce, se generata).
fn say(barks: &mut crate::quests::Barks, entity: Entity, name: &str, key: &str) {
    if let Some(text) = crate::quests::bark_line(name, key) {
        barks.say(entity, name, text.to_string());
    }
}

/// Sistema: le guardie hanno la loro vita.
fn tag_guards(mut commands: Commands, villagers: Query<(Entity, &Villager), Without<GuardHealth>>) {
    for (e, v) in &villagers {
        if v.is_guard() {
            commands.entity(e).insert(GuardHealth {
                current: GUARD_HP,
                max: GUARD_HP,
            });
        }
    }
}

/// Sistema: i colpi del giocatore sulle guardie, e l'allarme.
fn take_hits(
    mut alarm: ResMut<GuardAlarm>,
    mut session: ResMut<crate::save::Session>,
    mut barks: ResMut<crate::quests::Barks>,
    mut guards: Query<(&Villager, &mut GuardHealth)>,
) {
    let hits = HITS
        .lock()
        .map(|mut h| std::mem::take(&mut *h))
        .unwrap_or_default();
    for (e, damage) in hits {
        let Ok((v, mut hp)) = guards.get_mut(e) else {
            continue;
        };
        hp.current = (hp.current - damage).max(GUARD_FLOOR);
        info!(
            "[GUARDIE] {} colpita dal giocatore: vita {:.0}/{:.0}",
            v.name(),
            hp.current,
            hp.max
        );
        alarm.lost = 0.0;
        if !alarm.hostile {
            alarm.hostile = true;
            say(&mut barks, e, v.name(), "aggredita");
            session.notify("Hai aggredito una guardia: tutte le guardie ti danno la caccia!");
            crate::karma::deed(-4, "hai aggredito una guardia");
            info!("[GUARDIE] allarme: il giocatore ha aggredito {}", v.name());
        }
    }
}

/// Sistema: ogni guardia sceglie chi inseguire (il giocatore, se è in allarme; se no un bandito
/// che insegue il giocatore) e colpisce chi ha a portata. Gira prima della routine degli abitanti.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn guards_act(
    time: Res<Time>,
    cheats: Res<crate::shell::Cheats>,
    arrest: Res<Arrest>,
    mut alarm: ResMut<GuardAlarm>,
    mut session: ResMut<crate::save::Session>,
    mut barks: ResMut<crate::quests::Barks>,
    mut guards: Query<(Entity, &mut Villager, &GlobalTransform)>,
    mut enemies: Query<(&GlobalTransform, &EnemyMind, &mut EnemyHealth), With<Enemy>>,
    mut player: Query<(&GlobalTransform, &mut PlayerHealth), With<Player>>,
    mut cooldown: Local<HashMap<Entity, f32>>,
    mut engaged: Local<HashSet<Entity>>,
) {
    let dt = time.delta_secs();
    let Ok((me, mut hp)) = player.single_mut() else {
        return;
    };
    let me = me.translation();
    let mut nearest_guard = f32::MAX;
    for (e, mut v, at) in &mut guards {
        if !v.is_guard() {
            continue;
        }
        let cd = cooldown.entry(e).or_insert(0.0);
        *cd = (*cd - dt).max(0.0);
        if !v.guard_on_foot() || arrest.pending {
            v.set_defend(None);
            engaged.remove(&e);
            continue;
        }
        let here = at.translation();
        let to_player = here.distance(me);
        nearest_guard = nearest_guard.min(to_player);
        // Il bersaglio: il giocatore (in allarme) o il bandito più vicino che lo insegue.
        let hunt_player = alarm.hostile && to_player < HUNT;
        let bandit = if hunt_player {
            None
        } else {
            enemies
                .iter()
                .filter(|(t, mind, eh)| {
                    mind.chase && eh.current > 0.0 && t.translation().distance(here) < ALERT
                })
                .map(|(t, ..)| t.translation())
                .min_by(|a, b| a.distance(here).total_cmp(&b.distance(here)))
        };
        let target = if hunt_player { Some(me) } else { bandit };
        v.set_defend(target);
        let Some(target) = target else {
            engaged.remove(&e);
            continue;
        };
        if engaged.insert(e) && !hunt_player {
            say(&mut barks, e, v.name(), "aiuto");
            info!("[GUARDIE] {} corre contro un bandito", v.name());
        }
        if here.distance(target) > REACH || *cd > 0.0 {
            continue;
        }
        *cd = STRIKE_EVERY;
        if hunt_player {
            if !cheats.god && hp.current > 0.0 {
                // Le guardie non uccidono: arrestano (vedi sotto).
                hp.current = (hp.current - DAMAGE_PLAYER).max(1.0);
                crate::fire_sound::hurt();
                info!(
                    "[GUARDIE] {} colpisce il giocatore: vita {:.0}",
                    v.name(),
                    hp.current
                );
            }
        } else if let Some((_, _, mut eh)) = enemies
            .iter_mut()
            .filter(|(t, _, eh)| eh.current > 0.0 && t.translation().distance(here) <= REACH)
            .min_by(|a, b| {
                a.0.translation()
                    .distance(here)
                    .total_cmp(&b.0.translation().distance(here))
            })
        {
            eh.current = (eh.current - DAMAGE_BANDIT).max(0.0);
            info!(
                "[GUARDIE] {} colpisce il bandito: vita {:.0}",
                v.name(),
                eh.current
            );
        }
    }
    if !alarm.hostile {
        return;
    }
    // Lontano da tutte le guardie per un po': l'allarme cessa.
    if nearest_guard > LOST {
        alarm.lost += dt;
        if alarm.lost > CALM_AFTER {
            alarm.hostile = false;
            alarm.lost = 0.0;
            session.notify("Le guardie hanno perso le tue tracce.");
            info!("[GUARDIE] allarme finito: il giocatore è scappato");
        }
    } else {
        alarm.lost = 0.0;
    }
}

/// Sistema: con poca vita e una guardia addosso, il giocatore viene arrestato.
fn start_arrest(
    mut alarm: ResMut<GuardAlarm>,
    mut arrest: ResMut<Arrest>,
    mut cutscene: ResMut<crate::cutscene::Cutscene>,
    mut barks: ResMut<crate::quests::Barks>,
    guards: Query<(Entity, &Villager, &GlobalTransform)>,
    player: Query<(&GlobalTransform, &PlayerHealth), With<Player>>,
) {
    if !alarm.hostile || arrest.pending || cutscene.active() {
        return;
    }
    let Ok((me, hp)) = player.single() else {
        return;
    };
    if hp.current > hp.max * ARREST_AT {
        return;
    }
    let Some((e, v, _)) = guards
        .iter()
        .find(|(_, v, t)| v.guard_on_foot() && t.translation().distance(me.translation()) < 3.0)
    else {
        return;
    };
    say(&mut barks, e, v.name(), "arresto");
    alarm.hostile = false;
    *arrest = Arrest {
        pending: true,
        applied: false,
    };
    cutscene.lines = (1..=3)
        .filter_map(|k| crate::quests::bark_line("Narratore", &format!("arresto-{k}")))
        .map(str::to_string)
        .collect();
    cutscene.elapsed = 0.0;
    info!("[GUARDIE] arresto: {} ferma il giocatore", v.name());
}

/// Multa sulle monete: la metà, arrotondata in su.
pub fn arrest_fine(coins: u32) -> u32 {
    coins.div_ceil(2)
}

/// All'arresto: (refurtiva confiscata, multa). Prima si tolgono le monete rubate che hai ancora,
/// poi la multa è la metà di quelle che restano.
pub fn arrest_toll(coins: u32, stolen: u32) -> (u32, u32) {
    let confiscated = stolen.min(coins);
    (confiscated, arrest_fine(coins - confiscated))
}

/// Sistema: a schermo nero, la cella e la multa; poi in strada davanti alla caserma.
#[allow(clippy::too_many_arguments)]
fn run_arrest(
    mut arrest: ResMut<Arrest>,
    mut cutscene: ResMut<crate::cutscene::Cutscene>,
    mut clock: ResMut<crate::daynight::GameClock>,
    mut inventory: ResMut<crate::inventory::Inventory>,
    mut thievery: ResMut<crate::thievery::Thievery>,
    homes: Res<crate::world_props::Homes>,
    field: Option<Res<crate::terrain::TerrainField>>,
    mut player: Query<
        (
            &mut Transform,
            &mut one_engine::physics::prelude::LinearVelocity,
            &mut PlayerHealth,
        ),
        With<Player>,
    >,
) {
    if !arrest.pending {
        return;
    }
    if !arrest.applied && cutscene.elapsed >= crate::cutscene::FADE_SECS {
        arrest.applied = true;
        let coins = inventory.qty(crate::inventory::ItemKind::Coin);
        let (confiscated, fine) = arrest_toll(coins, thievery.stolen_coins);
        inventory.consume(crate::inventory::ItemKind::Coin, confiscated + fine);
        thievery.stolen_coins = 0;
        // Anche gli oggetti presi dai bauli altrui, quelli che si hanno ancora.
        let items = thievery.confiscate_items(&mut inventory);
        clock.advance(CELL_HOURS);
        if let Ok((mut t, mut v, mut hp)) = player.single_mut() {
            hp.current = hp.current.max(hp.max * 0.6);
            // Fuori dalla porta della caserma (se la regione ne ha una).
            if let Some(door) = homes
                .list
                .iter()
                .find(|h| h.kind == "caserma")
                .map(|h| h.door)
            {
                let y = field
                    .as_ref()
                    .map_or(t.translation.y, |f| f.height_at(door.x, door.y));
                t.translation = Vec3::new(door.x, y + 1.0, door.y);
                v.0 = Vec3::ZERO;
            }
        }
        crate::karma::deed(-2, "sei stato arrestato");
        let mut loot: Vec<String> = Vec::new();
        if confiscated > 0 {
            loot.push(format!("{confiscated} monete rubate"));
        }
        loot.extend(items.iter().map(|(k, n)| format!("{} ×{n}", k.name())));
        if !loot.is_empty() {
            info!("[GUARDIE] refurtiva confiscata: {}", loot.join(", "));
            cutscene.queue_notice(format!(
                "Le guardie ti tolgono la refurtiva: {}.",
                loot.join(", ")
            ));
        }
        cutscene.queue_notice(format!(
            "Multa pagata: {fine} monete. Le guardie ti rimettono in libertà."
        ));
        info!(
            "[GUARDIE] arresto: refurtiva {confiscated}, multa {fine} monete, {CELL_HOURS} ore in cella"
        );
    }
    if arrest.applied && !cutscene.active() {
        *arrest = Arrest::default();
    }
}

pub fn plugin(app: &mut App) {
    app.init_resource::<GuardAlarm>()
        .init_resource::<Arrest>()
        .add_systems(
            Update,
            (
                spawn_bandits,
                tag_guards,
                take_hits,
                guards_act.before(crate::villagers::villager_routine),
                start_arrest,
                run_arrest,
            )
                .chain()
                .run_if(in_state(crate::AppState::Playing)),
        );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stolen_coins_go_first_then_half_of_the_rest() {
        // 40 monete, di cui 10 rubate: via le 10, poi metà delle 30 restanti.
        assert_eq!(arrest_toll(40, 10), (10, 15));
        // Rubate più di quante ne restano (le altre spese): si toglie quello che c'è.
        assert_eq!(arrest_toll(6, 20), (6, 0));
        assert_eq!(arrest_toll(30, 0), (0, 15));
    }

    #[test]
    fn the_fine_is_half_the_coins_rounded_up() {
        assert_eq!(arrest_fine(0), 0);
        assert_eq!(arrest_fine(1), 1);
        assert_eq!(arrest_fine(45), 23);
        assert_eq!(arrest_fine(100), 50);
    }

    #[test]
    fn every_guard_has_its_lines_and_the_narrator_tells_the_arrest() {
        for k in 1..=3 {
            assert!(
                crate::quests::bark_line("Narratore", &format!("arresto-{k}")).is_some(),
                "arresto-{k}"
            );
        }
        for text in [
            include_str!("../assets/world/abitanti.txt"),
            include_str!("../assets/world/nord/abitanti.txt"),
        ] {
            let mut name = None;
            for line in text.lines().map(str::trim) {
                if let Some(n) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
                    name = Some(n.to_string());
                } else if line == "guardia: si"
                    && let Some(n) = &name
                    && n != "Ettore"
                {
                    for key in ["aiuto", "aggredita", "arresto"] {
                        assert!(crate::quests::bark_line(n, key).is_some(), "{n}: {key}");
                    }
                }
            }
        }
    }
}
