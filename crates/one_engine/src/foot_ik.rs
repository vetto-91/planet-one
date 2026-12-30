//! **Foot & Pelvis Inverse Kinematics (IK)** analitica a 2 ossa in tempo reale per OneEngine.
//!
//! Pianta i piedi dei personaggi su gradini, pendii, rocce e pavimentazioni irregolari:
//! 1. Lancia un raggio verticale per ciascuna caviglia (`foot_l` / `foot_r`) tramite `SpatialQuery`.
//! 2. Abbassa morbidamente il bacino (`pelvis`) della differenza del piede più basso per evitare
//!    iper-estensione del ginocchio in discesa o sulle scale.
//! 3. Risolve analiticamente il triangolo coscia-polpaccio (`thigh` + `calf`) con la legge dei coseni
//!    e orienta la caviglia alla normale del terreno entro limiti anatomici realistici (±28°).

use crate::ecs::storage::Entity;
use crate::ecs::{Component, Query, Res, With};
use crate::math::{Affine3A, Dir3, Quat, Vec3};
use crate::physics::{Collider, SpatialQuery, SpatialQueryFilter};
use crate::render::Camera3d;
use crate::time::Time;
use crate::transform::{ChildOf, GlobalTransform, InheritedVisibility, Transform};

/// Altezza della suola sotto l'osso `foot_l` / `foot_r` nello scheletro dei personaggi (m).
const ANKLE_HEIGHT: f32 = 0.085;
/// Raggio massimo di adattamento verticale dei piedi su gradini e pendii (m).
const MAX_FOOT_OFFSET: f32 = 0.36;
/// Distanza massima dalla camera oltre cui il Foot-IK si spegne a costo zero (m).
const FOOT_IK_MAX_DIST_SQ: f32 = 26.0 * 26.0;

#[derive(Clone, Debug)]
pub struct FootIkRig {
    pub pelvis: Entity,
    pub pelvis_rest_pos: Vec3,
    /// `[thigh_l, calf_l, foot_l]`
    pub left_leg: [Entity; 3],
    /// `[thigh_r, calf_r, foot_r]`
    pub right_leg: [Entity; 3],
    pub smoothed_pelvis_drop: f32,
    pub smoothed_foot_offset: [f32; 2],
    pub smoothed_foot_normal: [Vec3; 2],
    pub weight: f32,
    pub prev_root_pos: Option<Vec3>,
}

impl Component for FootIkRig {}

impl FootIkRig {
    pub fn new(
        pelvis: Entity,
        pelvis_rest_pos: Vec3,
        left_leg: [Entity; 3],
        right_leg: [Entity; 3],
    ) -> Self {
        Self {
            pelvis,
            pelvis_rest_pos,
            left_leg,
            right_leg,
            smoothed_pelvis_drop: 0.0,
            smoothed_foot_offset: [0.0; 2],
            smoothed_foot_normal: [Vec3::Y; 2],
            weight: 0.0,
            prev_root_pos: None,
        }
    }
}

/// Calcola l'Affine3A nello spazio mondo risalendo la catena `ChildOf` con i `Transform` locali
/// appena scritti dall'animazione (prima di `TransformSystems::Propagate`).
fn live_world_affine(
    mut entity: Entity,
    locals: &Query<&mut Transform>,
    parents: &Query<&ChildOf>,
) -> Affine3A {
    let mut chain = [Entity::PLACEHOLDER; 16];
    let mut len = 0usize;
    while len < chain.len() {
        chain[len] = entity;
        len += 1;
        let Ok(p) = parents.get(entity) else {
            break;
        };
        entity = p.parent();
    }
    let mut acc = Affine3A::IDENTITY;
    for &e in chain[..len].iter().rev() {
        if let Ok(t) = locals.get(e) {
            acc *= t.compute_affine();
        }
    }
    acc
}

