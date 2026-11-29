//! Pose dal codice (ADR 0066): accovacciato, sdraiato, a galla, bracciata, seduto e a letto.
//!
//! I personaggi hanno solo le clip del pacchetto CC0 (camminare, correre, saltare…): niente nuoto,
//! niente accovacciarsi. Le pose nuove nascono qui, girando le ossa sopra la clip in corso, dopo le
//! animazioni e prima che le trasformazioni si propaghino, come `villagers::bend_spear_arms`.
//!
//! Lo spazio delle pose è quello del modello (il figlio `CharacterModel` del corpo, prima del suo giro
//! di 180°): +Y in alto, +Z davanti al personaggio, +X alla sua sinistra. Due operazioni:
//! - `Turn`: ruota l'osso (e ciò che porta) attorno a un asse del modello passante per la giuntura;
//! - `Aim`: gira l'osso finché punta verso una direzione del modello (si può ripetere senza
//!   accumulare: serve a chi dorme, la cui clip è quasi ferma).
//! - `Shift`: sposta l'osso (il bacino) nello spazio del modello.
//!
//! Ogni posa entra ed esce in [`BLEND_SECS`]; quelle cicliche (bracciata, strisciare) avanzano con la
//! velocità del corpo.

use crate::animation::Animator;
use bevy::prelude::*;
use std::f32::consts::{PI, TAU};

/// Durata (s) della dissolvenza fra una posa e l'altra.
pub const BLEND_SECS: f32 = 0.2;

/// Posa di un personaggio.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum PoseKind {
    #[default]
    None,
    /// Accovacciato (fermo o in cammino: la clip di camminata resta sotto).
    Crouch,
    /// Sdraiato a pancia in giù; strisciando le braccia e le gambe si muovono.
    Prone,
    /// In acqua profonda, fermo: dritto, braccia che remano e gambe che scalciano.
    Tread,
    /// Nuoto a stile libero: il corpo è disteso sull'acqua (lo inclina `player::facing`).
    Swim,
    /// Seduto su una panchina.
    Sit,
    /// A letto: supino, gambe e braccia dritte e parallele.
    Sleep,
}

impl PoseKind {
    /// La posa usa solo operazioni che si possono ripetere (vale anche se la clip è ferma).
    fn idempotent(self) -> bool {
        matches!(self, PoseKind::Sleep)
    }
}

/// Stato della posa sul corpo del personaggio.
#[derive(Component, Default, Debug)]
pub struct Pose {
    /// Posa voluta.
    pub want: PoseKind,
    /// Velocità del corpo (m/s), per le pose cicliche.
    pub speed: f32,
    current: PoseKind,
    weight: f32,
    phase: f32,
}

impl Pose {
    /// Posa in corso (quella voluta dopo la dissolvenza).
    pub fn current(&self) -> PoseKind {
        self.current
    }

    /// Avanza dissolvenza e fase.
    pub fn step(&mut self, dt: f32) {
        let rate = dt / BLEND_SECS;
        if self.want != self.current {
            self.weight -= rate;
            if self.weight <= 0.0 || self.current == PoseKind::None {
                self.weight = 0.0;
                self.current = self.want;
                self.phase = 0.0;
            }
        } else if self.current != PoseKind::None {
            self.weight = (self.weight + rate).min(1.0);
        }
        // Una bracciata ogni 1,5 m circa; anche da fermi in acqua si rema piano.
        let cycle = match self.current {
            PoseKind::Swim => 0.55 + self.speed * 0.45,
            PoseKind::Tread => 0.7,
            PoseKind::Prone => self.speed * 1.6,
            _ => 0.0,
        };
        self.phase = (self.phase + cycle * dt * TAU) % TAU;
    }
}

/// Un'operazione sulle ossa.
#[derive(Clone, Copy, Debug)]
pub enum Op {
    Turn(Bone, Vec3, f32),
    Aim(Bone, Vec3),
    Shift(Bone, Vec3),
}

/// Ossa che le pose muovono (nomi del file del modello).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Bone {
    Pelvis,
    Spine1,
    Spine2,
    Spine3,
    Neck,
    Head,
    UpperArmL,
    UpperArmR,
    LowerArmL,
    LowerArmR,
    HandL,
    HandR,
    ThighL,
    ThighR,
    CalfL,
    CalfR,
    FootL,
    FootR,
}

