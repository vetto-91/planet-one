//! Animazioni dei personaggi (ADR 0017): una sola macchina a stati per giocatore, abitanti e nemici.
//!
//! La velocità si misura dallo spostamento del corpo, così vale per tutte le routine senza toccarle. La
//! clip viene accelerata o rallentata in proporzione, per ridurre lo scivolamento dei piedi.

use crate::combat::{EnemyHealth, SwingTimer};
use crate::entities::DialogState;
use crate::figure::{CLIPS, CharacterAnims};
use crate::inventory::{Equipment, ItemKind};
use crate::player::{GroundedState, Player, PlayerHealth, PlayerVisual};
use one_engine::physics::prelude::LinearVelocity;
use one_engine::prelude::*;
use std::time::Duration;

/// Stato di animazione: ciascuno corrisponde a una clip di `CLIPS`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Anim {
    Idle,
    Walk,
    Jog,
    Sprint,
    JumpStart,
    JumpLoop,
    JumpLand,
    SwordIdle,
    SwordAttack,
    Punch,
    /// Il jab col pugno destro (tasto destro del mouse, beta 067).
    PunchRight,
    Hit,
    Talk,
    BowShot,
    /// Gesto di un abitante alla finestra.
    Interact,
}

impl Anim {
    fn clip(self) -> &'static str {
        match self {
            Anim::Idle => "Idle_Loop",
            Anim::Walk => "Walk_Loop",
            Anim::Jog => "Jog_Fwd_Loop",
            Anim::Sprint => "Sprint_Loop",
            Anim::JumpStart => "Jump_Start",
            Anim::JumpLoop => "Jump_Loop",
            Anim::JumpLand => "Jump_Land",
            Anim::SwordIdle => "Sword_Idle",
            Anim::SwordAttack => "Sword_Attack",
            Anim::Punch => "Punch_Jab",
            Anim::PunchRight => "Punch_Jab_R",
            Anim::Hit => "Hit_Chest",
            Anim::Talk => "Idle_Talking_Loop",
            Anim::BowShot => "Spell_Simple_Shoot",
            Anim::Interact => "Interact",
        }
    }

    fn index(self) -> usize {
        CLIPS
            .iter()
            .position(|c| *c == self.clip())
            .expect("clip presente in CLIPS")
    }

    fn looping(self) -> bool {
        matches!(
            self,
            Anim::Idle
                | Anim::Walk
                | Anim::Jog
                | Anim::Sprint
                | Anim::JumpLoop
                | Anim::SwordIdle
                | Anim::Talk
        )
    }

    /// (velocità di riproduzione, durata in secondi prima di poter cambiare stato) delle clip singole.
    fn one_shot(self) -> (f32, f32) {
        match self {
            Anim::SwordAttack => (2.4, 0.62),
            Anim::Punch | Anim::PunchRight => (1.6, 0.5),
            Anim::BowShot => (1.6, 0.55),
            Anim::Interact => (1.0, 1.1),
            Anim::Hit => (0.9, 0.34),
            Anim::JumpStart => (2.6, 0.3),
            Anim::JumpLand => (2.2, 0.25),
            _ => (1.0, 0.0),
        }
    }
}

/// Velocità a terra (m/s) delle clip di camminata, corsa e scatto a velocità 1: quella a cui il piede
/// d'appoggio non scivola, misurata dal file delle animazioni (`clip_ground_speeds`). Prima si
/// usavano 1,35, 4,8 e 8: di corsa le gambe facevano passi troppo lunghi e lenti per quanto il
/// corpo avanzava, i piedi scivolavano (segnalazione 2026-11-28_20-15-22).
pub const WALK_CLIP_SPEED: f32 = 0.95;
pub const JOG_CLIP_SPEED: f32 = 3.2;
pub const SPRINT_CLIP_SPEED: f32 = 5.0;