/// Risolve l'IK a 2 segmenti (`hip -> knee -> ankle`) orientando l'anca e piegando il ginocchio
/// nel piano definito dalla direzione corrente del ginocchio (`pole_dir`), preservando la torsione.
#[allow(clippy::too_many_arguments)]
fn apply_two_bone_leg_ik(
    leg: [Entity; 3],
    target_ankle_world: Vec3,
    ground_normal_world: Vec3,
    pole_world: Vec3,
    ik_weight: f32,
    locals: &mut Query<&mut Transform>,
    parents: &Query<&ChildOf>,
) {
    let [thigh, calf, foot] = leg;
    let Ok(thigh_parent) = parents.get(thigh).map(ChildOf::parent) else {
        return;
    };

    let parent_aff = live_world_affine(thigh_parent, locals, parents);
    let Ok(thigh_local) = locals.get(thigh).copied() else {
        return;
    };
    let Ok(calf_local) = locals.get(calf).copied() else {
        return;
    };
    let Ok(foot_local) = locals.get(foot).copied() else {
        return;
    };

    let thigh_aff = parent_aff * thigh_local.compute_affine();
    let calf_aff = thigh_aff * calf_local.compute_affine();
    let foot_aff = calf_aff * foot_local.compute_affine();

    let hip_p: Vec3 = thigh_aff.translation.into();
    let knee_p: Vec3 = calf_aff.translation.into();
    let ankle_p: Vec3 = foot_aff.translation.into();

    if !hip_p.is_finite()
        || !knee_p.is_finite()
        || !ankle_p.is_finite()
        || !target_ankle_world.is_finite()
    {
        return;
    }

    let len_upper = hip_p.distance(knee_p);
    let len_lower = knee_p.distance(ankle_p);
    if !len_upper.is_finite() || !len_lower.is_finite() || len_upper < 0.05 || len_lower < 0.05 {
        return;
    }

    let cur_vec = ankle_p - hip_p;
    let cur_dist = cur_vec.length();
    let desired_vec = target_ankle_world - hip_p;
    // Evita lo schiocco completo del ginocchio lasciando il 99.2% di estensione massima.
    let max_reach = (len_upper + len_lower) * 0.992;
    let min_reach = ((len_upper - len_lower).abs() + 0.04).min(max_reach);
    let target_dist = desired_vec.length().clamp(min_reach, max_reach);

    if cur_dist < 0.05 || desired_vec.length_squared() < 1e-4 {
        return;
    }

    // 1. Angolo interno dell'anca tramite legge dei coseni prima e dopo.
    let cos_hip_cur = ((len_upper * len_upper + cur_dist.min(max_reach).powi(2)
        - len_lower * len_lower)
        / (2.0 * len_upper * cur_dist.min(max_reach)))
    .clamp(-1.0, 1.0);
    let cos_hip_new = ((len_upper * len_upper + target_dist * target_dist - len_lower * len_lower)
        / (2.0 * len_upper * target_dist))
        .clamp(-1.0, 1.0);

    let dir_to_ankle = desired_vec.normalize();
    // Piano anatomico di piega del ginocchio (proiezione del ginocchio animato / polo frontale).
    let raw_knee_offset =
        (knee_p - hip_p) - cur_vec.normalize() * (knee_p - hip_p).dot(cur_vec.normalize());
    let bend_normal = if raw_knee_offset.length_squared() > 1e-4 {
        dir_to_ankle
            .cross(raw_knee_offset.normalize())
            .try_normalize()
            .unwrap_or_else(|| dir_to_ankle.cross(pole_world).normalize_or(Vec3::X))
    } else {
        dir_to_ankle.cross(pole_world).normalize_or(Vec3::X)
    };

    let knee_forward_dir = bend_normal.cross(dir_to_ankle).normalize_or(pole_world);
    let hip_angle = cos_hip_new.acos();
    let new_knee_p =
        hip_p + (dir_to_ankle * hip_angle.cos() + knee_forward_dir * hip_angle.sin()) * len_upper;
    let _ = cos_hip_cur;

    // 2. Ruota la coscia in spazio mondo da `(knee_p - hip_p)` a `(new_knee_p - hip_p)`.
    let old_upper_dir = (knee_p - hip_p).normalize();
    let new_upper_dir = (new_knee_p - hip_p).normalize();
    let world_thigh_delta = Quat::IDENTITY.slerp(
        Quat::from_rotation_arc(old_upper_dir, new_upper_dir),
        ik_weight,
    );

    let (_, parent_world_rot, _) = parent_aff.to_scale_rotation_translation();
    let new_thigh_rot =
        (parent_world_rot.inverse() * world_thigh_delta * parent_world_rot * thigh_local.rotation)
            .normalize();
    if let Ok(mut t) = locals.get_mut(thigh) {
        t.rotation = new_thigh_rot;
    }

    // 3. Ricalcola la posa aggiornata del ginocchio e ruota il polpaccio verso `target_ankle_world`.
    let mut updated_thigh_local = thigh_local;
    updated_thigh_local.rotation = new_thigh_rot;
    let new_thigh_aff = parent_aff * updated_thigh_local.compute_affine();
    let new_calf_aff = new_thigh_aff * calf_local.compute_affine();
    let new_foot_aff = new_calf_aff * foot_local.compute_affine();

    let moved_knee_p: Vec3 = new_calf_aff.translation.into();
    let moved_ankle_p: Vec3 = new_foot_aff.translation.into();
    let old_lower_dir = (moved_ankle_p - moved_knee_p).normalize_or(Vec3::NEG_Y);
    let want_lower_dir = (target_ankle_world - moved_knee_p).normalize_or(old_lower_dir);
    let world_calf_delta = Quat::IDENTITY.slerp(
        Quat::from_rotation_arc(old_lower_dir, want_lower_dir),
        ik_weight,
    );

    let (_, thigh_world_rot, _) = new_thigh_aff.to_scale_rotation_translation();
    let new_calf_rot =
        (thigh_world_rot.inverse() * world_calf_delta * thigh_world_rot * calf_local.rotation)
            .normalize();
    if let Ok(mut t) = locals.get_mut(calf) {
        t.rotation = new_calf_rot;
    }

    // 4. Adatta l'inclinazione della caviglia alla pendenza del terreno (clampata a ±28°).
    let mut updated_calf_local = calf_local;
    updated_calf_local.rotation = new_calf_rot;
    let final_calf_aff = new_thigh_aff * updated_calf_local.compute_affine();
    let (_, calf_world_rot, _) = final_calf_aff.to_scale_rotation_translation();
    let (_, orig_foot_world_rot, _) = foot_aff.to_scale_rotation_translation();

    let slope_arc = Quat::from_rotation_arc(Vec3::Y, ground_normal_world.normalize_or(Vec3::Y));
    let (axis, angle) = slope_arc.normalize().to_axis_angle();
    let clamped_slope = if axis.is_finite() && angle.is_finite() {
        Quat::from_axis_angle(axis, angle.clamp(-0.49, 0.49))
    } else {
        Quat::IDENTITY
    };
    let target_foot_world_rot = (clamped_slope * orig_foot_world_rot).normalize();
    let blended_foot_world = orig_foot_world_rot.slerp(target_foot_world_rot, ik_weight * 0.85);
    if let Ok(mut t) = locals.get_mut(foot) {
        t.rotation = (calf_world_rot.inverse() * blended_foot_world).normalize();
    }
}

