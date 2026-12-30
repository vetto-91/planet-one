//! Generatore procedurale deterministico dei modelli 3D animati `.glb` degli erbivori
//! (`assets/models/animals/cow.glb` e `assets/models/animals/sheep.glb`), con scheletro
//! quadrupede a 14 articolazioni e tutte le 6 clip richieste da `src/animals.rs`:
//! `["Death", "Idle", "Jump", "Run", "Walk", "WalkSlow"]`.
//!
//! 100% codice e geometria originali del progetto (GPLv3): nessun modello o animazione di terze parti.

use glam::{Mat4, Quat, Vec3, Vec4};
use serde_json::{Value, json};
use std::f32::consts::{FRAC_PI_2, PI, TAU};
use std::fs;
use std::path::Path;

const Q_ROOT: usize = 0;
const Q_PELVIS: usize = 1;
const Q_CHEST: usize = 2;
const Q_NECK: usize = 3;
const Q_HEAD: usize = 4;
const Q_TAIL: usize = 5;
const Q_FL_UP: usize = 6;
const Q_FL_LO: usize = 7;
const Q_FR_UP: usize = 8;
const Q_FR_LO: usize = 9;
const Q_BL_UP: usize = 10;
const Q_BL_LO: usize = 11;
const Q_BR_UP: usize = 12;
const Q_BR_LO: usize = 13;
const NUM_Q_JOINTS: usize = 14;

#[derive(Clone)]
struct QJoint {
    name: &'static str,
    parent: Option<usize>,
    translation: Vec3,
    rotation: Quat,
}

/// Costruisce lo scheletro quadrupede scalato di `inv_scale` (`1/0.3` per la mucca, `1/0.24` per la pecora)
/// così dopo il `Transform::from_scale(scale)` di `src/animals.rs` le misure nel mondo sono metriche 1:1.
fn quadruped_skeleton(is_cow: bool, inv_scale: f32) -> Vec<QJoint> {
    let down = Quat::from_rotation_z(PI);
    let s = inv_scale;
    if is_cow {
        // Mucca alpina adulta: altezza garrese ~1.34 m, groppa ~1.32 m, lunghezza tronco ~1.65 m.
        vec![
            QJoint {
                name: "root",
                parent: None,
                translation: Vec3::ZERO,
                rotation: Quat::IDENTITY,
            },
            QJoint {
                name: "pelvis",
                parent: Some(Q_ROOT),
                translation: Vec3::new(0.0, 1.04, -0.56) * s,
                rotation: Quat::IDENTITY,
            },
            QJoint {
                name: "chest",
                parent: Some(Q_PELVIS),
                translation: Vec3::new(0.0, 0.02, 1.06) * s,
                rotation: Quat::IDENTITY,
            },
            QJoint {
                name: "neck",
                parent: Some(Q_CHEST),
                translation: Vec3::new(0.0, 0.14, 0.28) * s,
                rotation: Quat::IDENTITY,
            },
            QJoint {
                name: "head",
                parent: Some(Q_NECK),
                translation: Vec3::new(0.0, 0.14, 0.30) * s,
                rotation: Quat::IDENTITY,
            },
            QJoint {
                name: "tail",
                parent: Some(Q_PELVIS),
                translation: Vec3::new(0.0, 0.14, -0.26) * s,
                rotation: down,
            },
            // Zampe anteriori (+Z, `y = 0.86 m` alla spalla -> `0.44` ginocchio -> `0.0` zoccolo)
            QJoint {
                name: "leg_fl_up",
                parent: Some(Q_CHEST),
                translation: Vec3::new(0.19, -0.18, 0.06) * s,
                rotation: down,
            },
            QJoint {
                name: "leg_fl_lo",
                parent: Some(Q_FL_UP),
                translation: Vec3::new(0.0, 0.44, 0.0) * s,
                rotation: Quat::IDENTITY,
            },
            QJoint {
                name: "leg_fr_up",
                parent: Some(Q_CHEST),
                translation: Vec3::new(-0.19, -0.18, 0.06) * s,
                rotation: down,
            },
            QJoint {
                name: "leg_fr_lo",
                parent: Some(Q_FR_UP),
                translation: Vec3::new(0.0, 0.44, 0.0) * s,
                rotation: Quat::IDENTITY,
            },
            // Zampe posteriori (-Z, `y = 0.90 m` all'anca -> `0.46` garretto -> `0.0` zoccolo)
            QJoint {
                name: "leg_bl_up",
                parent: Some(Q_PELVIS),
                translation: Vec3::new(0.20, -0.14, -0.04) * s,
                rotation: down,
            },
            QJoint {
                name: "leg_bl_lo",
                parent: Some(Q_BL_UP),
                translation: Vec3::new(0.0, 0.46, 0.0) * s,
                rotation: Quat::IDENTITY,
            },
            QJoint {
                name: "leg_br_up",
                parent: Some(Q_PELVIS),
                translation: Vec3::new(-0.20, -0.14, -0.04) * s,
                rotation: down,
            },
            QJoint {
                name: "leg_br_lo",
                parent: Some(Q_BR_UP),
                translation: Vec3::new(0.0, 0.46, 0.0) * s,
                rotation: Quat::IDENTITY,
            },
        ]
    } else {
        // Pecora lanosa: altezza dorso ~0.82 m, lunghezza ~1.22 m.
        vec![
            QJoint {
                name: "root",
                parent: None,
                translation: Vec3::ZERO,
                rotation: Quat::IDENTITY,
            },
            QJoint {
                name: "pelvis",
                parent: Some(Q_ROOT),
                translation: Vec3::new(0.0, 0.58, -0.34) * s,
                rotation: Quat::IDENTITY,
            },
            QJoint {
                name: "chest",
                parent: Some(Q_PELVIS),
                translation: Vec3::new(0.0, 0.02, 0.64) * s,
                rotation: Quat::IDENTITY,
            },
            QJoint {
                name: "neck",
                parent: Some(Q_CHEST),
                translation: Vec3::new(0.0, 0.12, 0.18) * s,
                rotation: Quat::IDENTITY,
            },
            QJoint {
                name: "head",
                parent: Some(Q_NECK),
                translation: Vec3::new(0.0, 0.12, 0.18) * s,
                rotation: Quat::IDENTITY,
            },
            QJoint {
                name: "tail",
                parent: Some(Q_PELVIS),
                translation: Vec3::new(0.0, 0.08, -0.20) * s,
                rotation: down,
            },
            QJoint {
                name: "leg_fl_up",
                parent: Some(Q_CHEST),
                translation: Vec3::new(0.13, -0.10, 0.04) * s,
                rotation: down,
            },
            QJoint {
                name: "leg_fl_lo",
                parent: Some(Q_FL_UP),
                translation: Vec3::new(0.0, 0.25, 0.0) * s,
                rotation: Quat::IDENTITY,
            },
            QJoint {
                name: "leg_fr_up",
                parent: Some(Q_CHEST),
                translation: Vec3::new(-0.13, -0.10, 0.04) * s,
                rotation: down,
            },
            QJoint {
                name: "leg_fr_lo",
                parent: Some(Q_FR_UP),
                translation: Vec3::new(0.0, 0.25, 0.0) * s,
                rotation: Quat::IDENTITY,
            },
            QJoint {
                name: "leg_bl_up",
                parent: Some(Q_PELVIS),
                translation: Vec3::new(0.14, -0.08, -0.02) * s,
                rotation: down,
            },
            QJoint {
                name: "leg_bl_lo",
                parent: Some(Q_BL_UP),
                translation: Vec3::new(0.0, 0.25, 0.0) * s,
                rotation: Quat::IDENTITY,
            },
            QJoint {
                name: "leg_br_up",
                parent: Some(Q_PELVIS),
                translation: Vec3::new(-0.14, -0.08, -0.02) * s,
                rotation: down,
            },
            QJoint {
                name: "leg_br_lo",
                parent: Some(Q_BR_UP),
                translation: Vec3::new(0.0, 0.25, 0.0) * s,
                rotation: Quat::IDENTITY,
            },
        ]
    }
}