/// Locomozione alla velocità `speed` (m/s): stato e velocità della clip, che segue quella del corpo.
pub fn locomotion(speed: f32, armed: bool) -> (Anim, f32) {
    if speed < 0.25 {
        (if armed { Anim::SwordIdle } else { Anim::Idle }, 1.0)
    } else if speed < 2.0 {
        (Anim::Walk, (speed / WALK_CLIP_SPEED).clamp(0.5, 1.9))
    } else if speed < 6.2 {
        (Anim::Jog, (speed / JOG_CLIP_SPEED).clamp(0.6, 1.9))
    } else {
        (Anim::Sprint, (speed / SPRINT_CLIP_SPEED).clamp(0.8, 1.9))
    }
}

/// In volo: senza appoggio e con movimento verticale recente. Chi sta fermo su un oggetto
/// senza marker `Ground` (panchine, bancarelle) non resta bloccato nella posa di salto.
pub fn is_flying(grounded: bool, still_seconds: f32) -> bool {
    !grounded && still_seconds < 0.25
}

/// Durata della dissolvenza fra due stati: scattante per colpi, ferite e stacco del salto, più
/// morbida per i passaggi di passo e l'arresto a riposo.
pub fn transition_duration(from: Anim, to: Anim) -> Duration {
    let millis = match (from, to) {
        (_, Anim::Hit) => 70,
        (_, Anim::JumpStart) => 80,
        (_, Anim::Punch | Anim::PunchRight | Anim::SwordAttack | Anim::BowShot) => 85,
        (_, Anim::JumpLand) => 95,
        (Anim::Walk | Anim::Jog | Anim::Sprint, Anim::Idle | Anim::SwordIdle | Anim::Talk) => 245,
        (Anim::Walk | Anim::Jog | Anim::Sprint, Anim::Walk | Anim::Jog | Anim::Sprint) => 210,
        _ => 170,
    };
    Duration::from_millis(millis)
}

/// Animazione di attacco secondo l'arma impugnata.
pub fn attack_for(weapon: Option<ItemKind>) -> Anim {
    match weapon {
        None => Anim::Punch,
        Some(ItemKind::Bow | ItemKind::MasterBow) => Anim::BowShot,
        Some(_) => Anim::SwordAttack,
    }
}

/// Stato di animazione di un personaggio (sul corpo, genitore del modello).
#[derive(Component)]
pub struct Animator {
    pub player: Entity,
    #[allow(dead_code)]
    pub model: Entity,
    current: Anim,
    lock: f32,
    prev: Option<Vec3>,
    speed: f32,
    air: f32,
    /// Tempo (s) passato senza muoversi in verticale: su oggetti che non sono `Ground` non si è in volo.
    still: f32,
    last_hp: f32,
    last_swing: f32,
    paused: bool,
}

impl Animator {
    /// Clip in corso (per lo stato del pilota automatico).
    pub fn current_clip(&self) -> &'static str {
        self.current.clip()
    }

    /// Animazione ferma perché lontano dalla camera: le ossa non vengono riscritte.
    pub fn paused(&self) -> bool {
        self.paused
    }

    /// Sta correndo (trotto o scatto): con le braccia così l'arma in mano finisce nella testa.
    pub fn running(&self) -> bool {
        matches!(self.current, Anim::Jog | Anim::Sprint)
    }

    pub fn new(player: Entity, model: Entity) -> Self {
        Self {
            player,
            model,
            current: Anim::Idle,
            lock: 0.0,
            prev: None,
            speed: 0.0,
            air: 0.0,
            still: 0.0,
            last_hp: f32::MAX,
            last_swing: 0.0,
            paused: false,
        }
    }
}

/// Oltre questa distanza dalla camera (m) le animazioni si possono fermare.
const FAR_ANIM: f32 = 60.0;

/// [`FAR_ANIM`], o `PLANET_ONE_ANIM_LONTANE` per le misure della Fase 5.
fn far_anim() -> f32 {
    static D: std::sync::OnceLock<f32> = std::sync::OnceLock::new();
    *D.get_or_init(|| {
        std::env::var("PLANET_ONE_ANIM_LONTANE")
            .ok()
            .and_then(|v| v.trim().parse().ok())
            .unwrap_or(FAR_ANIM)
    })
}
/// Distanza (m) entro cui un nemico colpisce il giocatore.
const ENEMY_REACH: f32 = 1.8;

