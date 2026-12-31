//! Posizioni del giocatore (ADR 0066): in piedi, accovacciato (C) e sdraiato (X).
//!
//! Accovacciati e sdraiati si va più piano, non si corre e non si salta, e ci si vede meno (la barra
//! Nascosto/Visto di `stealth.rs`). La capsula del corpo si accorcia restando con i piedi allo stesso
//! punto (0,85 m sotto il centro), così appoggio, gradini e acqua non cambiano. Non ci si alza se
//! sopra c'è un soffitto. In acqua profonda si sta sempre «in piedi»: si nuota.

use crate::player::{GroundedState, Player};
use one_engine::physics::prelude::*;
use one_engine::prelude::*;
use std::sync::atomic::{AtomicU8, Ordering};

/// Posizione del giocatore.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Stance {
    #[default]
    Standing,
    Crouch,
    Prone,
}

impl Stance {
    /// Altezza (m) della capsula.
    pub fn height(self) -> f32 {
        match self {
            Stance::Standing => 1.7,
            Stance::Crouch => 1.15,
            Stance::Prone => 0.6,
        }
    }

    /// Raggio (m) della capsula.
    fn radius(self) -> f32 {
        match self {
            Stance::Prone => 0.3,
            _ => 0.35,
        }
    }

    /// Fattore sulla velocità di camminata.
    pub fn speed(self) -> f32 {
        match self {
            Stance::Standing => 1.0,
            Stance::Crouch => 0.55,
            Stance::Prone => 0.25,
        }
    }

    /// Di quanto scendono gli occhi (m) rispetto a in piedi.
    pub fn eye_drop(self) -> f32 {
        match self {
            Stance::Standing => 0.0,
            Stance::Crouch => 0.6,
            Stance::Prone => 1.35,
        }
    }

    /// Quanto si è visibili rispetto a in piedi (barra Nascosto/Visto).
    pub fn visibility(self) -> f32 {
        match self {
            Stance::Standing => 1.0,
            Stance::Crouch => 0.45,
            Stance::Prone => 0.18,
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Stance::Standing => "in_piedi",
            Stance::Crouch => "accovacciato",
            Stance::Prone => "sdraiato",
        }
    }

    /// Collisione del corpo in questa posizione: i piedi restano 0,85 m sotto il centro.
    pub fn collider(self) -> Collider {
        if self == Stance::Standing {
            return Collider::capsule(0.35, 1.0);
        }
        let (r, h) = (self.radius(), self.height());
        let center = -crate::player::FEET_BELOW_CENTER + h / 2.0;
        Collider::compound(vec![(
            Vec3::Y * center,
            Quat::IDENTITY,
            Collider::capsule(r, (h - 2.0 * r).max(0.0)),
        )])
    }

    fn from_u8(v: u8) -> Self {
        match v {
            1 => Stance::Crouch,
            2 => Stance::Prone,
            _ => Stance::Standing,
        }
    }
}

static CURRENT: AtomicU8 = AtomicU8::new(0);

/// Posizione attuale del giocatore (per camera, armi, furtività).
pub fn current() -> Stance {
    Stance::from_u8(CURRENT.load(Ordering::Relaxed))
}

fn set(s: Stance) {
    CURRENT.store(s as u8, Ordering::Relaxed);
}

/// Prossima posizione dopo C (`crouch`) o X.
pub fn toggle(now: Stance, crouch: bool) -> Stance {
    match (now, crouch) {
        (Stance::Crouch, true) => Stance::Standing,
        (_, true) => Stance::Crouch,
        (Stance::Prone, false) => Stance::Standing,
        (_, false) => Stance::Prone,
    }
}