fn bind_world(joints: &[QJoint]) -> Vec<Mat4> {
    let mut w = vec![Mat4::IDENTITY; joints.len()];
    for (i, j) in joints.iter().enumerate() {
        let local = Mat4::from_rotation_translation(j.rotation, j.translation);
        w[i] = match j.parent {
            Some(p) => w[p] * local,
            None => local,
        };
    }
    w
}

#[derive(Default)]
struct QMesh {
    pos: Vec<[f32; 3]>,
    nor: Vec<[f32; 3]>,
    uv: Vec<[f32; 2]>,
    joints: Vec<[u16; 4]>,
    weights: Vec<[f32; 4]>,
    idx: Vec<u32>,
}

#[derive(Clone, Copy)]
struct QWeight {
    j: [u16; 4],
    w: [f32; 4],
}

impl QWeight {
    fn one(b: usize) -> Self {
        Self {
            j: [b as u16, 0, 0, 0],
            w: [1.0, 0.0, 0.0, 0.0],
        }
    }
    fn two(b0: usize, w0: f32, b1: usize, w1: f32) -> Self {
        let s = (w0 + w1).max(1e-6);
        Self {
            j: [b0 as u16, b1 as u16, 0, 0],
            w: [w0 / s, w1 / s, 0.0, 0.0],
        }
    }
}

struct QRing {
    center: Vec3,
    right: Vec3,
    up_or_fwd: Vec3,
    r1: f32,
    r2: f32,
    weight: QWeight,
    v_coord: f32,
    lobe_amp: f32,
    lobe_freq: f32,
}

impl QMesh {
    fn add_loft(&mut self, rings: &[QRing], segs: usize, inv_scale: f32) {
        if rings.len() < 2 {
            return;
        }
        let base_v = self.pos.len();
        let stride = segs + 1;

        for (ri, ring) in rings.iter().enumerate() {
            for s in 0..=segs {
                let u_frac = s as f32 / segs as f32;
                let a = u_frac * TAU;
                let mod_r = 1.0 + ring.lobe_amp * (a * ring.lobe_freq + ri as f32 * 0.9).sin();
                let off = ring.right * (a.sin() * ring.r1 * mod_r)
                    + ring.up_or_fwd * (a.cos() * ring.r2 * mod_r);
                let p = (ring.center + off) * inv_scale;
                let n = (ring.right * (a.sin() / ring.r1.max(0.005))
                    + ring.up_or_fwd * (a.cos() / ring.r2.max(0.005)))
                .normalize_or(Vec3::Y);
                self.pos.push(p.to_array());
                self.nor.push(n.to_array());
                self.uv.push([u_frac * 2.0, ring.v_coord]);
                self.joints.push(ring.weight.j);
                self.weights.push(ring.weight.w);
            }
        }

        for r in 0..(rings.len() - 1) {
            let dir = rings[r + 1].center - rings[r].center;
            let orient = rings[r].up_or_fwd.cross(rings[r].right).dot(dir);
            for s in 0..segs {
                let i0 = (base_v + r * stride + s) as u32;
                let i1 = i0 + 1;
                let u0 = i0 + stride as u32;
                let u1 = u0 + 1;
                if orient >= 0.0 {
                    self.idx.extend_from_slice(&[i0, i1, u1, i0, u1, u0]);
                } else {
                    self.idx.extend_from_slice(&[i0, u1, i1, i0, u0, u1]);
                }
            }
        }

        // Chiusura dei due estremi.
        for (end_idx, is_end) in [(0usize, false), (rings.len() - 1, true)] {
            let rg = &rings[end_idx];
            let dir = if is_end {
                rings[end_idx].center - rings[end_idx - 1].center
            } else {
                rings[1].center - rings[0].center
            };
            let orient = rg.up_or_fwd.cross(rg.right).dot(dir);
            let n_cap = if is_end { dir } else { -dir }.normalize_or(Vec3::Z);
            let c_i = self.pos.len() as u32;
            self.pos.push((rg.center * inv_scale).to_array());
            self.nor.push(n_cap.to_array());
            self.uv.push([0.5, rg.v_coord]);
            self.joints.push(rg.weight.j);
            self.weights.push(rg.weight.w);
            let start = base_v + end_idx * stride;
            for s in 0..segs {
                let i0 = (start + s) as u32;
                let i1 = i0 + 1;
                let flip = (orient >= 0.0) ^ is_end;
                if !flip {
                    self.idx.extend_from_slice(&[c_i, i0, i1]);
                } else {
                    self.idx.extend_from_slice(&[c_i, i1, i0]);
                }
            }
        }

        self.smooth_normals(base_v, segs, rings.len());
    }