/// Sistema: sceglie e avvia l'animazione di ogni personaggio.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn drive_animations(
    time: Res<Time>,
    anims: Option<Res<CharacterAnims>>,
    settings: Res<crate::audio::AudioSettings>,
    swing: Res<SwingTimer>,
    equipment: Res<Equipment>,
    dialog: Res<DialogState>,
    mut bodies: Query<(
        Entity,
        &mut Animator,
        &GlobalTransform,
        Option<&InheritedVisibility>,
    )>,
    visuals: Query<(), With<PlayerVisual>>,
    players: Query<
        (
            &GroundedState,
            &LinearVelocity,
            &PlayerHealth,
            &GlobalTransform,
        ),
        With<Player>,
    >,
    enemies: Query<&EnemyHealth>,
    villagers: Query<&crate::villagers::Villager>,
    cameras: Query<&GlobalTransform, With<Camera3d>>,
    mut animation: Query<(&mut AnimationPlayer, &mut AnimationTransitions)>,
) {
    let Some(anims) = anims else {
        return;
    };
    let dt = time.delta_secs().max(1e-4);
    let cam = cameras
        .single()
        .map(|c| c.translation())
        .unwrap_or_default();
    let player_state = players.single().ok();
    let hidden_too = !crate::graphics::optimization_off("animazioni-nascoste");
    for (entity, mut a, global, shown) in &mut bodies {
        let pos = global.translation();
        // Velocità orizzontale misurata e filtrata; i teletrasporti (comparse, reset) non contano.
        let delta = a.prev.map_or(Vec3::ZERO, |p| pos - p);
        a.prev = Some(pos);
        let flat = Vec2::new(delta.x, delta.z);
        let inst = (flat.length() / dt).min(15.0);
        let inst = if flat.length() > 2.0 { 0.0 } else { inst };
        let k = (dt * 12.0).min(1.0);
        a.speed += (inst - a.speed) * k;
        a.lock = (a.lock - dt).max(0.0);

        let Ok((mut player, mut transitions)) = animation.get_mut(a.player) else {
            continue;
        };

        // Personaggi lontani: animazione ferma (solo aspetto visivo). Fase 5: anche i personaggi
        // nascosti (gli abitanti in casa la sera), che prima muovevano le loro sessanta ossa a ogni
        // fotogramma senza che nessuno li vedesse; riprendono appena tornano visibili.
        let hidden = hidden_too && shown.is_some_and(|v| !v.get());
        let far = hidden || (settings.gfx.far_anim_cull && pos.distance(cam) > far_anim());
        if far != a.paused {
            a.paused = far;
            if far {
                player.pause_all();
            } else {
                player.resume_all();
            }
        }
        if far {
            continue;
        }

        // Chi dorme (corpo sdraiato) resta immobile: niente passo a riposo da sdraiati.
        let lying = global.up().y < 0.5;
        let is_player = visuals.contains(entity);
        let enemy = enemies.get(entity).ok();
        let mut want = locomotion(a.speed, is_player && equipment.weapon.is_some());
        let mut one_shot = None;

        if let Some(e) = enemy {
            if e.current < a.last_hp && a.last_hp != f32::MAX {
                one_shot = Some(Anim::Hit);
            }
            a.last_hp = e.current;
            // Il corpo gira già verso dove va (`enemy_patrol`); qui si colpisce se il giocatore è a portata.
            if let Some((_, _, _, p)) = player_state
                && p.translation().distance(pos) < ENEMY_REACH
                && one_shot.is_none()
            {
                one_shot = Some(Anim::Punch);
            }
        }

        if is_player && let Some((grounded, velocity, hp, _)) = player_state {
            if hp.current < a.last_hp && a.last_hp != f32::MAX {
                one_shot = Some(Anim::Hit);
            }
            a.last_hp = hp.current;
            if swing.0 > a.last_swing {
                one_shot = Some(match attack_for(equipment.weapon) {
                    Anim::Punch if swing.1 => Anim::PunchRight,
                    anim => anim,
                });
            }
            a.last_swing = swing.0;

            let vy = delta.y / dt;
            a.still = if vy.abs() < 0.4 { a.still + dt } else { 0.0 };
            let flying = is_flying(grounded.grounded_now, a.still);
            let was_air = a.air;
            a.air = if flying { a.air + dt } else { 0.0 };
            if flying && a.air > 0.1 {
                want = if velocity.y > 1.5 && was_air < 0.25 && one_shot.is_none() {
                    (Anim::JumpStart, 1.0)
                } else {
                    (Anim::JumpLoop, 1.0)
                };
            } else if !flying && was_air > 0.3 && one_shot.is_none() && a.speed < 1.0 {
                one_shot = Some(Anim::JumpLand);
            }
        }

        if !is_player && villagers.get(entity).is_ok_and(|v| v.interacting()) && one_shot.is_none()
        {
            one_shot = Some(Anim::Interact);
        }
        if is_player && let Some(f) = forced_anim() {
            want = (f, 1.0);
        }
        if dialog.open && dialog.speaker_entity == Some(entity) && a.speed < 0.25 {
            want = (Anim::Talk, 1.0);
        }
        if lying && enemy.is_none() && !is_player {
            want = (Anim::Idle, 0.03);
            one_shot = None;
        }

        // Le clip singole hanno precedenza finché non finiscono.
        let (next, clip_speed) =
            if let Some(shot) = one_shot.filter(|s| a.lock <= 0.0 || *s == Anim::Hit) {
                let (speed, lock) = shot.one_shot();
                a.lock = lock;
                (shot, speed)
            } else if a.lock > 0.0 {
                continue;
            } else if !want.0.looping() {
                let (speed, lock) = want.0.one_shot();
                a.lock = lock;
                (want.0, speed)
            } else {
                want
            };

        let node = anims.clip(next.index());
        if next != a.current || one_shot == Some(next) {
            let blend = transition_duration(a.current, next);
            let active = transitions.play(&mut player, node, blend);
            active.set_speed(clip_speed);
            if next.looping() {
                active.repeat();
            } else {
                active.replay();
            }
            a.current = next;
        } else if player
            .animation(node)
            .is_some_and(|active| active.speed() != clip_speed)
            && let Some(active) = player.animation_mut(node)
        {
            // Solo se la velocità cambia: il lettore non risulta modificato a ogni frame (ADR 0056).
            active.set_speed(clip_speed);
        }
    }
}