impl Bone {
    const ALL: [Bone; 18] = [
        Bone::Pelvis,
        Bone::Spine1,
        Bone::Spine2,
        Bone::Spine3,
        Bone::Neck,
        Bone::Head,
        Bone::UpperArmL,
        Bone::UpperArmR,
        Bone::LowerArmL,
        Bone::LowerArmR,
        Bone::HandL,
        Bone::HandR,
        Bone::ThighL,
        Bone::ThighR,
        Bone::CalfL,
        Bone::CalfR,
        Bone::FootL,
        Bone::FootR,
    ];

    fn name(self) -> &'static str {
        match self {
            Bone::Pelvis => "pelvis",
            Bone::Spine1 => "spine_01",
            Bone::Spine2 => "spine_02",
            Bone::Spine3 => "spine_03",
            Bone::Neck => "neck_01",
            Bone::Head => "Head",
            Bone::UpperArmL => "upperarm_l",
            Bone::UpperArmR => "upperarm_r",
            Bone::LowerArmL => "lowerarm_l",
            Bone::LowerArmR => "lowerarm_r",
            Bone::HandL => "hand_l",
            Bone::HandR => "hand_r",
            Bone::ThighL => "thigh_l",
            Bone::ThighR => "thigh_r",
            Bone::CalfL => "calf_l",
            Bone::CalfR => "calf_r",
            Bone::FootL => "foot_l",
            Bone::FootR => "foot_r",
        }
    }

    /// L'osso figlio verso cui l'osso «punta» (per `Aim`).
    fn child_name(self) -> Option<&'static str> {
        Some(match self {
            Bone::Spine1 => "spine_02",
            Bone::Spine2 => "spine_03",
            Bone::Spine3 => "neck_01",
            Bone::Neck => "Head",
            Bone::UpperArmL => "lowerarm_l",
            Bone::UpperArmR => "lowerarm_r",
            Bone::LowerArmL => "hand_l",
            Bone::LowerArmR => "hand_r",
            Bone::HandL => "middle_01_l",
            Bone::HandR => "middle_01_r",
            Bone::ThighL => "calf_l",
            Bone::ThighR => "calf_r",
            Bone::CalfL => "foot_l",
            Bone::CalfR => "foot_r",
            Bone::FootL => "ball_l",
            Bone::FootR => "ball_r",
            _ => return None,
        })
    }
}

/// Le ossa di un modello, trovate una volta.
#[derive(Component)]
pub struct Rig {
    model: Entity,
    bones: [Option<(Entity, Option<Entity>)>; 18],
}

impl Rig {
    fn bone(&self, b: Bone) -> Option<(Entity, Option<Entity>)> {
        self.bones[Bone::ALL.iter().position(|x| *x == b)?]
    }
}

const X: Vec3 = Vec3::X;
const DEG: f32 = PI / 180.0;

/// Le due parti del corpo: sinistra (+X) e destra (−X), con l'osso giusto.
fn sides() -> [(f32, Bone, Bone, Bone, Bone, Bone, Bone); 2] {
    [
        (
            1.0,
            Bone::UpperArmL,
            Bone::LowerArmL,
            Bone::ThighL,
            Bone::CalfL,
            Bone::FootL,
            Bone::HandL,
        ),
        (
            -1.0,
            Bone::UpperArmR,
            Bone::LowerArmR,
            Bone::ThighR,
            Bone::CalfR,
            Bone::FootR,
            Bone::HandR,
        ),
    ]
}