    #[allow(clippy::too_many_arguments)]
    fn add_blob(
        &mut self,
        center: Vec3,
        radii: Vec3,
        rot: Quat,
        weight: QWeight,
        lat: usize,
        lon: usize,
        wool_amp: f32,
        inv_scale: f32,
    ) {
        let base_v = self.pos.len();
        let stride = lon + 1;
        let rx = rot * Vec3::X;
        let ry = rot * Vec3::Y;
        let rz = rot * Vec3::Z;

        for la in 0..=lat {
            let vf = la as f32 / lat as f32;
            let phi = (vf - 0.5) * PI;
            let (sp, cp) = phi.sin_cos();
            for lo in 0..=lon {
                let uf = lo as f32 / lon as f32;
                let th = uf * TAU;
                let unit = Vec3::new(th.sin() * cp, sp, th.cos() * cp);
                let puff = 1.0
                    + wool_amp
                        * ((th * 5.0 + phi * 4.0).sin() * 0.6 + (th * 9.0 - phi * 7.0).cos() * 0.4);
                let local = unit * radii * puff;
                let p = (center + rx * local.x + ry * local.y + rz * local.z) * inv_scale;
                self.pos.push(p.to_array());
                self.nor.push((rot * unit).normalize_or(Vec3::Y).to_array());
                self.uv.push([uf * 2.0, 1.0 - vf]);
                self.joints.push(weight.j);
                self.weights.push(weight.w);
            }
        }
        for la in 0..lat {
            for lo in 0..lon {
                let i0 = (base_v + la * stride + lo) as u32;
                let i1 = i0 + 1;
                let u0 = i0 + stride as u32;
                let u1 = u0 + 1;
                self.idx.extend_from_slice(&[i0, i1, u1, i0, u1, u0]);
            }
        }
        self.smooth_normals(base_v, lon, lat + 1);
    }

    fn smooth_normals(&mut self, base_v: usize, segs: usize, num_rings: usize) {
        let total = self.pos.len();
        let mut acc = vec![Vec3::ZERO; total - base_v];
        for &[ia_u, ib_u, ic_u] in self.idx.as_chunks::<3>().0 {
            let (ia, ib, ic) = (ia_u as usize, ib_u as usize, ic_u as usize);
            if ia < base_v || ib < base_v || ic < base_v {
                continue;
            }
            let a = Vec3::from_array(self.pos[ia]);
            let b = Vec3::from_array(self.pos[ib]);
            let c = Vec3::from_array(self.pos[ic]);
            let fnor = (b - a).cross(c - a);
            acc[ia - base_v] += fnor;
            acc[ib - base_v] += fnor;
            acc[ic - base_v] += fnor;
        }
        let stride = segs + 1;
        for r in 0..num_rings {
            let first = r * stride;
            let last = first + segs;
            if last < acc.len() {
                let m = acc[first] + acc[last];
                acc[first] = m;
                acc[last] = m;
            }
        }
        for (i, n) in acc.into_iter().enumerate() {
            self.nor[base_v + i] = n.normalize_or(Vec3::Y).to_array();
        }
    }
}