/// Animazione forzata al giocatore (`PLANET_ONE_ANIM=sprint|jog|walk`), per gli screenshot.
fn forced_anim() -> Option<Anim> {
    static FORCED: std::sync::OnceLock<Option<Anim>> = std::sync::OnceLock::new();
    *FORCED.get_or_init(|| match std::env::var("PLANET_ONE_ANIM").ok()?.as_str() {
        "sprint" => Some(Anim::Sprint),
        "jog" => Some(Anim::Jog),
        "walk" => Some(Anim::Walk),
        _ => None,
    })
}

pub fn plugin(app: &mut App) {
    app.add_systems(Update, drive_animations);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_state_has_a_clip() {
        for a in [
            Anim::Idle,
            Anim::Walk,
            Anim::Jog,
            Anim::Sprint,
            Anim::JumpStart,
            Anim::JumpLoop,
            Anim::JumpLand,
            Anim::SwordIdle,
            Anim::SwordAttack,
            Anim::Punch,
            Anim::PunchRight,
            Anim::Hit,
            Anim::Talk,
            Anim::BowShot,
        ] {
            assert!(a.index() < CLIPS.len());
        }
    }

    #[test]
    fn locomotion_follows_speed() {
        assert_eq!(locomotion(0.0, false).0, Anim::Idle);
        assert_eq!(locomotion(0.0, true).0, Anim::SwordIdle);
        assert_eq!(locomotion(1.3, false).0, Anim::Walk);
        assert_eq!(locomotion(6.0, false).0, Anim::Jog);
        assert_eq!(locomotion(10.0, false).0, Anim::Sprint);
        // La clip va alla velocità del corpo: i piedi non scivolano.
        assert!((locomotion(1.3, false).1 * WALK_CLIP_SPEED - 1.3).abs() < 0.01);
        assert!((locomotion(5.0, false).1 * JOG_CLIP_SPEED - 5.0).abs() < 0.01);
        assert!((locomotion(7.75, false).1 * SPRINT_CLIP_SPEED - 7.75).abs() < 0.01);
        // Più si va veloci, più la clip accelera.
        assert!(locomotion(6.0, false).1 > locomotion(3.0, false).1);
    }

    /// Velocità a terra (m/s) che ogni clip di locomozione richiede perché il piede d'appoggio non
    /// scivoli: dal file delle animazioni, con la cinematica delle ossa fino ai piedi. Si lancia a
    /// mano (`cargo test clip_ground_speeds -- --ignored --nocapture`) quando cambiano le clip.
    #[test]
    #[ignore]
    fn clip_ground_speeds() {
        for (name, speed) in measure_clip_speeds() {
            println!("{name}: {speed:.2} m/s");
        }
    }

    /// Misura le velocità a terra delle clip di locomozione.
    fn measure_clip_speeds() -> Vec<(String, f32)> {
        use serde_json::Value;
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/models/characters");
        let j: Value =
            serde_json::from_str(&std::fs::read_to_string(dir.join("animations.gltf")).unwrap())
                .unwrap();
        let bin = std::fs::read(dir.join("animations.bin")).unwrap();
        let floats = |acc: usize| -> Vec<f32> {
            let a = &j["accessors"][acc];
            let view = &j["bufferViews"][a["bufferView"].as_u64().unwrap() as usize];
            let off = view["byteOffset"].as_u64().unwrap_or(0) as usize
                + a["byteOffset"].as_u64().unwrap_or(0) as usize;
            let comps = match a["type"].as_str().unwrap() {
                "SCALAR" => 1,
                "VEC3" => 3,
                "VEC4" => 4,
                t => panic!("{t}"),
            };
            let n = a["count"].as_u64().unwrap() as usize * comps;
            (0..n)
                .map(|i| f32::from_le_bytes(bin[off + i * 4..off + i * 4 + 4].try_into().unwrap()))
                .collect()
        };
        let nodes = j["nodes"].as_array().unwrap();
        let mut parent = vec![None; nodes.len()];
        for (i, n) in nodes.iter().enumerate() {
            for c in n["children"].as_array().into_iter().flatten() {
                parent[c.as_u64().unwrap() as usize] = Some(i);
            }
        }
        let rest: Vec<Transform> = nodes
            .iter()
            .map(|n| {
                let v = |k: &str, d: &[f32]| -> Vec<f32> {
                    n[k].as_array()
                        .map(|a| a.iter().map(|x| x.as_f64().unwrap() as f32).collect())
                        .unwrap_or(d.to_vec())
                };
                let t = v("translation", &[0.0; 3]);
                let r = v("rotation", &[0.0, 0.0, 0.0, 1.0]);
                let s = v("scale", &[1.0; 3]);
                Transform {
                    translation: Vec3::new(t[0], t[1], t[2]),
                    rotation: Quat::from_xyzw(r[0], r[1], r[2], r[3]),
                    scale: Vec3::new(s[0], s[1], s[2]),
                }
            })
            .collect();
        let find = |name: &str| {
            nodes
                .iter()
                .position(|n| n["name"].as_str() == Some(name))
                .unwrap()
        };
        let (foot_l, foot_r, root) = (find("ball_l"), find("ball_r"), find("root"));
        let mut out = Vec::new();
        for anim in j["animations"].as_array().unwrap() {
            let name = anim["name"].as_str().unwrap().to_string();
            if !["Walk_Loop", "Jog_Fwd_Loop", "Sprint_Loop"].contains(&name.as_str()) {
                continue;
            }
            let samplers = anim["samplers"].as_array().unwrap();
            let mut channels = Vec::new();
            let mut times = Vec::new();
            for ch in anim["channels"].as_array().unwrap() {
                let node = ch["target"]["node"].as_u64().unwrap() as usize;
                let path = ch["target"]["path"].as_str().unwrap().to_string();
                let s = &samplers[ch["sampler"].as_u64().unwrap() as usize];
                let input = floats(s["input"].as_u64().unwrap() as usize);
                let output = floats(s["output"].as_u64().unwrap() as usize);
                if input.len() > times.len() {
                    times = input.clone();
                }
                channels.push((node, path, input, output));
            }
            // Posizione dei due piedi nello spazio del modello (root escluso: la clip è sul posto).
            let pose_at = |k: usize| -> (Vec3, Vec3) {
                let mut local = rest.clone();
                for (node, path, input, output) in &channels {
                    let i = k.min(input.len() - 1);
                    match path.as_str() {
                        "translation" => {
                            local[*node].translation = Vec3::from_slice(&output[i * 3..i * 3 + 3])
                        }
                        "rotation" => {
                            local[*node].rotation = Quat::from_slice(&output[i * 4..i * 4 + 4])
                        }
                        "scale" => local[*node].scale = Vec3::from_slice(&output[i * 3..i * 3 + 3]),
                        _ => {}
                    }
                }
                let world = |mut n: usize| {
                    let mut m = Mat4::IDENTITY;
                    loop {
                        m = local[n].to_matrix() * m;
                        match parent[n] {
                            Some(p) if n != root => n = p,
                            _ => break,
                        }
                    }
                    m.transform_point3(Vec3::ZERO)
                };
                (world(foot_l), world(foot_r))
            };
            let poses: Vec<(Vec3, Vec3)> = (0..times.len()).map(pose_at).collect();
            // Il piede più basso è quello d'appoggio: la sua velocità all'indietro è quella del corpo.
            let (mut dist, mut secs) = (0.0, 0.0);
            for k in 1..poses.len() {
                let dt = times[k] - times[k - 1];
                let (a, b) = (poses[k - 1], poses[k]);
                let (p0, p1) = if a.0.y < a.1.y {
                    (a.0, b.0)
                } else {
                    (a.1, b.1)
                };
                let d = p1 - p0;
                dist += Vec2::new(d.x, d.z).length();
                secs += dt;
            }
            // Controllo: escursione avanti-indietro di un piede e durata del ciclo.
            let (lo, hi) = poses.iter().fold((f32::MAX, f32::MIN), |(lo, hi), p| {
                let along = Vec2::new(p.0.x, p.0.z);
                // L'asse del passo è quello con l'escursione maggiore.
                let v = if (along.x).abs() > (along.y).abs() {
                    along.x
                } else {
                    along.y
                };
                (lo.min(v), hi.max(v))
            });
            println!(
                "{name}: escursione {:.2} m, ciclo {:.2} s, durata campioni {}",
                hi - lo,
                times.last().unwrap() - times[0],
                times.len()
            );
            out.push((name, dist / secs));
        }
        out
    }

    #[test]
    fn attack_depends_on_the_weapon() {
        assert_eq!(attack_for(None), Anim::Punch);
        assert_eq!(attack_for(Some(ItemKind::Bow)), Anim::BowShot);
        assert_eq!(attack_for(Some(ItemKind::Axe)), Anim::SwordAttack);
    }

    #[test]
    fn standing_on_props_is_not_flying() {
        assert!(is_flying(false, 0.0));
        assert!(!is_flying(true, 0.0));
        assert!(!is_flying(false, 1.0));
    }

    #[test]
    fn transitions_are_snappy_for_combat_and_smooth_for_gait() {
        assert!(
            transition_duration(Anim::Idle, Anim::Punch)
                < transition_duration(Anim::Walk, Anim::Jog)
        );
        assert!(
            transition_duration(Anim::Jog, Anim::Hit) < transition_duration(Anim::Jog, Anim::Idle)
        );
    }
}