/// Sistema: C e X cambiano posizione; si cambia solo se la capsula nuova ci sta.
#[allow(clippy::type_complexity)]
pub fn change_stance(
    keys: Res<ButtonInput<KeyCode>>,
    dialog: Res<crate::entities::DialogState>,
    debug: Res<crate::debug_place::DebugPlace>,
    spatial: SpatialQuery,
    mut commands: Commands,
    players: Query<(Entity, &Transform, &GroundedState), With<Player>>,
    mut session: ResMut<crate::save::Session>,
) {
    let Ok((entity, tf, ground)) = players.single() else {
        return;
    };
    let now = current();
    // In acqua profonda si nuota: si torna in piedi da soli.
    let want = if ground.swimming {
        Stance::Standing
    } else if dialog.open || debug.on {
        now
    } else if keys.just_pressed(KeyCode::KeyC) {
        toggle(now, true)
    } else if keys.just_pressed(KeyCode::KeyX) {
        toggle(now, false)
    } else {
        now
    };
    if want == now {
        return;
    }
    let shape = want.collider();
    // Alzandosi la capsula cresce: se tocca qualcosa sopra, si resta giù.
    if want.height() > now.height() {
        // Si prova solo lo spazio nuovo, sopra la posizione attuale: il terreno in pendenza
        // accanto ai piedi non conta come soffitto (prima, da sdraiati su un pendio, la capsula
        // intera lo toccava di lato e non ci si rialzava).
        let filter = SpatialQueryFilter::from_excluded_entities([entity]);
        let (r, h) = (0.3, want.height() - now.height());
        let feet = tf.translation.y - crate::player::FEET_BELOW_CENTER;
        let at = Vec3::new(
            tf.translation.x,
            feet + now.height() + 0.05 + h / 2.0,
            tf.translation.z,
        );
        let room = Collider::capsule(r, (h - 2.0 * r).max(0.0));
        let hits = spatial.shape_intersections(&room, at, Quat::IDENTITY, &filter);
        if let Some(hit) = hits.first() {
            info!("[GIOCATORE] non c'è spazio per alzarsi: tocca {hit:?}");
            session.notify("Non c'è spazio per alzarsi");
            return;
        }
    }
    commands.entity(entity).insert(shape);
    set(want);
    info!("[GIOCATORE] posizione: {}", want.key());
}

/// Panchina su cui ci si può sedere (radice del piazzamento `panchina`).
#[derive(Component)]
pub struct Bench;

/// Seduti: yaw della figura (bits di f32; `u32::MAX` se in piedi).
static SEAT_YAW: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(u32::MAX);

/// Yaw della figura se si è seduti.
pub fn seat_yaw() -> Option<f32> {
    let bits = SEAT_YAW.load(Ordering::Relaxed);
    (bits != u32::MAX).then(|| f32::from_bits(bits))
}

fn set_seat(yaw: Option<f32>) {
    SEAT_YAW.store(yaw.map_or(u32::MAX, f32::to_bits), Ordering::Relaxed);
}

/// Distanza (m) dalla panchina entro cui E fa sedere.
const SIT_RANGE: f32 = 2.0;

/// Sistema: E vicino a una panchina fa sedere (se non c'è altro da usare lì); un tasto di movimento,
/// E o Spazio fanno alzare, un passo davanti alla panchina.
#[allow(clippy::too_many_arguments)]
pub fn sit_on_benches(
    keys: Res<ButtonInput<KeyCode>>,
    dialog: Res<crate::entities::DialogState>,
    near: Res<crate::entities::NearestInteract>,
    benches: Query<&GlobalTransform, With<Bench>>,
    mut players: Query<&mut Transform, With<Player>>,
    mut session: ResMut<crate::save::Session>,
) {
    let Ok(mut tf) = players.single_mut() else {
        return;
    };
    if let Some(yaw) = seat_yaw() {
        let leave = [
            KeyCode::KeyW,
            KeyCode::KeyA,
            KeyCode::KeyS,
            KeyCode::KeyD,
            KeyCode::KeyE,
            KeyCode::Space,
        ]
        .iter()
        .any(|k| keys.just_pressed(*k));
        if leave {
            let ahead = Quat::from_rotation_y(yaw) * Vec3::NEG_Z;
            tf.translation += ahead * 0.65 + Vec3::Y * 0.05;
            set_seat(None);
            info!("[GIOCATORE] si alza dalla panchina");
        }
        return;
    }
    if !keys.just_pressed(KeyCode::KeyE) || dialog.open {
        return;
    }
    // Se E serve già ad altro qui (parlare, aprire), vince quello; i suggerimenti di altri tasti
    // (borseggio con F) non contano.
    if near
        .prompt
        .as_deref()
        .is_some_and(|p| p.contains("[E]") || !p.starts_with('['))
    {
        info!("[GIOCATORE] panchina: E serve ad altro ({:?})", near.prompt);
        return;
    }
    if current() != Stance::Standing {
        return;
    }
    let Some(bench) = benches
        .iter()
        .filter(|b| b.translation().xz().distance(tf.translation.xz()) < SIT_RANGE)
        .min_by(|a, b| {
            let d = |g: &&GlobalTransform| g.translation().distance(tf.translation);
            d(a).total_cmp(&d(b))
        })
    else {
        info!("[GIOCATORE] nessuna panchina entro {SIT_RANGE} m");
        return;
    };
    // Ci si siede sulla seduta, guardando davanti alla panchina (lo schienale è dietro, a -Z).
    let front = bench.rotation() * Vec3::Z;
    let seat = bench.translation() + front * 0.1;
    let ground = bench.translation().y;
    tf.translation = Vec3::new(seat.x, ground + crate::player::FEET_BELOW_CENTER, seat.z);
    set_seat(Some((-front.x).atan2(-front.z)));
    session.notify("Ti siedi (muoviti per alzarti)");
    info!("[GIOCATORE] seduto sulla panchina");
}