fn build_cow_meshes(inv_scale: f32) -> Vec<(QMesh, [f32; 4], f32)> {
    // 0: manto bruno castano, 1: pezzature bianco-crema + mammella, 2: muso rosato, 3: corna avorio, 4: zoccoli/occhi scuri.
    let mut brown = QMesh::default();
    let mut cream = QMesh::default();
    let mut pink = QMesh::default();
    let mut horn = QMesh::default();
    let mut dark = QMesh::default();

    // Tronco anatomico della mucca (groppa -> ventre -> cassa toracica -> garrese -> giogaia).
    let torso_slices = [
        (-0.82, 1.08, 0.14, 0.16, QWeight::one(Q_PELVIS)),
        (-0.68, 1.11, 0.27, 0.25, QWeight::one(Q_PELVIS)),
        (
            -0.38,
            1.08,
            0.31,
            0.29,
            QWeight::two(Q_PELVIS, 0.75, Q_CHEST, 0.25),
        ),
        (
            0.00,
            1.05,
            0.34,
            0.33,
            QWeight::two(Q_PELVIS, 0.40, Q_CHEST, 0.60),
        ),
        (0.36, 1.07, 0.31, 0.33, QWeight::one(Q_CHEST)),
        (
            0.62,
            1.10,
            0.24,
            0.29,
            QWeight::two(Q_CHEST, 0.75, Q_NECK, 0.25),
        ),
        (
            0.84,
            1.18,
            0.17,
            0.22,
            QWeight::two(Q_CHEST, 0.25, Q_NECK, 0.75),
        ),
        (
            1.02,
            1.27,
            0.14,
            0.17,
            QWeight::two(Q_NECK, 0.60, Q_HEAD, 0.40),
        ),
    ];
    let t_rings: Vec<QRing> = torso_slices
        .iter()
        .enumerate()
        .map(|(i, &(z, y, rx, ry, w))| QRing {
            center: Vec3::new(0.0, y, z),
            right: Vec3::X,
            up_or_fwd: Vec3::Y,
            r1: rx,
            r2: ry,
            weight: w,
            v_coord: i as f32 * 0.35,
            lobe_amp: 0.03,
            lobe_freq: 3.0,
        })
        .collect();
    brown.add_loft(&t_rings, 18, inv_scale);

    // Fascia pezzata bianco-crema sul fianco/ventre tipica delle razze pezzate alpine.
    cream.add_blob(
        Vec3::new(0.0, 1.05, -0.02),
        Vec3::new(0.348, 0.31, 0.26),
        Quat::from_rotation_z(0.08),
        QWeight::two(Q_PELVIS, 0.45, Q_CHEST, 0.55),
        12,
        16,
        0.03,
        inv_scale,
    );

    // Mammella rosata sotto il ventre posteriore.
    pink.add_blob(
        Vec3::new(0.0, 0.76, -0.36),
        Vec3::new(0.13, 0.11, 0.15),
        Quat::IDENTITY,
        QWeight::one(Q_PELVIS),
        8,
        12,
        0.0,
        inv_scale,
    );

    // Testa allungata della mucca inclinata in avanti con fronte bianca, muso largo rosato, orecchie e corna ricurve.
    let head_slices = [
        (Vec3::new(0.0, 1.35, 1.03), 0.145, 0.155),
        (Vec3::new(0.0, 1.28, 1.18), 0.135, 0.135),
        (Vec3::new(0.0, 1.19, 1.33), 0.105, 0.105),
    ];
    let h_rings: Vec<QRing> = head_slices
        .iter()
        .enumerate()
        .map(|(i, &(c, rx, ry))| QRing {
            center: c,
            right: Vec3::X,
            up_or_fwd: Vec3::Y,
            r1: rx,
            r2: ry,
            weight: QWeight::one(Q_HEAD),
            v_coord: i as f32 * 0.4,
            lobe_amp: 0.02,
            lobe_freq: 4.0,
        })
        .collect();
    brown.add_loft(&h_rings, 14, inv_scale);

    // Stella bianca sulla fronte e musello umido rosato sulla punta.
    cream.add_blob(
        Vec3::new(0.0, 1.33, 1.15),
        Vec3::new(0.068, 0.085, 0.095),
        Quat::from_rotation_x(0.45),
        QWeight::one(Q_HEAD),
        8,
        10,
        0.0,
        inv_scale,
    );
    pink.add_blob(
        Vec3::new(0.0, 1.15, 1.38),
        Vec3::new(0.102, 0.082, 0.075),
        Quat::from_rotation_x(0.35),
        QWeight::one(Q_HEAD),
        10,
        12,
        0.0,
        inv_scale,
    );

    // Occhi, narici scolpite, orecchie laterali e corna incurvate verso l'alto.
    for side in [-1.0f32, 1.0] {
        dark.add_blob(
            Vec3::new(side * 0.045, 1.165, 1.445),
            Vec3::new(0.017, 0.013, 0.012),
            Quat::from_rotation_z(-side * 0.35),
            QWeight::one(Q_HEAD),
            6,
            8,
            0.0,
            inv_scale,
        );
        dark.add_blob(
            Vec3::new(side * 0.128, 1.31, 1.16),
            Vec3::new(0.022, 0.024, 0.024),
            Quat::IDENTITY,
            QWeight::one(Q_HEAD),
            8,
            10,
            0.0,
            inv_scale,
        );
        brown.add_blob(
            Vec3::new(side * 0.21, 1.34, 1.05),
            Vec3::new(0.095, 0.038, 0.045),
            Quat::from_rotation_z(-side * 0.25) * Quat::from_rotation_y(-side * 0.22),
            QWeight::one(Q_HEAD),
            8,
            10,
            0.0,
            inv_scale,
        );
        let horn_rings = [
            (Vec3::new(side * 0.11, 1.44, 1.04), 0.034),
            (Vec3::new(side * 0.20, 1.49, 1.06), 0.025),
            (Vec3::new(side * 0.24, 1.57, 1.11), 0.015),
            (Vec3::new(side * 0.22, 1.63, 1.15), 0.005),
        ];
        let hr: Vec<QRing> = horn_rings
            .iter()
            .enumerate()
            .map(|(i, &(c, r))| QRing {
                center: c,
                right: Vec3::Y,
                up_or_fwd: Vec3::Z,
                r1: r,
                r2: r,
                weight: QWeight::one(Q_HEAD),
                v_coord: i as f32 * 0.3,
                lobe_amp: 0.0,
                lobe_freq: 1.0,
            })
            .collect();
        horn.add_loft(&hr, 8, inv_scale);
    }

    // Coda lunga con fiocco terminale.
    let tail_rings: Vec<QRing> = [
        (Vec3::new(0.0, 1.16, -0.82), 0.034),
        (Vec3::new(0.0, 0.90, -0.88), 0.022),
        (Vec3::new(0.0, 0.62, -0.90), 0.018),
    ]
    .iter()
    .enumerate()
    .map(|(i, &(c, r))| QRing {
        center: c,
        right: Vec3::X,
        up_or_fwd: Vec3::Z,
        r1: r,
        r2: r,
        weight: QWeight::one(Q_TAIL),
        v_coord: i as f32 * 0.5,
        lobe_amp: 0.0,
        lobe_freq: 1.0,
    })
    .collect();
    brown.add_loft(&tail_rings, 8, inv_scale);
    cream.add_blob(
        Vec3::new(0.0, 0.54, -0.90),
        Vec3::new(0.038, 0.085, 0.038),
        Quat::IDENTITY,
        QWeight::one(Q_TAIL),
        8,
        10,
        0.04,
        inv_scale,
    );

    // 4 zampe articolate con pastorali bianchi e zoccoli fessi scuri a `Y = 0.0`.
    for (lx, lz, y_hip, y_knee, b_up, b_lo) in [
        (0.19, 0.56, 0.92, 0.44, Q_FL_UP, Q_FL_LO),
        (-0.19, 0.56, 0.92, 0.44, Q_FR_UP, Q_FR_LO),
        (0.20, -0.60, 0.94, 0.46, Q_BL_UP, Q_BL_LO),
        (-0.20, -0.60, 0.94, 0.46, Q_BR_UP, Q_BR_LO),
    ] {
        let upper: Vec<QRing> = [
            (y_knee - 0.02, 0.060, QWeight::two(b_up, 0.35, b_lo, 0.65)),
            ((y_hip + y_knee) * 0.5, 0.082, QWeight::one(b_up)),
            (y_hip, 0.112, QWeight::one(b_up)),
        ]
        .iter()
        .enumerate()
        .map(|(i, &(y, r, w))| QRing {
            center: Vec3::new(lx, y, lz),
            right: Vec3::X,
            up_or_fwd: Vec3::Z,
            r1: r * 0.92,
            r2: r * 1.08,
            weight: w,
            v_coord: i as f32 * 0.5,
            lobe_amp: 0.0,
            lobe_freq: 1.0,
        })
        .collect();
        brown.add_loft(&upper, 10, inv_scale);

        let lower: Vec<QRing> = [
            (0.07, 0.046, QWeight::one(b_lo)),
            (0.24, 0.044, QWeight::one(b_lo)),
            (y_knee + 0.02, 0.058, QWeight::two(b_up, 0.35, b_lo, 0.65)),
        ]
        .iter()
        .enumerate()
        .map(|(i, &(y, r, w))| QRing {
            center: Vec3::new(lx, y, lz),
            right: Vec3::X,
            up_or_fwd: Vec3::Z,
            r1: r,
            r2: r,
            weight: w,
            v_coord: i as f32 * 0.5,
            lobe_amp: 0.0,
            lobe_freq: 1.0,
        })
        .collect();
        cream.add_loft(&lower, 10, inv_scale);

        let hoof: Vec<QRing> = [(0.00, 0.056, 0.015), (0.075, 0.047, 0.004)]
            .iter()
            .enumerate()
            .map(|(i, &(y, r, dz))| QRing {
                center: Vec3::new(lx, y, lz + dz),
                right: Vec3::X,
                up_or_fwd: Vec3::Z,
                r1: r * 0.95,
                r2: r * 1.12,
                weight: QWeight::one(b_lo),
                v_coord: i as f32 * 0.5,
                lobe_amp: 0.08,
                lobe_freq: 2.0,
            })
            .collect();
        dark.add_loft(&hoof, 12, inv_scale);
    }

    vec![
        (brown, [0.43, 0.23, 0.12, 1.0], 0.84),
        (cream, [0.91, 0.87, 0.79, 1.0], 0.86),
        (pink, [0.78, 0.56, 0.52, 1.0], 0.58),
        (horn, [0.83, 0.78, 0.66, 1.0], 0.44),
        (dark, [0.14, 0.12, 0.11, 1.0], 0.42),
    ]
}