/// Le operazioni di una posa alla fase `phase` (rad), in ordine dal bacino alle estremità.
pub fn ops(kind: PoseKind, phase: f32, moving: bool) -> Vec<Op> {
    let mut out = Vec::new();
    match kind {
        PoseKind::None => {}
        PoseKind::Crouch => {
            // Il bacino scende di 40 cm, il busto si piega in avanti, la testa guarda avanti; cosce in
            // avanti e ginocchia piegate tengono i piedi a terra.
            out.push(Op::Shift(Bone::Pelvis, Vec3::new(0.0, -0.40, -0.06)));
            out.push(Op::Turn(Bone::Spine1, X, 22.0 * DEG));
            out.push(Op::Turn(Bone::Neck, X, -18.0 * DEG));
            for (_, _, _, thigh, calf, foot, _) in sides() {
                out.push(Op::Turn(thigh, X, -70.0 * DEG));
                out.push(Op::Turn(calf, X, 110.0 * DEG));
                out.push(Op::Turn(foot, X, -40.0 * DEG));
            }
        }
        PoseKind::Prone => {
            // Il corpo è già disteso (lo inclina `player::facing`): qui la testa guarda avanti, gli
            // avambracci poggiano a terra davanti al petto, le gambe restano distese. Strisciando,
            // braccia e gambe avanzano a turno.
            out.push(Op::Turn(Bone::Neck, X, -40.0 * DEG));
            out.push(Op::Turn(Bone::Head, X, -30.0 * DEG));
            for (s, upper, lower, thigh, calf, ..) in sides() {
                let k = if moving {
                    (phase + s * PI / 2.0).sin()
                } else {
                    0.0
                };
                out.push(Op::Aim(upper, Vec3::new(s * 0.3, 0.45 + 0.2 * k, 0.55)));
                out.push(Op::Aim(lower, Vec3::new(-s * 0.15, 1.0, 0.05)));
                out.push(Op::Aim(
                    thigh,
                    Vec3::new(s * (0.15 - 0.2 * k.min(0.0)), -1.0, 0.0),
                ));
                out.push(Op::Aim(calf, Vec3::new(s * 0.12, -1.0, -0.25 * k.max(0.0))));
            }
        }
        PoseKind::Tread => {
            // Dritto nell'acqua fino al mento: le braccia remano davanti, le gambe pedalano.
            for (s, upper, lower, thigh, calf, ..) in sides() {
                let a = phase + if s > 0.0 { 0.0 } else { PI };
                out.push(Op::Aim(
                    upper,
                    Vec3::new(s * 0.8, -0.25, 0.55 + 0.2 * a.sin()),
                ));
                out.push(Op::Aim(lower, Vec3::new(s * 0.25 * a.cos(), -0.05, 1.0)));
                out.push(Op::Aim(
                    thigh,
                    Vec3::new(s * 0.15, -0.9, 0.3 + 0.3 * a.sin()),
                ));
                out.push(Op::Aim(
                    calf,
                    Vec3::new(s * 0.1, -0.9, -0.35 + 0.3 * a.cos()),
                ));
            }
        }
        PoseKind::Swim => {
            // Stile libero, con il corpo disteso: il braccio va avanti, giù nell'acqua, indietro
            // lungo il fianco e torna sopra; l'altro mezzo giro dopo. Le gambe battono.
            out.push(Op::Turn(Bone::Neck, X, -35.0 * DEG));
            for (s, upper, lower, thigh, calf, ..) in sides() {
                let a = phase + if s > 0.0 { 0.0 } else { PI };
                let dir = Vec3::new(s * 0.18, a.cos(), a.sin());
                out.push(Op::Aim(upper, dir));
                out.push(Op::Aim(
                    lower,
                    dir + Vec3::new(0.0, 0.0, -0.25 * a.sin().max(0.0)),
                ));
                let kick = (2.0 * phase + s * PI / 2.0).sin();
                out.push(Op::Aim(thigh, Vec3::new(s * 0.1, -1.0, 0.22 * kick)));
                out.push(Op::Aim(calf, Vec3::new(s * 0.1, -1.0, 0.1 * kick - 0.12)));
            }
        }
        PoseKind::Sit => {
            // Seduti: il bacino scende sulla seduta, cosce in avanti, gambe giù, mani sulle cosce.
            out.push(Op::Shift(Bone::Pelvis, Vec3::new(0.0, -0.42, -0.05)));
            out.push(Op::Turn(Bone::Spine1, X, 6.0 * DEG));
            for (_, upper, lower, thigh, calf, foot, _) in sides() {
                out.push(Op::Turn(thigh, X, -88.0 * DEG));
                out.push(Op::Turn(calf, X, 88.0 * DEG));
                out.push(Op::Turn(foot, X, 0.0));
                out.push(Op::Turn(upper, X, -28.0 * DEG));
                out.push(Op::Turn(lower, X, -45.0 * DEG));
            }
        }
        PoseKind::Sleep => {
            // A letto: schiena distesa, gambe dritte e parallele, braccia lungo il corpo
            // (segnalazione 2026-11-28_20-50-45: dormivano come se stessero in piedi).
            for b in [Bone::Spine1, Bone::Spine2, Bone::Spine3, Bone::Neck] {
                out.push(Op::Aim(b, Vec3::Y));
            }
            for (s, upper, lower, thigh, calf, foot, hand) in sides() {
                out.push(Op::Aim(upper, Vec3::new(s * 0.22, -1.0, 0.0)));
                out.push(Op::Aim(lower, Vec3::new(s * 0.12, -1.0, 0.08)));
                out.push(Op::Aim(hand, Vec3::new(s * 0.05, -1.0, 0.1)));
                out.push(Op::Aim(thigh, Vec3::new(s * 0.07, -1.0, 0.0)));
                out.push(Op::Aim(calf, Vec3::new(s * 0.07, -1.0, 0.0)));
                out.push(Op::Aim(foot, Vec3::new(0.0, -0.35, 1.0)));
            }
        }
    }
    out
}