/// Sistema: la posa del giocatore segue acqua, posizione e panchina.
/// La posa sta sulla figura (`PlayerVisual`, che porta l'animazione), velocità e acqua sul corpo.
pub fn player_pose(
    players: Query<(&LinearVelocity, &GroundedState), With<Player>>,
    mut visuals: Query<&mut crate::pose::Pose, With<crate::player::PlayerVisual>>,
) {
    use crate::pose::PoseKind;
    let (Ok((velocity, ground)), Ok(mut pose)) = (players.single(), visuals.single_mut()) else {
        return;
    };
    let speed = Vec2::new(velocity.x, velocity.z).length();
    pose.speed = speed;
    pose.want = if seat_yaw().is_some() {
        PoseKind::Sit
    } else if ground.swimming {
        if speed > 0.5 || velocity.y.abs() > 0.5 {
            PoseKind::Swim
        } else {
            PoseKind::Tread
        }
    } else {
        match current() {
            Stance::Crouch => PoseKind::Crouch,
            Stance::Prone => PoseKind::Prone,
            Stance::Standing => PoseKind::None,
        }
    };
}

/// Al reset della scena (viaggio, nuova partita) si torna in piedi.
pub fn reset() {
    set(Stance::Standing);
    set_seat(None);
}

pub fn plugin(app: &mut App) {
    app.add_systems(
        Update,
        (change_stance, sit_on_benches, player_pose).run_if(in_state(crate::AppState::Playing)),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn c_and_x_toggle_between_the_three_stances() {
        assert_eq!(toggle(Stance::Standing, true), Stance::Crouch);
        assert_eq!(toggle(Stance::Crouch, true), Stance::Standing);
        assert_eq!(toggle(Stance::Prone, true), Stance::Crouch);
        assert_eq!(toggle(Stance::Standing, false), Stance::Prone);
        assert_eq!(toggle(Stance::Prone, false), Stance::Standing);
        assert_eq!(toggle(Stance::Crouch, false), Stance::Prone);
    }

    #[test]
    fn the_feet_stay_put_in_every_stance() {
        // Il punto più basso della capsula è sempre 0,85 m sotto il centro.
        for s in [Stance::Standing, Stance::Crouch, Stance::Prone] {
            let aabb = s.collider().aabb(Vec3::ZERO, Quat::IDENTITY, 0.0);
            assert!(
                (aabb.min.y + crate::player::FEET_BELOW_CENTER).abs() < 1e-4,
                "{s:?}"
            );
            assert!((aabb.max.y - aabb.min.y - s.height()).abs() < 1e-4, "{s:?}");
        }
        assert!(Stance::Prone.visibility() < Stance::Crouch.visibility());
    }
}