fn build_sheep_meshes(inv_scale: f32) -> Vec<(QMesh, [f32; 4], f32)> {
    // 0: vello lanoso crema soffice a bioccoli volumetrici, 1: muso/orecchie/zampe bruno-antracite, 2: zoccoli/occhi neri.
    let mut wool = QMesh::default();
    let mut skin = QMesh::default();
    let mut dark = QMesh::default();

    // Vello voluminoso multi-lobato lungo il tronco, il collo e il ciuffo sulla fronte.
    let fleece_slices = [
        (-0.50, 0.60, 0.14, 0.14, QWeight::one(Q_PELVIS)),
        (-0.36, 0.63, 0.25, 0.24, QWeight::one(Q_PELVIS)),
        (
            -0.12,
            0.64,
            0.28,
            0.26,
            QWeight::two(Q_PELVIS, 0.65, Q_CHEST, 0.35),
        ),
        (
            0.14,
            0.64,
            0.27,
            0.26,
            QWeight::two(Q_PELVIS, 0.30, Q_CHEST, 0.70),
        ),
        (0.34, 0.66, 0.23, 0.23, QWeight::one(Q_CHEST)),
        (
            0.48,
            0.73,
            0.16,
            0.17,
            QWeight::two(Q_CHEST, 0.35, Q_NECK, 0.65),
        ),
    ];
    let f_rings: Vec<QRing> = fleece_slices
        .iter()
        .enumerate()
        .map(|(i, &(z, y, rx, ry, w))| QRing {
            center: Vec3::new(0.0, y, z),
            right: Vec3::X,
            up_or_fwd: Vec3::Y,
            r1: rx,
            r2: ry,
            weight: w,
            v_coord: i as f32 * 0.4,
            lobe_amp: 0.065,
            lobe_freq: 7.0,
        })
        .collect();
    wool.add_loft(&f_rings, 18, inv_scale);

    // Bioccoli soffici aggiuntivi attorno al collare, alla testa e alla codina lanosa.
    wool.add_blob(
        Vec3::new(0.0, 0.75, 0.48),
        Vec3::new(0.16, 0.16, 0.15),
        Quat::IDENTITY,
        QWeight::one(Q_NECK),
        10,
        14,
        0.07,
        inv_scale,
    );
    wool.add_blob(
        Vec3::new(0.0, 0.89, 0.62),
        Vec3::new(0.092, 0.075, 0.095),
        Quat::IDENTITY,
        QWeight::one(Q_HEAD),
        8,
        12,
        0.08,
        inv_scale,
    );
    wool.add_blob(
        Vec3::new(0.0, 0.58, -0.56),
        Vec3::new(0.055, 0.095, 0.055),
        Quat::from_rotation_x(-0.25),
        QWeight::one(Q_TAIL),
        8,
        10,
        0.07,
        inv_scale,
    );

    // Muso affusolato scuro e orecchie ricadenti ai lati.
    let head_rings: Vec<QRing> = [
        (Vec3::new(0.0, 0.83, 0.58), 0.088, 0.092),
        (Vec3::new(0.0, 0.79, 0.69), 0.072, 0.075),
        (Vec3::new(0.0, 0.74, 0.79), 0.048, 0.052),
    ]
    .iter()
    .enumerate()
    .map(|(i, &(c, rx, ry))| QRing {
        center: c,
        right: Vec3::X,
        up_or_fwd: Vec3::Y,
        r1: rx,
        r2: ry,
        weight: QWeight::one(Q_HEAD),
        v_coord: i as f32 * 0.4,
        lobe_amp: 0.0,
        lobe_freq: 1.0,
    })
    .collect();
    skin.add_loft(&head_rings, 12, inv_scale);

    for side in [-1.0f32, 1.0] {
        dark.add_blob(
            Vec3::new(side * 0.018, 0.745, 0.832),
            Vec3::new(0.009, 0.007, 0.008),
            Quat::from_rotation_z(-side * 0.3),
            QWeight::one(Q_HEAD),
            6,
            8,
            0.0,
            inv_scale,
        );
        dark.add_blob(
            Vec3::new(side * 0.075, 0.83, 0.66),
            Vec3::new(0.015, 0.016, 0.016),
            Quat::IDENTITY,
            QWeight::one(Q_HEAD),
            6,
            8,
            0.0,
            inv_scale,
        );
        skin.add_blob(
            Vec3::new(side * 0.13, 0.83, 0.59),
            Vec3::new(0.068, 0.024, 0.032),
            Quat::from_rotation_z(-side * 0.42) * Quat::from_rotation_y(-side * 0.18),
            QWeight::one(Q_HEAD),
            8,
            10,
            0.0,
            inv_scale,
        );
    }

    // 4 zampe snelle con coscia lanosa e stinco scuro fino a `Y = 0.0`.
    for (lx, lz, b_up, b_lo) in [
        (0.13, 0.34, Q_FL_UP, Q_FL_LO),
        (-0.13, 0.34, Q_FR_UP, Q_FR_LO),
        (0.14, -0.36, Q_BL_UP, Q_BL_LO),
        (-0.14, -0.36, Q_BR_UP, Q_BR_LO),
    ] {
        wool.add_blob(
            Vec3::new(lx, 0.44, lz),
            Vec3::new(0.065, 0.10, 0.072),
            Quat::IDENTITY,
            QWeight::one(b_up),
            8,
            10,
            0.06,
            inv_scale,
        );
        let leg: Vec<QRing> = [
            (0.045, 0.027, QWeight::one(b_lo)),
            (0.24, 0.030, QWeight::two(b_up, 0.3, b_lo, 0.7)),
            (0.42, 0.042, QWeight::one(b_up)),
        ]
        .iter()
        .enumerate()
        .map(|(i, &(y, r, w))| QRing {
            center: Vec3::new(lx, y, lz),
            right: Vec3::X,
            up_or_fwd: Vec3::Z,
            r1: r,
            r2: r,
            weight: w,
            v_coord: i as f32 * 0.5,
            lobe_amp: 0.0,
            lobe_freq: 1.0,
        })
        .collect();
        skin.add_loft(&leg, 8, inv_scale);

        let hoof: Vec<QRing> = [(0.0, 0.034), (0.05, 0.028)]
            .iter()
            .enumerate()
            .map(|(i, &(y, r))| QRing {
                center: Vec3::new(lx, y, lz + 0.005 * (1.0 - i as f32)),
                right: Vec3::X,
                up_or_fwd: Vec3::Z,
                r1: r,
                r2: r * 1.1,
                weight: QWeight::one(b_lo),
                v_coord: i as f32 * 0.5,
                lobe_amp: 0.07,
                lobe_freq: 2.0,
            })
            .collect();
        dark.add_loft(&hoof, 10, inv_scale);
    }

    vec![
        (wool, [0.94, 0.92, 0.87, 1.0], 0.94),
        (skin, [0.20, 0.16, 0.14, 1.0], 0.82),
        (dark, [0.09, 0.08, 0.08, 1.0], 0.42),
    ]
}