/// Rotazione nello spazio del modello di un osso: prodotto delle rotazioni locali dalla radice del
/// modello in giù.
fn model_rotation(
    mut e: Entity,
    model: Entity,
    locals: &Query<&mut Transform>,
    parents: &Query<&ChildOf>,
) -> Quat {
    let mut chain = Vec::with_capacity(8);
    while e != model {
        let Ok(p) = parents.get(e) else {
            break;
        };
        chain.push(e);
        e = p.parent();
    }
    chain
        .iter()
        .rev()
        .filter_map(|b| locals.get(*b).ok())
        .fold(Quat::IDENTITY, |acc, t| acc * t.rotation)
}

/// Sistema: trova le ossa dei personaggi appena pronti.
pub fn build_rigs(
    mut commands: Commands,
    bodies: Query<(Entity, &Animator), Without<Rig>>,
    children: Query<&Children>,
    names: Query<&Name>,
) {
    for (body, animator) in &bodies {
        let model = animator.model;
        let mut found: [Option<(Entity, Option<Entity>)>; 18] = [None; 18];
        let by_name = |name: &str| {
            children
                .iter_descendants(model)
                .find(|e| names.get(*e).is_ok_and(|n| n.as_str() == name))
        };
        for (i, b) in Bone::ALL.iter().enumerate() {
            if let Some(e) = by_name(b.name()) {
                found[i] = Some((e, b.child_name().and_then(by_name)));
            }
        }
        let count = found.iter().filter(|b| b.is_some()).count();
        debug!("[POSE] {count} ossa su {} per {body:?}", Bone::ALL.len());
        if count > 0 {
            // `try_insert`: un cambio di regione può aver già tolto il personaggio (prima era un
            // panic tornando sull'isola dal continente).
            commands.entity(body).try_insert((
                Rig {
                    model,
                    bones: found,
                },
                Pose::default(),
            ));
        }
    }
}

/// Sistema: chi è disteso a letto prende la posa del sonno.
#[allow(clippy::type_complexity)]
pub fn sleepers(
    mut bodies: Query<
        (&GlobalTransform, &mut Pose),
        (
            Without<crate::player::Player>,
            // La figura del giocatore ha la sua posa (`stance::player_pose`): sdraiata è distesa ma
            // non dorme.
            Without<crate::player::PlayerVisual>,
            Without<crate::combat::EnemyHealth>,
        ),
    >,
) {
    for (g, mut pose) in &mut bodies {
        pose.want = if g.up().y < 0.5 {
            PoseKind::Sleep
        } else {
            PoseKind::None
        };
    }
}