/// Sistema PostUpdate: adatta bacino, ginocchia e caviglie dei personaggi vicini al profilo del terreno.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn solve_character_foot_ik(
    time: Res<Time>,
    spatial: SpatialQuery,
    cameras: Query<&GlobalTransform, With<Camera3d>>,
    mut rigs: Query<(Entity, &mut FootIkRig, Option<&InheritedVisibility>)>,
    parents: Query<&ChildOf>,
    colliders: Query<(), With<Collider>>,
    mut locals: Query<&mut Transform>,
) {
    let dt = time.delta_secs().clamp(1.0 / 240.0, 0.1);
    let cam_pos = cameras
        .iter()
        .next()
        .map(GlobalTransform::translation)
        .unwrap_or(Vec3::ZERO);

    let smooth_k = (dt * 16.0).min(1.0);
    let pelvis_k = (dt * 11.0).min(1.0);

    for (model_root, mut rig, vis) in &mut rigs {
        if vis.is_some_and(|v| !v.get()) {
            continue;
        }
        let root_aff = live_world_affine(model_root, &locals, &parents);
        let root_pos: Vec3 = root_aff.translation.into();
        if root_pos.distance_squared(cam_pos) > FOOT_IK_MAX_DIST_SQ {
            rig.weight = 0.0;
            continue;
        }

        // Trova l'entità corpo con Collider antenata del modello (per escluderla dal raycast dei piedi).
        let mut excluded = smallvec::SmallVec::<[Entity; 2]>::new();
        let mut cur = model_root;
        for _ in 0..4 {
            if colliders.contains(cur) {
                excluded.push(cur);
            }
            if let Ok(p) = parents.get(cur) {
                cur = p.parent();
            } else {
                break;
            }
        }
        let filter = SpatialQueryFilter::from_excluded_entities(excluded);

        // Verifica che il personaggio sia in piedi (non sdraiato, accovacciato profondo o a nuoto).
        let (_, root_rot, _) = root_aff.to_scale_rotation_translation();
        let root_up = root_rot * Vec3::Y;
        let pelvis_drop_from_pose = if let Ok(pt) = locals.get(rig.pelvis) {
            rig.pelvis_rest_pos.y - pt.translation.y
        } else {
            0.0
        };

        let speed = rig
            .prev_root_pos
            .map_or(0.0, |p| (root_pos - p).with_y(0.0).length() / dt);
        rig.prev_root_pos = Some(root_pos);

        // In scatto veloce o in pose speciali (accovacciato/seduto/a letto) il Foot-IK sfuma a zero.
        let upright = root_up.y > 0.85 && pelvis_drop_from_pose < 0.22;
        let speed_factor = (1.0 - ((speed - 2.6) / 3.2).clamp(0.0, 1.0)) * 0.95 + 0.05;
        let mut target_weight = if upright { speed_factor } else { 0.0 };

        // Posizione mondo attuale delle due caviglie dalla clip animata.
        let left_ankle_aff = live_world_affine(rig.left_leg[2], &locals, &parents);
        let right_ankle_aff = live_world_affine(rig.right_leg[2], &locals, &parents);
        let ankles = [
            Vec3::from(left_ankle_aff.translation),
            Vec3::from(right_ankle_aff.translation),
        ];

        let mut desired_offsets = [0.0f32; 2];
        let mut desired_normals = [Vec3::Y; 2];
        let mut any_hit = false;

        for side in 0..2 {
            let ankle = ankles[side];
            // Altezza del piede sopra la base del modello nella clip corrente (per rispettare l'alzata del passo).
            let swing_lift = (ankle.y - root_pos.y - ANKLE_HEIGHT).max(0.0);
            let ray_origin = Vec3::new(ankle.x, root_pos.y + 0.65, ankle.z);
            if let Some(hit) = spatial.cast_ray(
                ray_origin,
                Dir3::NEG_Y,
                0.65 + MAX_FOOT_OFFSET + 0.15,
                true,
                &filter,
            ) && hit.normal.y > 0.45
            {
                let ground_y = ray_origin.y - hit.distance;
                let diff = (ground_y - root_pos.y).clamp(-MAX_FOOT_OFFSET, MAX_FOOT_OFFSET);
                // Quando il piede è sollevato durante un passo (`swing_lift > 0.08`), riduce l'ancoraggio al suolo.
                let stance_phase = 1.0 - ((swing_lift - 0.03) / 0.14).clamp(0.0, 1.0);
                desired_offsets[side] = diff * stance_phase;
                desired_normals[side] =
                    Vec3::Y.lerp(hit.normal, stance_phase).normalize_or(Vec3::Y);
                any_hit = true;
            }
        }

        if !any_hit {
            target_weight = 0.0;
        }

        rig.weight += (target_weight - rig.weight) * smooth_k;
        if rig.weight < 0.01 {
            rig.smoothed_pelvis_drop *= 1.0 - pelvis_k;
            continue;
        }

        for side in 0..2 {
            rig.smoothed_foot_offset[side] +=
                (desired_offsets[side] - rig.smoothed_foot_offset[side]) * smooth_k;
            rig.smoothed_foot_normal[side] = rig.smoothed_foot_normal[side]
                .lerp(desired_normals[side], smooth_k)
                .normalize_or(Vec3::Y);
        }

        // Il bacino scende per accompagnare il piede più basso su scale o discese.
        let lowest_offset = rig.smoothed_foot_offset[0]
            .min(rig.smoothed_foot_offset[1])
            .min(0.0);
        rig.smoothed_pelvis_drop += (lowest_offset - rig.smoothed_pelvis_drop) * pelvis_k;

        if rig.smoothed_pelvis_drop.abs() > 1e-4
            && let Ok(pelvis_parent) = parents.get(rig.pelvis).map(ChildOf::parent)
        {
            let p_aff = live_world_affine(pelvis_parent, &locals, &parents);
            let (_, p_rot, _) = p_aff.to_scale_rotation_translation();
            let local_shift = p_rot.inverse() * (Vec3::Y * (rig.smoothed_pelvis_drop * rig.weight));
            if let Ok(mut pt) = locals.get_mut(rig.pelvis) {
                pt.translation += local_shift;
            }
        }

        // Nel modello glTF il personaggio guarda +Z locale (ruotato di PI sul corpo che guarda -Z).
        let char_forward = (root_rot * Vec3::Z).normalize_or(Vec3::Z);
        let w = rig.weight;

        let target_left = Vec3::new(
            ankles[0].x,
            ankles[0].y + rig.smoothed_foot_offset[0],
            ankles[0].z,
        );
        let target_right = Vec3::new(
            ankles[1].x,
            ankles[1].y + rig.smoothed_foot_offset[1],
            ankles[1].z,
        );

        apply_two_bone_leg_ik(
            rig.left_leg,
            target_left,
            rig.smoothed_foot_normal[0],
            char_forward,
            w,
            &mut locals,
            &parents,
        );
        apply_two_bone_leg_ik(
            rig.right_leg,
            target_right,
            rig.smoothed_foot_normal[1],
            char_forward,
            w,
            &mut locals,
            &parents,
        );
    }
}