#[derive(Clone)]
struct QPose {
    pelvis_off: Vec3,
    rot: [Quat; NUM_Q_JOINTS],
}

impl Default for QPose {
    fn default() -> Self {
        Self {
            pelvis_off: Vec3::ZERO,
            rot: [Quat::IDENTITY; NUM_Q_JOINTS],
        }
    }
}

fn qeul(rx: f32, ry: f32, rz: f32) -> Quat {
    Quat::from_euler(glam::EulerRot::XYZ, rx, ry, rz)
}

fn sample_quadruped_clip(clip: &str, u: f32, inv_scale: f32) -> QPose {
    let mut p = QPose::default();
    let a = u * TAU;
    match clip {
        "Death" => {
            let s = (u / 0.75).clamp(0.0, 1.0);
            let k = s * s * (3.0 - 2.0 * s);
            p.pelvis_off = Vec3::new(0.22 * k, -0.68 * k, 0.0) * inv_scale;
            p.rot[Q_PELVIS] = qeul(0.0, 0.0, FRAC_PI_2 * k);
            p.rot[Q_NECK] = qeul(0.25 * k, 0.18 * k, 0.0);
            p.rot[Q_FL_UP] = qeul(-0.35 * k, 0.0, 0.0);
            p.rot[Q_FR_UP] = qeul(0.20 * k, 0.0, 0.0);
            p.rot[Q_BL_UP] = qeul(0.30 * k, 0.0, 0.0);
            p.rot[Q_BR_UP] = qeul(-0.22 * k, 0.0, 0.0);
        }
        "Idle" => {
            // Pascolo naturale: il capo si abbassa dolcemente a brucare l'erba, la coda scaccia le mosche.
            let graze = ((a - 0.6).sin() * 0.5 + 0.5).powf(1.4);
            let chew = (a * 5.0).sin() * 0.03 * graze;
            let breath = (a * 2.0).sin() * 0.012;
            p.pelvis_off = Vec3::new(0.0, breath, 0.0) * inv_scale;
            p.rot[Q_NECK] = qeul(0.42 * graze + breath, (a * 1.0).sin() * 0.08, 0.0);
            p.rot[Q_HEAD] = qeul(0.28 * graze + chew, (a * 3.0).cos() * 0.05 * graze, 0.0);
            p.rot[Q_TAIL] = qeul(-0.14, 0.0, (a * 3.0).sin() * 0.28);
        }
        "Jump" => {
            let arc = (u * PI).sin();
            p.pelvis_off = Vec3::new(0.0, 0.34 * arc, 0.0) * inv_scale;
            p.rot[Q_PELVIS] = qeul(-0.22 * (u * TAU).sin(), 0.0, 0.0);
            p.rot[Q_NECK] = qeul(-0.20 * arc, 0.0, 0.0);
            p.rot[Q_FL_UP] = qeul(-0.55 * arc, 0.0, 0.0);
            p.rot[Q_FR_UP] = qeul(-0.55 * arc, 0.0, 0.0);
            p.rot[Q_FL_LO] = qeul(-0.65 * arc, 0.0, 0.0);
            p.rot[Q_FR_LO] = qeul(-0.65 * arc, 0.0, 0.0);
            p.rot[Q_BL_UP] = qeul(0.48 * arc, 0.0, 0.0);
            p.rot[Q_BR_UP] = qeul(0.48 * arc, 0.0, 0.0);
        }
        "Run" => {
            // Galoppo quadrupede: anteriori quasi accoppiati e posteriori in spinta alternata + flessione dorsale.
            let bob = a.sin() * 0.055;
            p.pelvis_off = Vec3::new(0.0, bob, 0.0) * inv_scale;
            p.rot[Q_PELVIS] = qeul(a.cos() * 0.10, 0.0, 0.0);
            p.rot[Q_CHEST] = qeul(-a.cos() * 0.12, 0.0, 0.0);
            p.rot[Q_NECK] = qeul(-0.14 + a.sin() * 0.12, 0.0, 0.0);
            p.rot[Q_TAIL] = qeul(-0.55 + a.cos() * 0.18, 0.0, 0.0);
            for (ph, b_up, b_lo, knee_sign) in [
                (0.0f32, Q_FL_UP, Q_FL_LO, -1.0f32),
                (0.14, Q_FR_UP, Q_FR_LO, -1.0),
                (0.52, Q_BL_UP, Q_BL_LO, 1.0),
                (0.66, Q_BR_UP, Q_BR_LO, 1.0),
            ] {
                let la = (u + ph) * TAU;
                let swing = la.cos() * 0.54;
                let lift = la.sin().max(0.0);
                p.rot[b_up] = qeul(swing, 0.0, 0.0);
                p.rot[b_lo] = qeul(knee_sign * lift * 0.72, 0.0, 0.0);
            }
        }
        "Walk" | "WalkSlow" => {
            // Passo quadrupede naturale a 4 tempi (`BL -> FL -> BR -> FR`).
            let amp = if clip == "Walk" { 0.36 } else { 0.28 };
            let bob = (a * 2.0).sin() * 0.016;
            p.pelvis_off = Vec3::new((a).sin() * 0.012, bob, 0.0) * inv_scale;
            p.rot[Q_NECK] = qeul(0.10 + (a * 2.0).cos() * 0.05, 0.0, 0.0);
            p.rot[Q_HEAD] = qeul(0.06 - (a * 2.0).cos() * 0.04, 0.0, 0.0);
            p.rot[Q_TAIL] = qeul(-0.18, 0.0, a.sin() * 0.20);
            for (ph, b_up, b_lo, knee_sign) in [
                (0.00f32, Q_BL_UP, Q_BL_LO, 1.0f32),
                (0.25, Q_FL_UP, Q_FL_LO, -1.0),
                (0.50, Q_BR_UP, Q_BR_LO, 1.0),
                (0.75, Q_FR_UP, Q_FR_LO, -1.0),
            ] {
                let la = (u + ph) * TAU;
                let swing = la.cos() * amp;
                let lift = la.sin().max(0.0);
                p.rot[b_up] = qeul(swing, 0.0, 0.0);
                p.rot[b_lo] = qeul(knee_sign * lift * 0.46, 0.0, 0.0);
            }
        }
        _ => {}
    }
    p
}