/// Sistema (PostUpdate, dopo le animazioni): avanza le pose e gira le ossa.
pub fn apply_poses(
    time: Res<Time>,
    mut bodies: Query<(&Rig, &mut Pose, &Animator)>,
    mut locals: Query<&mut Transform>,
    parents: Query<&ChildOf>,
) {
    let dt = time.delta_secs();
    for (rig, mut pose, animator) in &mut bodies {
        pose.step(dt);
        if pose.current == PoseKind::None || pose.weight <= 0.0 {
            continue;
        }
        // `Turn` e `Shift` si sommano a ciò che la clip ha appena scritto: con la clip ferma (lontano
        // dalla camera) si accumulerebbero. Lì restano solo le pose idempotenti.
        if animator.paused() && !pose.current.idempotent() {
            continue;
        }
        let w = pose.weight;
        for op in ops(pose.current, pose.phase, pose.speed > 0.3) {
            let (bone, child) = match op {
                Op::Turn(b, ..) | Op::Aim(b, _) | Op::Shift(b, _) => match rig.bone(b) {
                    Some(x) => x,
                    None => continue,
                },
            };
            let Ok(parent) = parents.get(bone).map(ChildOf::parent) else {
                continue;
            };
            let parent_rot = model_rotation(parent, rig.model, &locals, &parents);
            match op {
                Op::Shift(_, offset) => {
                    if let Ok(mut t) = locals.get_mut(bone) {
                        t.translation += parent_rot.inverse() * (offset * w);
                    }
                }
                Op::Turn(_, axis, angle) => {
                    let r = Quat::from_axis_angle(axis, angle * w);
                    if let Ok(mut t) = locals.get_mut(bone) {
                        t.rotation = parent_rot.inverse() * r * parent_rot * t.rotation;
                    }
                }
                Op::Aim(_, target) => {
                    let Some(child) = child else {
                        continue;
                    };
                    let Ok(offset) = locals.get(child).map(|t| t.translation) else {
                        continue;
                    };
                    let Ok(local) = locals.get(bone).map(|t| t.rotation) else {
                        continue;
                    };
                    let now = (parent_rot * local * offset).normalize_or_zero();
                    let want = target.normalize_or_zero();
                    if now == Vec3::ZERO || want == Vec3::ZERO {
                        continue;
                    }
                    let r = Quat::IDENTITY.slerp(Quat::from_rotation_arc(now, want), w);
                    if let Ok(mut t) = locals.get_mut(bone) {
                        t.rotation = parent_rot.inverse() * r * parent_rot * t.rotation;
                    }
                }
            }
        }
    }
}

pub fn plugin(app: &mut App) {
    app.add_systems(Update, (build_rigs, sleepers)).add_systems(
        PostUpdate,
        apply_poses
            .after(bevy::app::AnimationSystems)
            .before(bevy::transform::TransformSystems::Propagate),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn poses_fade_in_and_switch_through_none() {
        let mut p = Pose {
            want: PoseKind::Crouch,
            ..default()
        };
        p.step(0.05);
        assert_eq!(p.current(), PoseKind::Crouch);
        for _ in 0..10 {
            p.step(0.05);
        }
        assert!((p.weight - 1.0).abs() < 1e-5);
        // Cambiando posa, la vecchia sfuma prima di lasciare il posto alla nuova.
        p.want = PoseKind::Prone;
        p.step(0.05);
        assert_eq!(p.current(), PoseKind::Crouch);
        for _ in 0..10 {
            p.step(0.05);
        }
        assert_eq!(p.current(), PoseKind::Prone);
    }

    #[test]
    fn every_pose_moves_both_sides_alike() {
        for kind in [
            PoseKind::Crouch,
            PoseKind::Prone,
            PoseKind::Tread,
            PoseKind::Swim,
            PoseKind::Sit,
            PoseKind::Sleep,
        ] {
            let ops = ops(kind, 0.3, true);
            let count = |b: Bone| {
                ops.iter()
                    .filter(|o| matches!(o, Op::Turn(x, ..) | Op::Aim(x, _) | Op::Shift(x, _) if *x == b))
                    .count()
            };
            assert_eq!(count(Bone::ThighL), count(Bone::ThighR), "{kind:?}");
            assert_eq!(count(Bone::UpperArmL), count(Bone::UpperArmR), "{kind:?}");
            assert!(!ops.is_empty(), "{kind:?}");
        }
    }

    #[test]
    fn sleepers_lie_with_parallel_straight_legs() {
        // A letto le cosce puntano lungo il corpo, appena aperte, e sono simmetriche.
        let ops = ops(PoseKind::Sleep, 0.0, false);
        let aim = |b: Bone| {
            ops.iter().find_map(|o| match o {
                Op::Aim(x, d) if *x == b => Some(*d),
                _ => None,
            })
        };
        let (l, r) = (aim(Bone::ThighL).unwrap(), aim(Bone::ThighR).unwrap());
        assert!((l.x + r.x).abs() < 1e-5 && l.y < -0.9 && r.y < -0.9);
        assert!(PoseKind::Sleep.idempotent());
    }
}