fn export_grazer_glb(path: &Path, is_cow: bool) -> Result<(), String> {
    let scale = if is_cow { 0.3f32 } else { 0.24f32 };
    let inv_scale = 1.0 / scale;
    let skel = quadruped_skeleton(is_cow, inv_scale);
    let bind = bind_world(&skel);
    let ibms: Vec<Mat4> = bind.iter().map(|m| m.inverse()).collect();

    let mut bytes: Vec<u8> = Vec::new();
    let mut views: Vec<Value> = Vec::new();
    let mut accessors: Vec<Value> = Vec::new();

    let pad4 = |b: &mut Vec<u8>| {
        while !b.len().is_multiple_of(4) {
            b.push(0);
        }
    };
    let mut push_view = |data: &[u8], target: Option<u32>| -> usize {
        pad4(&mut bytes);
        let off = bytes.len();
        bytes.extend_from_slice(data);
        let i = views.len();
        let mut v = json!({ "buffer": 0, "byteOffset": off, "byteLength": data.len() });
        if let Some(t) = target {
            v["target"] = json!(t);
        }
        views.push(v);
        i
    };

    // IBM accessor
    let ibm_acc = {
        let mut raw = Vec::with_capacity(ibms.len() * 64);
        for m in &ibms {
            for c in m.to_cols_array() {
                raw.extend_from_slice(&c.to_le_bytes());
            }
        }
        let bv = push_view(&raw, None);
        let acc = accessors.len();
        accessors.push(json!({
            "bufferView": bv,
            "componentType": 5126,
            "count": ibms.len(),
            "type": "MAT4"
        }));
        acc
    };

    let parts = if is_cow {
        build_cow_meshes(inv_scale)
    } else {
        build_sheep_meshes(inv_scale)
    };

    let mut materials = Vec::new();
    let mut primitives = Vec::new();

    for (mi, (mesh, rgba, rough)) in parts.iter().enumerate() {
        materials.push(json!({
            "name": format!("grazer_mat_{mi}"),
            "pbrMetallicRoughness": {
                "baseColorFactor": rgba,
                "metallicFactor": 0.0,
                "roughnessFactor": rough
            }
        }));
        if mesh.idx.is_empty() {
            continue;
        }
        let pos_acc = {
            let mut raw = Vec::with_capacity(mesh.pos.len() * 12);
            let mut lo = Vec3::INFINITY;
            let mut hi = Vec3::NEG_INFINITY;
            for p in &mesh.pos {
                let v = Vec3::from_array(*p);
                lo = lo.min(v);
                hi = hi.max(v);
                for c in p {
                    raw.extend_from_slice(&c.to_le_bytes());
                }
            }
            let bv = push_view(&raw, Some(34962));
            let acc = accessors.len();
            accessors.push(json!({
                "bufferView": bv,
                "componentType": 5126,
                "count": mesh.pos.len(),
                "type": "VEC3",
                "min": [lo.x, lo.y, lo.z],
                "max": [hi.x, hi.y, hi.z]
            }));
            acc
        };
        let nor_acc = {
            let mut raw = Vec::with_capacity(mesh.nor.len() * 12);
            for n in &mesh.nor {
                for c in n {
                    raw.extend_from_slice(&c.to_le_bytes());
                }
            }
            let bv = push_view(&raw, Some(34962));
            let acc = accessors.len();
            accessors.push(json!({
                "bufferView": bv,
                "componentType": 5126,
                "count": mesh.nor.len(),
                "type": "VEC3"
            }));
            acc
        };
        let uv_acc = {
            let mut raw = Vec::with_capacity(mesh.uv.len() * 8);
            for u in &mesh.uv {
                for c in u {
                    raw.extend_from_slice(&c.to_le_bytes());
                }
            }
            let bv = push_view(&raw, Some(34962));
            let acc = accessors.len();
            accessors.push(json!({
                "bufferView": bv,
                "componentType": 5126,
                "count": mesh.uv.len(),
                "type": "VEC2"
            }));
            acc
        };
        let jnt_acc = {
            let mut raw = Vec::with_capacity(mesh.joints.len() * 8);
            for j in &mesh.joints {
                for c in j {
                    raw.extend_from_slice(&c.to_le_bytes());
                }
            }
            let bv = push_view(&raw, Some(34962));
            let acc = accessors.len();
            accessors.push(json!({
                "bufferView": bv,
                "componentType": 5123,
                "count": mesh.joints.len(),
                "type": "VEC4"
            }));
            acc
        };
        let wgt_acc = {
            let mut raw = Vec::with_capacity(mesh.weights.len() * 16);
            for w in &mesh.weights {
                for c in w {
                    raw.extend_from_slice(&c.to_le_bytes());
                }
            }
            let bv = push_view(&raw, Some(34962));
            let acc = accessors.len();
            accessors.push(json!({
                "bufferView": bv,
                "componentType": 5126,
                "count": mesh.weights.len(),
                "type": "VEC4"
            }));
            acc
        };
        let idx_acc = {
            let mut raw = Vec::with_capacity(mesh.idx.len() * 4);
            for &ix in &mesh.idx {
                raw.extend_from_slice(&ix.to_le_bytes());
            }
            let bv = push_view(&raw, Some(34963));
            let acc = accessors.len();
            accessors.push(json!({
                "bufferView": bv,
                "componentType": 5125,
                "count": mesh.idx.len(),
                "type": "SCALAR"
            }));
            acc
        };
        primitives.push(json!({
            "attributes": {
                "POSITION": pos_acc,
                "NORMAL": nor_acc,
                "TEXCOORD_0": uv_acc,
                "JOINTS_0": jnt_acc,
                "WEIGHTS_0": wgt_acc
            },
            "indices": idx_acc,
            "material": mi,
            "mode": 4
        }));
    }

    let joint_offset = 1usize;
    let mesh_node_id = joint_offset + skel.len();
    let mut children: Vec<Vec<usize>> = vec![Vec::new(); skel.len()];
    for (i, j) in skel.iter().enumerate() {
        if let Some(p) = j.parent {
            children[p].push(joint_offset + i);
        }
    }

    let mut nodes = Vec::new();
    nodes.push(json!({
        "name": "Armature",
        "children": [joint_offset, mesh_node_id]
    }));
    for (i, j) in skel.iter().enumerate() {
        let mut n = json!({
            "name": j.name,
            "translation": [j.translation.x, j.translation.y, j.translation.z],
            "rotation": [j.rotation.x, j.rotation.y, j.rotation.z, j.rotation.w]
        });
        if !children[i].is_empty() {
            n["children"] = json!(children[i]);
        }
        nodes.push(n);
    }
    nodes.push(json!({
        "name": if is_cow { "CowMesh" } else { "SheepMesh" },
        "mesh": 0,
        "skin": 0
    }));

    // 6 clip nell'ordine esatto di `animals::CLIPS`: ["Death", "Idle", "Jump", "Run", "Walk", "WalkSlow"].
    let clip_defs: [(&str, f32, usize); 6] = [
        ("Death", 1.10, 21),
        ("Idle", 4.20, 33),
        ("Jump", 0.72, 19),
        ("Run", 0.58, 23),
        ("Walk", 1.15, 25),
        ("WalkSlow", 1.55, 25),
    ];

    let mut animations = Vec::new();
    for &(cname, dur, samples) in &clip_defs {
        let times: Vec<f32> = (0..samples)
            .map(|k| dur * (k as f32 / (samples - 1) as f32))
            .collect();
        let time_acc = {
            let mut raw = Vec::with_capacity(times.len() * 4);
            for &t in &times {
                raw.extend_from_slice(&t.to_le_bytes());
            }
            let bv = push_view(&raw, None);
            let acc = accessors.len();
            accessors.push(json!({
                "bufferView": bv,
                "componentType": 5126,
                "count": times.len(),
                "type": "SCALAR",
                "min": [0.0],
                "max": [dur]
            }));
            acc
        };

        let poses: Vec<QPose> = (0..samples)
            .map(|k| sample_quadruped_clip(cname, k as f32 / (samples - 1) as f32, inv_scale))
            .collect();

        let mut samplers = Vec::new();
        let mut channels = Vec::new();

        // Traslazione bacino.
        let p_acc = {
            let mut raw = Vec::with_capacity(poses.len() * 12);
            for pf in &poses {
                let tr = skel[Q_PELVIS].translation + pf.pelvis_off;
                for c in tr.to_array() {
                    raw.extend_from_slice(&c.to_le_bytes());
                }
            }
            let bv = push_view(&raw, None);
            let acc = accessors.len();
            accessors.push(json!({
                "bufferView": bv,
                "componentType": 5126,
                "count": poses.len(),
                "type": "VEC3"
            }));
            acc
        };
        samplers.push(json!({ "input": time_acc, "interpolation": "LINEAR", "output": p_acc }));
        channels.push(json!({
            "sampler": 0,
            "target": { "node": joint_offset + Q_PELVIS, "path": "translation" }
        }));

        for (bi, jdef) in skel.iter().enumerate().skip(1) {
            let mut prev = Vec4::ZERO;
            let mut raw = Vec::with_capacity(poses.len() * 16);
            for (fi, pf) in poses.iter().enumerate() {
                let q = (pf.rot[bi] * jdef.rotation).normalize();
                let mut v = Vec4::new(q.x, q.y, q.z, q.w);
                if fi > 0 && v.dot(prev) < 0.0 {
                    v = -v;
                }
                prev = v;
                for c in [v.x, v.y, v.z, v.w] {
                    raw.extend_from_slice(&c.to_le_bytes());
                }
            }
            let bv = push_view(&raw, None);
            let acc = accessors.len();
            accessors.push(json!({
                "bufferView": bv,
                "componentType": 5126,
                "count": poses.len(),
                "type": "VEC4"
            }));
            let s_idx = samplers.len();
            samplers.push(json!({ "input": time_acc, "interpolation": "LINEAR", "output": acc }));
            channels.push(json!({
                "sampler": s_idx,
                "target": { "node": joint_offset + bi, "path": "rotation" }
            }));
        }

        animations.push(json!({
            "name": cname,
            "samplers": samplers,
            "channels": channels
        }));
    }

    pad4(&mut bytes);
    let joint_ids: Vec<usize> = (0..skel.len()).map(|i| joint_offset + i).collect();
    let doc = json!({
        "asset": { "version": "2.0", "generator": "Planet One Asset Forge (GPLv3)" },
        "scene": 0,
        "scenes": [{ "nodes": [0] }],
        "nodes": nodes,
        "meshes": [{ "primitives": primitives }],
        "materials": materials,
        "skins": [{
            "inverseBindMatrices": ibm_acc,
            "skeleton": joint_offset,
            "joints": joint_ids
        }],
        "animations": animations,
        "buffers": [{ "byteLength": bytes.len() }],
        "bufferViews": views,
        "accessors": accessors
    });

    let mut json_bytes = serde_json::to_vec(&doc).map_err(|e| e.to_string())?;
    while !json_bytes.len().is_multiple_of(4) {
        json_bytes.push(b' ');
    }

    let total_len = 12 + 8 + json_bytes.len() + 8 + bytes.len();
    let mut glb = Vec::with_capacity(total_len);
    glb.extend_from_slice(&0x4654_6C67u32.to_le_bytes()); // "glTF"
    glb.extend_from_slice(&2u32.to_le_bytes());
    glb.extend_from_slice(&(total_len as u32).to_le_bytes());

    glb.extend_from_slice(&(json_bytes.len() as u32).to_le_bytes());
    glb.extend_from_slice(&0x4E4F_534Au32.to_le_bytes()); // "JSON"
    glb.extend_from_slice(&json_bytes);

    glb.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
    glb.extend_from_slice(&0x004E_4942u32.to_le_bytes()); // "BIN\0"
    glb.extend_from_slice(&bytes);

    fs::write(path, &glb).map_err(|e| format!("{}: {e}", path.display()))
}

pub fn generate_all_animals(root: &Path) -> Result<(), String> {
    let dir = root.join("assets/models/animals");
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    export_grazer_glb(&dir.join("cow.glb"), true)?;
    export_grazer_glb(&dir.join("sheep.glb"), false)?;
    Ok(())
}
