//! Generatore procedurale deterministico degli 11 modelli umanoidi 3D originali
//! (`assets/models/characters/<nome>.gltf` + `.bin` + `textures/*.png`) e delle 16 clip
//! d'animazione scheletrica (`assets/models/characters/animations.gltf` + `animations.bin`).
//!
//! 100% codice e geometria originali del progetto (GPLv3): nessun modello o keyframe di terze parti.

use glam::{Mat4, Quat, Vec3, Vec4};
use image::{Rgba, RgbaImage};
use rayon::prelude::*;
use serde_json::{Value, json};
use std::f32::consts::{FRAC_PI_2, PI, TAU};
use std::fs;
use std::path::Path;

// Indici fissi dello scheletro umanoide a 25 nodi (0 = Armature contenitore, 1..25 = 24 articolazioni).
const B_ROOT: usize = 0;
const B_PELVIS: usize = 1;
const B_SPINE1: usize = 2;
const B_SPINE2: usize = 3;
const B_SPINE3: usize = 4;
const B_NECK: usize = 5;
const B_HEAD: usize = 6;
const B_CLAV_L: usize = 7;
const B_UARM_L: usize = 8;
const B_LARM_L: usize = 9;
const B_HAND_L: usize = 10;
const B_MID_L: usize = 11;
const B_CLAV_R: usize = 12;
const B_UARM_R: usize = 13;
const B_LARM_R: usize = 14;
const B_HAND_R: usize = 15;
const B_MID_R: usize = 16;
const B_THIGH_L: usize = 17;
const B_CALF_L: usize = 18;
const B_FOOT_L: usize = 19;
const B_BALL_L: usize = 20;
const B_THIGH_R: usize = 21;
const B_CALF_R: usize = 22;
const B_FOOT_R: usize = 23;
const B_BALL_R: usize = 24;
const NUM_JOINTS: usize = 25;

#[derive(Clone)]
struct JointDef {
    name: &'static str,
    parent: Option<usize>,
    translation: Vec3,
    rotation: Quat,
}

fn build_skeleton() -> Vec<JointDef> {
    let down = Quat::from_rotation_z(PI);
    vec![
        JointDef {
            name: "root",
            parent: None,
            translation: Vec3::ZERO,
            rotation: Quat::IDENTITY,
        },
        JointDef {
            name: "pelvis",
            parent: Some(B_ROOT),
            translation: Vec3::new(0.0, 0.92, 0.0),
            rotation: Quat::IDENTITY,
        },
        JointDef {
            name: "spine_01",
            parent: Some(B_PELVIS),
            translation: Vec3::new(0.0, 0.09, 0.0),
            rotation: Quat::IDENTITY,
        },
        JointDef {
            name: "spine_02",
            parent: Some(B_SPINE1),
            translation: Vec3::new(0.0, 0.14, 0.0),
            rotation: Quat::IDENTITY,
        },
        JointDef {
            name: "spine_03",
            parent: Some(B_SPINE2),
            translation: Vec3::new(0.0, 0.16, 0.0),
            rotation: Quat::IDENTITY,
        },
        JointDef {
            name: "neck_01",
            parent: Some(B_SPINE3),
            translation: Vec3::new(0.0, 0.18, 0.005),
            rotation: Quat::IDENTITY,
        },
        JointDef {
            name: "Head",
            parent: Some(B_NECK),
            translation: Vec3::new(0.0, 0.09, 0.01),
            rotation: Quat::IDENTITY,
        },
        // Braccio sinistro (+X)
        JointDef {
            name: "clavicle_l",
            parent: Some(B_SPINE3),
            translation: Vec3::new(0.05, 0.14, 0.0),
            rotation: Quat::IDENTITY,
        },
        JointDef {
            name: "upperarm_l",
            parent: Some(B_CLAV_L),
            translation: Vec3::new(0.135, -0.015, 0.0),
            rotation: down,
        },
        JointDef {
            name: "lowerarm_l",
            parent: Some(B_UARM_L),
            translation: Vec3::new(0.0, 0.265, 0.0),
            rotation: Quat::IDENTITY,
        },
        JointDef {
            name: "hand_l",
            parent: Some(B_LARM_L),
            translation: Vec3::new(0.0, 0.245, 0.0),
            rotation: Quat::IDENTITY,
        },
        JointDef {
            name: "middle_01_l",
            parent: Some(B_HAND_L),
            translation: Vec3::new(0.0, 0.088, 0.0),
            rotation: Quat::IDENTITY,
        },
        // Braccio destro (-X)
        JointDef {
            name: "clavicle_r",
            parent: Some(B_SPINE3),
            translation: Vec3::new(-0.05, 0.14, 0.0),
            rotation: Quat::IDENTITY,
        },
        JointDef {
            name: "upperarm_r",
            parent: Some(B_CLAV_R),
            translation: Vec3::new(-0.135, -0.015, 0.0),
            rotation: down,
        },
        JointDef {
            name: "lowerarm_r",
            parent: Some(B_UARM_R),
            translation: Vec3::new(0.0, 0.265, 0.0),
            rotation: Quat::IDENTITY,
        },
        JointDef {
            name: "hand_r",
            parent: Some(B_LARM_R),
            translation: Vec3::new(0.0, 0.245, 0.0),
            rotation: Quat::IDENTITY,
        },
        JointDef {
            name: "middle_01_r",
            parent: Some(B_HAND_R),
            translation: Vec3::new(0.0, 0.088, 0.0),
            rotation: Quat::IDENTITY,
        },
        // Gamba sinistra (+X)
        JointDef {
            name: "thigh_l",
            parent: Some(B_PELVIS),
            translation: Vec3::new(0.092, -0.03, 0.0),
            rotation: down,
        },
        JointDef {
            name: "calf_l",
            parent: Some(B_THIGH_L),
            translation: Vec3::new(0.0, 0.41, 0.014),
            rotation: Quat::IDENTITY,
        },
        JointDef {
            name: "foot_l",
            parent: Some(B_CALF_L),
            translation: Vec3::new(0.0, 0.395, -0.014),
            rotation: Quat::IDENTITY,
        },
        JointDef {
            name: "ball_l",
            parent: Some(B_FOOT_L),
            translation: Vec3::new(0.0, 0.065, 0.125),
            rotation: Quat::IDENTITY,
        },
        // Gamba destra (-X)
        JointDef {
            name: "thigh_r",
            parent: Some(B_PELVIS),
            translation: Vec3::new(-0.092, -0.03, 0.0),
            rotation: down,
        },
        JointDef {
            name: "calf_r",
            parent: Some(B_THIGH_R),
            translation: Vec3::new(0.0, 0.41, 0.014),
            rotation: Quat::IDENTITY,
        },
        JointDef {
            name: "foot_r",
            parent: Some(B_CALF_R),
            translation: Vec3::new(0.0, 0.395, -0.014),
            rotation: Quat::IDENTITY,
        },
        JointDef {
            name: "ball_r",
            parent: Some(B_FOOT_R),
            translation: Vec3::new(0.0, 0.065, 0.125),
            rotation: Quat::IDENTITY,
        },
    ]
}

fn compute_bind_matrices(joints: &[JointDef]) -> Vec<Mat4> {
    let mut world = vec![Mat4::IDENTITY; joints.len()];
    for (i, j) in joints.iter().enumerate() {
        let local = Mat4::from_rotation_translation(j.rotation, j.translation);
        world[i] = match j.parent {
            Some(p) => world[p] * local,
            None => local,
        };
    }
    world
}

#[derive(Clone, Copy)]
enum HairStyle {
    AdventurerParted,
    WayfarerBeard,
    RogueHood,
    GuardHelm,
    PriestShortBeard,
    VillagerWavy,
    VillagerCroppedBeard,
    RangerBraid,
    LongWaves,
    GatheredBun,
}

#[derive(Clone, Copy)]
struct CharSpec {
    name: &'static str,
    female: bool,
    skin_rgb: [f32; 3],
    hair_rgb: [f32; 3],
    tunic_rgb: [f32; 3],
    secondary_rgb: [f32; 3],
    trousers_rgb: [f32; 3],
    leather_rgb: [f32; 3],
    metallic_gear: f32,
    long_robe: bool,
    capelet: bool,
    pauldrons: bool,
    hair_style: HairStyle,
}

const CHARACTERS: [CharSpec; 11] = [
    CharSpec {
        name: "giocatore",
        female: false,
        skin_rgb: [0.84, 0.67, 0.54],
        hair_rgb: [0.18, 0.12, 0.08],
        tunic_rgb: [0.20, 0.31, 0.44],
        secondary_rgb: [0.36, 0.25, 0.16],
        trousers_rgb: [0.22, 0.20, 0.18],
        leather_rgb: [0.28, 0.17, 0.10],
        metallic_gear: 0.18,
        long_robe: false,
        capelet: false,
        pauldrons: false,
        hair_style: HairStyle::AdventurerParted,
    },
    CharSpec {
        name: "viandante",
        female: false,
        skin_rgb: [0.80, 0.63, 0.50],
        hair_rgb: [0.34, 0.30, 0.26],
        tunic_rgb: [0.25, 0.34, 0.22],
        secondary_rgb: [0.52, 0.39, 0.22],
        trousers_rgb: [0.24, 0.21, 0.17],
        leather_rgb: [0.30, 0.19, 0.11],
        metallic_gear: 0.12,
        long_robe: false,
        capelet: true,
        pauldrons: false,
        hair_style: HairStyle::WayfarerBeard,
    },
    CharSpec {
        name: "ladro",
        female: false,
        skin_rgb: [0.78, 0.62, 0.50],
        hair_rgb: [0.14, 0.12, 0.12],
        tunic_rgb: [0.18, 0.17, 0.19],
        secondary_rgb: [0.38, 0.15, 0.16],
        trousers_rgb: [0.14, 0.14, 0.15],
        leather_rgb: [0.20, 0.14, 0.10],
        metallic_gear: 0.22,
        long_robe: false,
        capelet: true,
        pauldrons: false,
        hair_style: HairStyle::RogueHood,
    },
    CharSpec {
        name: "guardia",
        female: false,
        skin_rgb: [0.82, 0.65, 0.52],
        hair_rgb: [0.22, 0.16, 0.11],
        tunic_rgb: [0.18, 0.30, 0.52],
        secondary_rgb: [0.76, 0.72, 0.62],
        trousers_rgb: [0.23, 0.23, 0.26],
        leather_rgb: [0.58, 0.60, 0.64],
        metallic_gear: 0.78,
        long_robe: false,
        capelet: false,
        pauldrons: true,
        hair_style: HairStyle::GuardHelm,
    },
    CharSpec {
        name: "prete",
        female: false,
        skin_rgb: [0.83, 0.67, 0.55],
        hair_rgb: [0.56, 0.54, 0.50],
        tunic_rgb: [0.17, 0.16, 0.20],
        secondary_rgb: [0.78, 0.72, 0.56],
        trousers_rgb: [0.15, 0.15, 0.17],
        leather_rgb: [0.24, 0.16, 0.11],
        metallic_gear: 0.25,
        long_robe: true,
        capelet: true,
        pauldrons: false,
        hair_style: HairStyle::PriestShortBeard,
    },
    CharSpec {
        name: "civile-m-ocra",
        female: false,
        skin_rgb: [0.83, 0.66, 0.53],
        hair_rgb: [0.26, 0.17, 0.10],
        tunic_rgb: [0.68, 0.49, 0.21],
        secondary_rgb: [0.42, 0.29, 0.16],
        trousers_rgb: [0.26, 0.22, 0.18],
        leather_rgb: [0.30, 0.18, 0.10],
        metallic_gear: 0.10,
        long_robe: false,
        capelet: false,
        pauldrons: false,
        hair_style: HairStyle::VillagerWavy,
    },
    CharSpec {
        name: "civile-m-rosso",
        female: false,
        skin_rgb: [0.81, 0.64, 0.51],
        hair_rgb: [0.15, 0.11, 0.09],
        tunic_rgb: [0.58, 0.21, 0.18],
        secondary_rgb: [0.36, 0.24, 0.16],
        trousers_rgb: [0.23, 0.21, 0.20],
        leather_rgb: [0.28, 0.17, 0.10],
        metallic_gear: 0.14,
        long_robe: false,
        capelet: false,
        pauldrons: false,
        hair_style: HairStyle::VillagerCroppedBeard,
    },
    CharSpec {
        name: "civile-m-verde",
        female: false,
        skin_rgb: [0.84, 0.68, 0.55],
        hair_rgb: [0.33, 0.22, 0.13],
        tunic_rgb: [0.26, 0.42, 0.25],
        secondary_rgb: [0.44, 0.35, 0.22],
        trousers_rgb: [0.25, 0.23, 0.19],
        leather_rgb: [0.29, 0.18, 0.11],
        metallic_gear: 0.10,
        long_robe: false,
        capelet: false,
        pauldrons: false,
        hair_style: HairStyle::AdventurerParted,
    },
    CharSpec {
        name: "arciera",
        female: true,
        skin_rgb: [0.86, 0.70, 0.58],
        hair_rgb: [0.38, 0.19, 0.10],
        tunic_rgb: [0.19, 0.38, 0.24],
        secondary_rgb: [0.45, 0.28, 0.16],
        trousers_rgb: [0.23, 0.20, 0.17],
        leather_rgb: [0.32, 0.19, 0.11],
        metallic_gear: 0.18,
        long_robe: false,
        capelet: true,
        pauldrons: false,
        hair_style: HairStyle::RangerBraid,
    },
    CharSpec {
        name: "civile-f-viola",
        female: true,
        skin_rgb: [0.87, 0.71, 0.59],
        hair_rgb: [0.16, 0.11, 0.10],
        tunic_rgb: [0.42, 0.24, 0.46],
        secondary_rgb: [0.68, 0.58, 0.48],
        trousers_rgb: [0.28, 0.20, 0.30],
        leather_rgb: [0.28, 0.17, 0.11],
        metallic_gear: 0.12,
        long_robe: true,
        capelet: false,
        pauldrons: false,
        hair_style: HairStyle::LongWaves,
    },
    CharSpec {
        name: "civile-f-rosa",
        female: true,
        skin_rgb: [0.88, 0.72, 0.60],
        hair_rgb: [0.30, 0.19, 0.11],
        tunic_rgb: [0.66, 0.34, 0.35],
        secondary_rgb: [0.80, 0.72, 0.60],
        trousers_rgb: [0.36, 0.23, 0.24],
        leather_rgb: [0.30, 0.18, 0.11],
        metallic_gear: 0.10,
        long_robe: true,
        capelet: false,
        pauldrons: false,
        hair_style: HairStyle::GatheredBun,
    },
];

#[derive(Default)]
struct SkinnedMeshBuf {
    pos: Vec<[f32; 3]>,
    nor: Vec<[f32; 3]>,
    uv: Vec<[f32; 2]>,
    col: Vec<[f32; 4]>,
    joints: Vec<[u16; 4]>,
    weights: Vec<[f32; 4]>,
    idx: Vec<u32>,
}

#[derive(Clone, Copy)]
struct SkinWeight {
    j: [u16; 4],
    w: [f32; 4],
}

impl SkinWeight {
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

#[derive(Clone)]
struct LoftRing {
    center: Vec3,
    right: Vec3,
    forward: Vec3,
    rx: f32,
    rz: f32,
    skin: SkinWeight,
    color: [f32; 4],
    v_coord: f32,
    /// Funzione opzionale di modulazione radiale `(angolo -> (fattore_rx, fattore_rz, dz_offset))`.
    profile: fn(f32) -> (f32, f32, f32),
}

fn plain_profile(_a: f32) -> (f32, f32, f32) {
    (1.0, 1.0, 0.0)
}

fn fold_profile(a: f32) -> (f32, f32, f32) {
    let f = 1.0 + 0.045 * (a * 7.0).sin() + 0.025 * (a * 11.0 + 0.8).cos();
    (f, f, 0.0)
}

impl SkinnedMeshBuf {
    /// Estrude un tubo morbido attraverso una sequenza di anelli anatomici e ne ricalcola normali
    /// lisce per vertice (con chiusura opzionale alle due estremità).
    fn add_loft(
        &mut self,
        rings: &[LoftRing],
        segs: usize,
        cap_start: bool,
        cap_end: bool,
        uv_u_scale: f32,
    ) {
        if rings.len() < 2 {
            return;
        }
        let base_v = self.pos.len();
        let stride = segs + 1;

        for ring in rings {
            for s in 0..=segs {
                let u_frac = s as f32 / segs as f32;
                let a = u_frac * TAU;
                let (mx, mz, dz) = (ring.profile)(a);
                let local_p = ring.right * (a.sin() * ring.rx * mx)
                    + ring.forward * (a.cos() * ring.rz * mz + dz);
                let p = ring.center + local_p;
                let n = (ring.right * (a.sin() / ring.rx.max(0.005))
                    + ring.forward * (a.cos() / ring.rz.max(0.005)))
                .normalize_or(Vec3::Z);
                self.pos.push(p.to_array());
                self.nor.push(n.to_array());
                self.uv.push([u_frac * uv_u_scale, ring.v_coord]);
                self.col.push(ring.color);
                self.joints.push(ring.skin.j);
                self.weights.push(ring.skin.w);
            }
        }

        for r in 0..(rings.len() - 1) {
            for s in 0..segs {
                let i0 = (base_v + r * stride + s) as u32;
                let i1 = i0 + 1;
                let u0 = i0 + stride as u32;
                let u1 = u0 + 1;
                // Normale uscente: con `p(a) = right*sin(a) + forward*cos(a)` e `up = right × forward` (o `+Y`),
                // l'avvolgimento antiorario visto dall'esterno è `(i0, i1, u1)` e `(i0, u1, u0)` quando gli anelli salgono lungo `+up`!
                let dir = rings[r + 1].center - rings[r].center;
                let up_orient = ring_handedness(&rings[r], dir);
                if up_orient >= 0.0 {
                    self.idx.extend_from_slice(&[i0, i1, u1, i0, u1, u0]);
                } else {
                    self.idx.extend_from_slice(&[i0, u1, i1, i0, u0, u1]);
                }
            }
        }

        if cap_start {
            let r0 = &rings[0];
            let n_dir = (rings[0].center - rings[1].center).normalize_or(Vec3::NEG_Y);
            let c_idx = self.pos.len() as u32;
            self.pos.push(r0.center.to_array());
            self.nor.push(n_dir.to_array());
            self.uv.push([0.5, r0.v_coord]);
            self.col.push(r0.color);
            self.joints.push(r0.skin.j);
            self.weights.push(r0.skin.w);
            let up_orient = ring_handedness(r0, rings[1].center - rings[0].center);
            for s in 0..segs {
                let i0 = (base_v + s) as u32;
                let i1 = i0 + 1;
                if up_orient >= 0.0 {
                    self.idx.extend_from_slice(&[c_idx, i1, i0]);
                } else {
                    self.idx.extend_from_slice(&[c_idx, i0, i1]);
                }
            }
        }

        if cap_end {
            let last = rings.len() - 1;
            let rl = &rings[last];
            let n_dir = (rings[last].center - rings[last - 1].center).normalize_or(Vec3::Y);
            let c_idx = self.pos.len() as u32;
            self.pos.push(rl.center.to_array());
            self.nor.push(n_dir.to_array());
            self.uv.push([0.5, rl.v_coord]);
            self.col.push(rl.color);
            self.joints.push(rl.skin.j);
            self.weights.push(rl.skin.w);
            let ring_start = base_v + last * stride;
            let up_orient = ring_handedness(rl, rings[last].center - rings[last - 1].center);
            for s in 0..segs {
                let i0 = (ring_start + s) as u32;
                let i1 = i0 + 1;
                if up_orient >= 0.0 {
                    self.idx.extend_from_slice(&[c_idx, i0, i1]);
                } else {
                    self.idx.extend_from_slice(&[c_idx, i1, i0]);
                }
            }
        }

        self.recompute_range_normals(base_v, segs, rings.len());
    }

    fn recompute_range_normals(&mut self, base_v: usize, segs: usize, num_rings: usize) {
        let total = self.pos.len();
        let mut accum = vec![Vec3::ZERO; total - base_v];
        for &[ia_u, ib_u, ic_u] in self.idx.as_chunks::<3>().0 {
            let (ia, ib, ic) = (ia_u as usize, ib_u as usize, ic_u as usize);
            if ia < base_v || ib < base_v || ic < base_v {
                continue;
            }
            let a = Vec3::from_array(self.pos[ia]);
            let b = Vec3::from_array(self.pos[ib]);
            let c = Vec3::from_array(self.pos[ic]);
            let fnor = (b - a).cross(c - a);
            accum[ia - base_v] += fnor;
            accum[ib - base_v] += fnor;
            accum[ic - base_v] += fnor;
        }
        // Salda la normale lungo la cucitura UV (`s = 0` e `s = segs`) così il cilindro è perfettamente continuo.
        let stride = segs + 1;
        for r in 0..num_rings {
            let i_first = r * stride;
            let i_last = i_first + segs;
            if i_last < accum.len() {
                let merged = accum[i_first] + accum[i_last];
                accum[i_first] = merged;
                accum[i_last] = merged;
            }
        }
        for (i, n) in accum.into_iter().enumerate() {
            self.nor[base_v + i] = n.normalize_or(Vec3::Y).to_array();
        }
    }

    /// Sfera/ellissoide deformata anatomicamente, con pesi d'osso uniformi.
    #[allow(clippy::too_many_arguments)]
    fn add_ellipsoid(
        &mut self,
        center: Vec3,
        radii: Vec3,
        rot: Quat,
        skin: SkinWeight,
        color: [f32; 4],
        lat_segs: usize,
        lon_segs: usize,
        sculpt: impl Fn(Vec3) -> Vec3,
    ) {
        self.add_ellipsoid_tinted(center, radii, rot, skin, lat_segs, lon_segs, |p| {
            (sculpt(p), color)
        });
    }

    /// Sfera/ellissoide deformata anatomicamente con colore per vertice (labbra, incarnato, pieghe AO).
    #[allow(clippy::too_many_arguments)]
    fn add_ellipsoid_tinted(
        &mut self,
        center: Vec3,
        radii: Vec3,
        rot: Quat,
        skin: SkinWeight,
        lat_segs: usize,
        lon_segs: usize,
        sculpt: impl Fn(Vec3) -> (Vec3, [f32; 4]),
    ) {
        let right = rot * Vec3::X;
        let up = rot * Vec3::Y;
        let forward = rot * Vec3::Z;
        let base_v = self.pos.len();
        let stride = lon_segs + 1;

        for la in 0..=lat_segs {
            let v_frac = la as f32 / lat_segs as f32;
            let phi = (v_frac - 0.5) * PI; // -PI/2 .. +PI/2
            let (sp, cp) = phi.sin_cos();
            for lo in 0..=lon_segs {
                let u_frac = lo as f32 / lon_segs as f32;
                let theta = u_frac * TAU;
                let unit = Vec3::new(theta.sin() * cp, sp, theta.cos() * cp);
                let (local, vcol) = sculpt(unit * radii);
                let world_p = center + right * local.x + up * local.y + forward * local.z;
                self.pos.push(world_p.to_array());
                self.nor.push((rot * unit).normalize_or(Vec3::Z).to_array());
                self.uv.push([u_frac, 1.0 - v_frac]);
                self.col.push(vcol);
                self.joints.push(skin.j);
                self.weights.push(skin.w);
            }
        }
        for la in 0..lat_segs {
            for lo in 0..lon_segs {
                let i0 = (base_v + la * stride + lo) as u32;
                let i1 = i0 + 1;
                let u0 = i0 + stride as u32;
                let u1 = u0 + 1;
                self.idx.extend_from_slice(&[i0, i1, u1, i0, u1, u0]);
            }
        }
        self.recompute_range_normals(base_v, lon_segs, lat_segs + 1);
    }
}

fn ring_handedness(ring: &LoftRing, dir: Vec3) -> f32 {
    // Per `p(a) = right*sin(a) + forward*cos(a)`, `dp/da = right*cos(a) - forward*sin(a)`.
    // In `a = 0`: `p = +forward`, `dp/da = +right`.
    // `(dp/da) × dir = right × dir`. Per puntare verso `+forward`, serve `(right × dir) · forward > 0`,
    // ovvero `(forward × right) · dir > 0`!
    ring.forward.cross(ring.right).dot(dir)
}

fn torso_skin_at(y: f32) -> SkinWeight {
    if y < 0.98 {
        SkinWeight::two(
            B_PELVIS,
            1.0 - ((y - 0.88) / 0.14).clamp(0.0, 0.5),
            B_SPINE1,
            ((y - 0.88) / 0.14).clamp(0.0, 0.5),
        )
    } else if y < 1.12 {
        let t = ((y - 0.98) / 0.14).clamp(0.0, 1.0);
        SkinWeight::two(B_SPINE1, 1.0 - t, B_SPINE2, t)
    } else if y < 1.28 {
        let t = ((y - 1.12) / 0.16).clamp(0.0, 1.0);
        SkinWeight::two(B_SPINE2, 1.0 - t, B_SPINE3, t)
    } else if y < 1.49 {
        SkinWeight::one(B_SPINE3)
    } else {
        let t = ((y - 1.49) / 0.08).clamp(0.0, 1.0);
        SkinWeight::two(B_SPINE3, 1.0 - t, B_NECK, t)
    }
}

fn build_head_mesh(spec: &CharSpec) -> SkinnedMeshBuf {
    let mut m = SkinnedMeshBuf::default();
    let fem = if spec.female { 1.0f32 } else { 0.0f32 };
    let head_c = Vec3::new(0.0, 1.675, 0.012);
    let head_rad = Vec3::new(
        0.086 - 0.004 * fem,
        0.112 - 0.003 * fem,
        0.098 - 0.003 * fem,
    );

    // Cranio scolpito anatomicamente con mascella, mento, zigomi, arcata sopraccigliare, labbra e tonalità vascolari.
    m.add_ellipsoid_tinted(
        head_c,
        head_rad,
        Quat::IDENTITY,
        SkinWeight::two(B_HEAD, 0.92, B_NECK, 0.08),
        24,
        28,
        |mut p| {
            let ny = p.y / head_rad.y; // -1 mento .. +1 sommità
            let nz = p.z / head_rad.z; // +1 viso .. -1 nuca
            let nx = p.x / head_rad.x;
            let mut tint = Vec3::ONE;
            // Restringimento naturale della mandibola e del mento nella metà inferiore del volto.
            if ny < 0.0 {
                let jaw_t = (-ny).clamp(0.0, 1.0);
                let jaw_narrow = 1.0 - jaw_t * (0.26 + 0.08 * fem);
                p.x *= jaw_narrow;
                if nz > 0.15 {
                    let chin = (-((nx.abs() * 2.4).powi(2)) - ((ny + 0.82) * 3.8).powi(2)).exp();
                    p.z += chin * (0.010 - 0.002 * fem);
                }
                // Morbida ombra naturale sotto la mandibola.
                if ny < -0.55 {
                    tint *= 0.94;
                }
            }
            // Zigomi, incavo delle orbite oculari (`ny ~ 0.10`), arcata sopraccigliare e labbra scolpite.
            if nz > 0.25 {
                let cheek =
                    (-((ny + 0.08) * 4.5).powi(2) - ((nx.abs() - 0.54) * 3.4).powi(2)).exp();
                p.x += nx.signum() * cheek * 0.0065;
                p.z += cheek * 0.0055;
                // Lieve rossore vascolare naturale sulle guance.
                tint = tint.lerp(Vec3::new(1.03, 0.91, 0.89), cheek * (0.34 + 0.16 * fem));

                let socket =
                    (-((ny - 0.12) * 7.5).powi(2) - ((nx.abs() - 0.36) * 5.2).powi(2)).exp();
                p.z -= socket * 0.0115;
                tint *= 1.0 - socket * 0.10;

                // Arcata sopraccigliare.
                let brow = (-((ny - 0.27) * 8.0).powi(2) - (nx * 1.6).powi(2)).exp();
                p.z += brow * (0.0085 - 0.003 * fem);

                // Doppio labbro (superiore + inferiore con rima labiale e pigmentazione rosea naturale).
                let upper_lip = (-((ny + 0.40) * 18.0).powi(2) - (nx * 3.5).powi(2)).exp();
                let lower_lip = (-((ny + 0.48) * 16.0).powi(2) - (nx * 3.8).powi(2)).exp();
                let lip_seam = (-((ny + 0.44) * 42.0).powi(2) - (nx * 3.3).powi(2)).exp();
                p.z += (upper_lip * 0.0075 + lower_lip * 0.0080) - lip_seam * 0.0035;
                let lip_mask =
                    (upper_lip + lower_lip).clamp(0.0, 1.0) * smoothstep_f(0.45, 0.78, nz);
                let lip_col = if spec.female {
                    Vec3::new(0.89, 0.60, 0.59)
                } else {
                    Vec3::new(0.88, 0.68, 0.66)
                };
                tint = tint.lerp(lip_col, lip_mask * 0.78);
                tint *= 1.0 - lip_seam * 0.22 * smoothstep_f(0.5, 0.8, nz);
            }
            (p, [tint.x, tint.y, tint.z, 1.0])
        },
    );

    // Naso 3D scolpito (dorso, punta e pinne nasali).
    let nose_rings = [
        LoftRing {
            center: Vec3::new(0.0, 1.700, 0.098),
            right: Vec3::X,
            forward: Vec3::Z,
            rx: 0.011,
            rz: 0.010,
            skin: SkinWeight::one(B_HEAD),
            color: [1.0, 0.98, 0.97, 1.0],
            v_coord: 0.2,
            profile: plain_profile,
        },
        LoftRing {
            center: Vec3::new(0.0, 1.674, 0.110),
            right: Vec3::X,
            forward: Vec3::Z,
            rx: 0.013,
            rz: 0.015,
            skin: SkinWeight::one(B_HEAD),
            color: [1.0, 0.96, 0.94, 1.0],
            v_coord: 0.5,
            profile: plain_profile,
        },
        LoftRing {
            center: Vec3::new(0.0, 1.656, 0.115 - 0.003 * fem),
            right: Vec3::X,
            forward: Vec3::Z,
            rx: 0.017 - 0.002 * fem,
            rz: 0.016,
            skin: SkinWeight::one(B_HEAD),
            color: [1.0, 0.94, 0.92, 1.0],
            v_coord: 0.8,
            profile: plain_profile,
        },
        LoftRing {
            center: Vec3::new(0.0, 1.648, 0.102),
            right: Vec3::X,
            forward: Vec3::Z,
            rx: 0.014,
            rz: 0.010,
            skin: SkinWeight::one(B_HEAD),
            color: [0.96, 0.90, 0.88, 1.0],
            v_coord: 1.0,
            profile: plain_profile,
        },
    ];
    m.add_loft(&nose_rings, 10, true, true, 1.0);

    // Orecchie 3D con incavo del padiglione auricolare (conca ed elice).
    for side in [-1.0f32, 1.0] {
        m.add_ellipsoid_tinted(
            Vec3::new(side * (0.085 - 0.003 * fem), 1.672, 0.006),
            Vec3::new(0.011, 0.027, 0.018),
            Quat::from_rotation_y(side * 0.30),
            SkinWeight::one(B_HEAD),
            10,
            12,
            |mut p| {
                let outer = p.x * side > 0.0;
                let bowl = (-((p.y / 0.016).powi(2)) - ((p.z / 0.011).powi(2))).exp();
                if outer {
                    p.x -= side * bowl * 0.0055;
                }
                let shade = if outer { 1.0 - bowl * 0.16 } else { 0.95 };
                (p, [0.99 * shade, 0.91 * shade, 0.89 * shade, 1.0])
            },
        );
    }

    m
}

fn build_eyes_mesh(spec: &CharSpec) -> SkinnedMeshBuf {
    let mut m = SkinnedMeshBuf::default();
    let fem = if spec.female { 1.0f32 } else { 0.0f32 };
    let eye_x = 0.031 - 0.001 * fem;
    for side in [-1.0f32, 1.0] {
        // `add_ellipsoid` pone `u = 0` (e `u = 1`) in `+Z` (fronte della pupilla): mappiamo l'iride attorno a `u = 0.5`
        // ruotando la sfera dell'occhio di `PI` su Y così `u = 0.5, v = 0.5` cade esattamente al centro anteriore `+Z`!
        m.add_ellipsoid(
            Vec3::new(side * eye_x, 1.688, 0.086 - 0.002 * fem),
            Vec3::new(0.0135, 0.0130, 0.0135),
            Quat::from_rotation_y(PI),
            SkinWeight::one(B_HEAD),
            [1.0, 1.0, 1.0, 1.0],
            12,
            16,
            |p| p,
        );
    }
    m
}

fn build_eyebrows_mesh(spec: &CharSpec) -> SkinnedMeshBuf {
    let mut m = SkinnedMeshBuf::default();
    let fem = if spec.female { 1.0f32 } else { 0.0f32 };
    let thick = if spec.female { 0.0038 } else { 0.0055 };
    for side in [-1.0f32, 1.0] {
        let rings = [
            LoftRing {
                center: Vec3::new(side * 0.014, 1.706, 0.098 - 0.002 * fem),
                right: Vec3::Y,
                forward: Vec3::Z,
                rx: thick,
                rz: 0.005,
                skin: SkinWeight::one(B_HEAD),
                color: [1.0, 1.0, 1.0, 1.0],
                v_coord: 0.0,
                profile: plain_profile,
            },
            LoftRing {
                center: Vec3::new(side * 0.032, 1.711, 0.096 - 0.002 * fem),
                right: Vec3::Y,
                forward: Vec3::Z,
                rx: thick * 0.95,
                rz: 0.005,
                skin: SkinWeight::one(B_HEAD),
                color: [1.0, 1.0, 1.0, 1.0],
                v_coord: 0.5,
                profile: plain_profile,
            },
            LoftRing {
                center: Vec3::new(side * 0.049, 1.705, 0.086 - 0.002 * fem),
                right: Vec3::Y,
                forward: Vec3::Z,
                rx: thick * 0.55,
                rz: 0.004,
                skin: SkinWeight::one(B_HEAD),
                color: [1.0, 1.0, 1.0, 1.0],
                v_coord: 1.0,
                profile: plain_profile,
            },
        ];
        m.add_loft(&rings, 6, true, true, 1.0);
    }
    m
}

fn build_hair_mesh(spec: &CharSpec) -> SkinnedMeshBuf {
    let mut m = SkinnedMeshBuf::default();
    let fem = if spec.female { 1.0f32 } else { 0.0f32 };
    let head_c = Vec3::new(0.0, 1.682, 0.008);
    let r_base = Vec3::new(0.093 - 0.003 * fem, 0.118, 0.105);

    // Calotta volumetrica di capelli che avvolge la nuca, le tempie e la sommità senza coprire il viso (`nz > 0.35 && ny < 0.38`).
    if !matches!(spec.hair_style, HairStyle::RogueHood | HairStyle::GuardHelm) {
        m.add_ellipsoid(
            head_c,
            r_base,
            Quat::IDENTITY,
            SkinWeight::one(B_HEAD),
            [1.0, 1.0, 1.0, 1.0],
            18,
            22,
            |mut p| {
                let ny = p.y / r_base.y;
                let nz = p.z / r_base.z;
                let nx = p.x / r_base.x;
                let strand_wave = 1.0 + 0.035 * (nx * 14.0 + ny * 6.0).sin();
                p.x *= strand_wave;
                p.z *= strand_wave;
                // Rientra sul volto anteriore per lasciare scoperti fronte, occhi e guance.
                if nz > 0.18 && ny < 0.44 {
                    let face_mask =
                        ((nz - 0.18) / 0.82).clamp(0.0, 1.0) * ((0.44 - ny) / 0.70).clamp(0.0, 1.0);
                    p.z -= face_mask * 0.065;
                    p.x *= 1.0 - face_mask * 0.25;
                }
                if ny < -0.58 && nz > -0.15 {
                    p.y = -0.58 * r_base.y;
                }
                p
            },
        );
    }

    match spec.hair_style {
        HairStyle::AdventurerParted | HairStyle::VillagerWavy => {
            // Ciuffi laterali mossi sulla fronte.
            for (side, lift) in [(-1.0f32, 0.008f32), (1.0, 0.002)] {
                m.add_ellipsoid(
                    Vec3::new(side * 0.044, 1.752 + lift, 0.072),
                    Vec3::new(0.044, 0.026, 0.038),
                    Quat::from_rotation_z(-side * 0.35) * Quat::from_rotation_y(side * 0.25),
                    SkinWeight::one(B_HEAD),
                    [1.0, 1.0, 1.0, 1.0],
                    10,
                    12,
                    |p| p,
                );
            }
        }
        HairStyle::WayfarerBeard
        | HairStyle::PriestShortBeard
        | HairStyle::VillagerCroppedBeard => {
            // Barba e baffi scolpiti in 3D attorno al mento e alla mandibola.
            let full = matches!(spec.hair_style, HairStyle::WayfarerBeard);
            m.add_ellipsoid(
                Vec3::new(0.0, if full { 1.592 } else { 1.602 }, 0.068),
                Vec3::new(0.062, if full { 0.062 } else { 0.045 }, 0.056),
                Quat::from_rotation_x(0.16),
                SkinWeight::two(B_HEAD, 0.88, B_NECK, 0.12),
                [0.95, 0.95, 0.95, 1.0],
                12,
                16,
                |mut p| {
                    if p.y > 0.015 && p.z > 0.01 {
                        p.z -= 0.018;
                    }
                    p
                },
            );
            // Baffi.
            for side in [-1.0f32, 1.0] {
                m.add_ellipsoid(
                    Vec3::new(side * 0.018, 1.638, 0.100),
                    Vec3::new(0.022, 0.008, 0.012),
                    Quat::from_rotation_z(-side * 0.28),
                    SkinWeight::one(B_HEAD),
                    [0.92, 0.92, 0.92, 1.0],
                    8,
                    10,
                    |p| p,
                );
            }
        }
        HairStyle::RogueHood => {
            // Cappuccio drappeggiato in stoffa scura con pizzetto sul mento.
            m.add_ellipsoid(
                Vec3::new(0.0, 1.682, -0.004),
                Vec3::new(0.106, 0.132, 0.122),
                Quat::IDENTITY,
                SkinWeight::two(B_HEAD, 0.82, B_NECK, 0.18),
                [1.0, 1.0, 1.0, 1.0],
                16,
                20,
                |mut p| {
                    let nz = p.z / 0.122;
                    let ny = p.y / 0.132;
                    // Apertura anteriore a cappuccio attorno agli occhi e al volto.
                    if nz > 0.22 && ny < 0.48 && ny > -0.65 {
                        p.z = 0.026;
                        p.x *= 1.06;
                    }
                    if nz < -0.5 && ny < 0.1 {
                        // Punta del cappuccio dietro la nuca.
                        p.z -= 0.035 * (1.0 - ny.abs());
                    }
                    p
                },
            );
            // Pizzetto.
            m.add_ellipsoid(
                Vec3::new(0.0, 1.594, 0.095),
                Vec3::new(0.022, 0.026, 0.020),
                Quat::IDENTITY,
                SkinWeight::one(B_HEAD),
                [0.9, 0.9, 0.9, 1.0],
                8,
                10,
                |p| p,
            );
        }
        HairStyle::GuardHelm => {
            // Coietto/sottocasco scuro e baffi della guardia (l'elmo d'acciaio è sul nodo gear_metal).
            for side in [-1.0f32, 1.0] {
                m.add_ellipsoid(
                    Vec3::new(side * 0.019, 1.638, 0.100),
                    Vec3::new(0.023, 0.008, 0.012),
                    Quat::from_rotation_z(-side * 0.24),
                    SkinWeight::one(B_HEAD),
                    [1.0, 1.0, 1.0, 1.0],
                    8,
                    10,
                    |p| p,
                );
            }
        }
        HairStyle::RangerBraid => {
            // Treccia posteriore articolata fra testa, collo e schiena + ciocche morbide ai lati.
            let braid_rings = [
                (Vec3::new(0.0, 1.63, -0.095), 0.026, SkinWeight::one(B_HEAD)),
                (
                    Vec3::new(0.0, 1.55, -0.108),
                    0.022,
                    SkinWeight::two(B_HEAD, 0.5, B_NECK, 0.5),
                ),
                (
                    Vec3::new(0.0, 1.46, -0.116),
                    0.019,
                    SkinWeight::two(B_NECK, 0.4, B_SPINE3, 0.6),
                ),
                (
                    Vec3::new(0.0, 1.37, -0.120),
                    0.014,
                    SkinWeight::one(B_SPINE3),
                ),
            ];
            let rings: Vec<LoftRing> = braid_rings
                .iter()
                .enumerate()
                .map(|(i, &(c, r, sk))| LoftRing {
                    center: c,
                    right: Vec3::X,
                    forward: Vec3::Z,
                    rx: r,
                    rz: r * 0.88,
                    skin: sk,
                    color: [1.0, 1.0, 1.0, 1.0],
                    v_coord: i as f32 * 0.35,
                    profile: fold_profile,
                })
                .collect();
            m.add_loft(&rings, 10, true, true, 1.0);
        }
        HairStyle::LongWaves => {
            // Chioma fluente sulle spalle con onde morbide.
            let wave_rings = [
                (
                    Vec3::new(0.0, 1.66, -0.03),
                    0.094,
                    0.092,
                    SkinWeight::one(B_HEAD),
                ),
                (
                    Vec3::new(0.0, 1.57, -0.045),
                    0.098,
                    0.082,
                    SkinWeight::two(B_HEAD, 0.6, B_NECK, 0.4),
                ),
                (
                    Vec3::new(0.0, 1.48, -0.060),
                    0.104,
                    0.072,
                    SkinWeight::two(B_NECK, 0.3, B_SPINE3, 0.7),
                ),
                (
                    Vec3::new(0.0, 1.40, -0.072),
                    0.088,
                    0.052,
                    SkinWeight::one(B_SPINE3),
                ),
            ];
            let rings: Vec<LoftRing> = wave_rings
                .iter()
                .enumerate()
                .map(|(i, &(c, rx, rz, sk))| LoftRing {
                    center: c,
                    right: Vec3::X,
                    forward: Vec3::Z,
                    rx,
                    rz,
                    skin: sk,
                    color: [1.0, 1.0, 1.0, 1.0],
                    v_coord: i as f32 * 0.33,
                    profile: fold_profile,
                })
                .collect();
            m.add_loft(&rings, 16, false, true, 1.0);
        }
        HairStyle::GatheredBun => {
            // Chignon raccolto dietro la nuca + bande morbide sulle tempie.
            m.add_ellipsoid(
                Vec3::new(0.0, 1.645, -0.108),
                Vec3::new(0.046, 0.044, 0.042),
                Quat::IDENTITY,
                SkinWeight::one(B_HEAD),
                [1.0, 1.0, 1.0, 1.0],
                12,
                14,
                |p| p,
            );
        }
    }

    m
}

/// Pelle del corpo: collo e mani scolpite (palmo, pollice opponibile e dita).
fn build_body_skin_mesh(spec: &CharSpec) -> SkinnedMeshBuf {
    let mut m = SkinnedMeshBuf::default();
    let fem = if spec.female { 1.0f32 } else { 0.0f32 };
    let neck_r = 0.054 - 0.006 * fem;

    // Collo cilindrico svasato verso i trapezi.
    let neck_rings = [
        LoftRing {
            center: Vec3::new(0.0, 1.47, 0.0),
            right: Vec3::X,
            forward: Vec3::Z,
            rx: neck_r * 1.24,
            rz: neck_r * 1.16,
            skin: SkinWeight::two(B_SPINE3, 0.7, B_NECK, 0.3),
            color: [1.0, 1.0, 1.0, 1.0],
            v_coord: 0.0,
            profile: plain_profile,
        },
        LoftRing {
            center: Vec3::new(0.0, 1.54, 0.006),
            right: Vec3::X,
            forward: Vec3::Z,
            rx: neck_r,
            rz: neck_r * 0.98,
            skin: SkinWeight::two(B_NECK, 0.8, B_HEAD, 0.2),
            color: [1.0, 1.0, 1.0, 1.0],
            v_coord: 0.5,
            profile: plain_profile,
        },
        LoftRing {
            center: Vec3::new(0.0, 1.60, 0.010),
            right: Vec3::X,
            forward: Vec3::Z,
            rx: neck_r * 0.96,
            rz: neck_r * 0.96,
            skin: SkinWeight::one(B_HEAD),
            color: [1.0, 1.0, 1.0, 1.0],
            v_coord: 1.0,
            profile: plain_profile,
        },
    ];
    m.add_loft(&neck_rings, 14, false, false, 1.0);

    // Mani sinistra (+X) e destra (-X): palmo metacarpale scolpito + 4 dita singole articolate + pollice opponibile!
    for (side, b_larm, b_hand, b_mid) in [
        (1.0f32, B_LARM_L, B_HAND_L, B_MID_L),
        (-1.0f32, B_LARM_R, B_HAND_R, B_MID_R),
    ] {
        let ax = side * 0.185;
        let scale = 1.0 - 0.09 * fem;
        // Palmo della mano (dal polso `y = 1.005` alle nocche `y = 0.908`).
        let palm_rings = [
            LoftRing {
                center: Vec3::new(ax, 1.005, 0.0),
                right: Vec3::X,
                forward: Vec3::Z,
                rx: 0.031 * scale,
                rz: 0.034 * scale,
                skin: SkinWeight::two(b_larm, 0.65, b_hand, 0.35),
                color: [1.0, 1.0, 1.0, 1.0],
                v_coord: 0.0,
                profile: plain_profile,
            },
            LoftRing {
                center: Vec3::new(ax, 0.956, 0.003),
                right: Vec3::X,
                forward: Vec3::Z,
                rx: 0.021 * scale,
                rz: 0.043 * scale,
                skin: SkinWeight::one(b_hand),
                color: [1.0, 0.99, 0.98, 1.0],
                v_coord: 0.45,
                profile: plain_profile,
            },
            LoftRing {
                center: Vec3::new(ax, 0.910, 0.005),
                right: Vec3::X,
                forward: Vec3::Z,
                rx: 0.019 * scale,
                rz: 0.044 * scale,
                skin: SkinWeight::one(b_hand),
                color: [0.99, 0.95, 0.94, 1.0],
                v_coord: 0.85,
                profile: plain_profile,
            },
        ];
        m.add_loft(&palm_rings, 12, true, true, 1.0);

        // 4 dita singole (indice, medio, anulare, mignolo) distribuite lungo Z con leggera curvatura naturale a riposo.
        for (z_off, f_len, f_rad) in [
            (0.030f32, 0.068f32, 0.0086f32),
            (0.010, 0.076, 0.0090),
            (-0.010, 0.071, 0.0085),
            (-0.029, 0.056, 0.0074),
        ] {
            let z0 = (0.005 + z_off) * scale;
            let len = f_len * scale;
            let r0 = f_rad * scale;
            let f_rings = [
                LoftRing {
                    center: Vec3::new(ax, 0.914, z0),
                    right: Vec3::X,
                    forward: Vec3::Z,
                    rx: r0 * 0.96,
                    rz: r0,
                    skin: SkinWeight::two(b_hand, 0.75, b_mid, 0.25),
                    color: [0.99, 0.95, 0.94, 1.0],
                    v_coord: 0.0,
                    profile: plain_profile,
                },
                LoftRing {
                    center: Vec3::new(ax - side * 0.004, 0.914 - len * 0.48, z0 + 0.002),
                    right: Vec3::X,
                    forward: Vec3::Z,
                    rx: r0 * 0.84,
                    rz: r0 * 0.86,
                    skin: SkinWeight::two(b_hand, 0.25, b_mid, 0.75),
                    color: [0.98, 0.93, 0.91, 1.0],
                    v_coord: 0.5,
                    profile: plain_profile,
                },
                LoftRing {
                    center: Vec3::new(ax - side * 0.010, 0.914 - len, z0 + 0.004),
                    right: Vec3::X,
                    forward: Vec3::Z,
                    rx: r0 * 0.64,
                    rz: r0 * 0.66,
                    skin: SkinWeight::one(b_mid),
                    color: [0.96, 0.90, 0.88, 1.0],
                    v_coord: 1.0,
                    profile: plain_profile,
                },
            ];
            m.add_loft(&f_rings, 8, true, true, 0.6);
        }

        // Pollice opponibile a 2 falangi in avanti (`+Z`).
        let th_rings = [
            LoftRing {
                center: Vec3::new(ax - side * 0.006, 0.958, 0.028 * scale),
                right: Vec3::X,
                forward: Vec3::Z,
                rx: 0.012 * scale,
                rz: 0.013 * scale,
                skin: SkinWeight::one(b_hand),
                color: [0.99, 0.96, 0.95, 1.0],
                v_coord: 0.0,
                profile: plain_profile,
            },
            LoftRing {
                center: Vec3::new(ax - side * 0.014, 0.930, 0.046 * scale),
                right: Vec3::X,
                forward: Vec3::Z,
                rx: 0.010 * scale,
                rz: 0.0105 * scale,
                skin: SkinWeight::one(b_hand),
                color: [0.98, 0.93, 0.91, 1.0],
                v_coord: 0.55,
                profile: plain_profile,
            },
            LoftRing {
                center: Vec3::new(ax - side * 0.018, 0.905, 0.055 * scale),
                right: Vec3::X,
                forward: Vec3::Z,
                rx: 0.0078 * scale,
                rz: 0.0082 * scale,
                skin: SkinWeight::two(b_hand, 0.65, b_mid, 0.35),
                color: [0.96, 0.90, 0.88, 1.0],
                v_coord: 1.0,
                profile: plain_profile,
            },
        ];
        m.add_loft(&th_rings, 8, true, true, 0.6);
    }

    m
}

/// Tunica / farsetto / veste superiore + maniche articolate (materiale `cloth_tunic_mat`, Charlie sheen).
fn build_tunic_mesh(spec: &CharSpec) -> SkinnedMeshBuf {
    let mut m = SkinnedMeshBuf::default();
    let fem = if spec.female { 1.0f32 } else { 0.0f32 };

    // Busto e gonnellino della tunica: se `long_robe`, scende morbido fino a metà polpaccio con pesi sulle gambe!
    let mut slices: Vec<(f32, f32, f32, f32)> = Vec::new();
    if spec.long_robe {
        slices.extend_from_slice(&[
            (0.26, 0.24, 0.20, 0.00),
            (0.46, 0.22, 0.18, 0.00),
            (0.68, 0.20, 0.16, 0.00),
            (0.86, 0.185 - 0.005 * fem, 0.145, 0.00),
        ]);
    } else {
        slices.extend_from_slice(&[
            (0.75, 0.195 - 0.010 * fem, 0.148, 0.00),
            (0.86, 0.182 - 0.012 * fem, 0.138, 0.00),
        ]);
    }
    slices.extend_from_slice(&[
        (0.96, 0.162 - 0.015 * fem, 0.122 - 0.008 * fem, 0.002),
        (1.06, 0.150 - 0.022 * fem, 0.115 - 0.010 * fem, 0.005),
        (1.18, 0.165 - 0.016 * fem, 0.125 + 0.006 * fem, 0.010),
        (1.31, 0.178 - 0.020 * fem, 0.132 + 0.012 * fem, 0.012),
        (1.39, 0.174 - 0.020 * fem, 0.120 - 0.004 * fem, 0.008),
        (1.445, 0.142 - 0.016 * fem, 0.102 - 0.005 * fem, 0.004),
        (1.495, 0.078 - 0.008 * fem, 0.075 - 0.005 * fem, 0.002),
    ]);

    let trim_col = [
        (spec.secondary_rgb[0] / spec.tunic_rgb[0].max(0.08)).clamp(0.35, 2.4),
        (spec.secondary_rgb[1] / spec.tunic_rgb[1].max(0.08)).clamp(0.35, 2.4),
        (spec.secondary_rgb[2] / spec.tunic_rgb[2].max(0.08)).clamp(0.35, 2.4),
        1.0,
    ];
    let n_slices = slices.len();
    let rings: Vec<LoftRing> = slices
        .iter()
        .enumerate()
        .map(|(idx, &(y, rx, rz, dz))| {
            let sk = if y < 0.84 {
                // La veste lunga è pesata equamente sulle due cosce/polpacci per accompagnare il passo.
                if y < 0.48 {
                    SkinWeight::two(B_CALF_L, 0.5, B_CALF_R, 0.5)
                } else {
                    SkinWeight::two(B_THIGH_L, 0.5, B_THIGH_R, 0.5)
                }
            } else {
                torso_skin_at(y)
            };
            // Bordatura sartoriale a contrasto (`secondary_rgb`) sull'orlo inferiore e sul colletto!
            let col = if idx == 0 || idx + 1 == n_slices {
                trim_col
            } else {
                [1.0, 1.0, 1.0, 1.0]
            };
            LoftRing {
                center: Vec3::new(0.0, y, dz),
                right: Vec3::X,
                forward: Vec3::Z,
                rx,
                rz,
                skin: sk,
                color: col,
                v_coord: (1.52 - y) * 1.6,
                profile: fold_profile,
            }
        })
        .collect();
    m.add_loft(&rings, 24, true, true, 2.2);

    // Colletto rialzato cucito in rilievo attorno alla base del collo.
    let collar_rings = [
        LoftRing {
            center: Vec3::new(0.0, 1.482, 0.003),
            right: Vec3::X,
            forward: Vec3::Z,
            rx: 0.084 - 0.008 * fem,
            rz: 0.080 - 0.005 * fem,
            skin: SkinWeight::two(B_SPINE3, 0.6, B_NECK, 0.4),
            color: trim_col,
            v_coord: 0.0,
            profile: plain_profile,
        },
        LoftRing {
            center: Vec3::new(0.0, 1.514, 0.005),
            right: Vec3::X,
            forward: Vec3::Z,
            rx: 0.072 - 0.007 * fem,
            rz: 0.070 - 0.004 * fem,
            skin: SkinWeight::two(B_SPINE3, 0.3, B_NECK, 0.7),
            color: trim_col,
            v_coord: 0.18,
            profile: plain_profile,
        },
    ];
    m.add_loft(&collar_rings, 18, false, true, 1.6);

    // Mantellina / pellegrina sulle spalle per viandante, arciera, ladro e prete.
    if spec.capelet {
        let cape_rings = [
            LoftRing {
                center: Vec3::new(0.0, 1.28, -0.012),
                right: Vec3::X,
                forward: Vec3::Z,
                rx: 0.245 - 0.018 * fem,
                rz: 0.165,
                skin: SkinWeight::two(B_SPINE2, 0.4, B_SPINE3, 0.6),
                color: [0.82, 0.80, 0.78, 1.0],
                v_coord: 0.0,
                profile: fold_profile,
            },
            LoftRing {
                center: Vec3::new(0.0, 1.40, -0.006),
                right: Vec3::X,
                forward: Vec3::Z,
                rx: 0.228 - 0.018 * fem,
                rz: 0.142,
                skin: SkinWeight::one(B_SPINE3),
                color: [0.88, 0.86, 0.84, 1.0],
                v_coord: 0.5,
                profile: fold_profile,
            },
            LoftRing {
                center: Vec3::new(0.0, 1.505, 0.002),
                right: Vec3::X,
                forward: Vec3::Z,
                rx: 0.092,
                rz: 0.088,
                skin: SkinWeight::two(B_SPINE3, 0.5, B_NECK, 0.5),
                color: [0.92, 0.90, 0.88, 1.0],
                v_coord: 1.0,
                profile: plain_profile,
            },
        ];
        m.add_loft(&cape_rings, 20, false, true, 2.0);
    }

    // Maniche articolate con spalla deltoidea arrotondata che si raccorda morbidamente al colletto.
    let arm_scale = 1.0 - 0.12 * fem;
    for (side, b_clav, b_uarm, b_larm) in [
        (1.0f32, B_CLAV_L, B_UARM_L, B_LARM_L),
        (-1.0f32, B_CLAV_R, B_UARM_R, B_LARM_R),
    ] {
        let ax = side * 0.185;
        let sleeve = [
            (
                ax * 0.68,
                1.455,
                0.052 * arm_scale,
                SkinWeight::two(B_SPINE3, 0.45, b_clav, 0.55),
            ),
            (
                ax * 0.88,
                1.425,
                0.060 * arm_scale,
                SkinWeight::two(b_clav, 0.45, b_uarm, 0.55),
            ),
            (ax * 0.98, 1.365, 0.058 * arm_scale, SkinWeight::one(b_uarm)),
            (
                ax,
                1.22,
                0.052 * arm_scale,
                SkinWeight::two(b_uarm, 0.65, b_larm, 0.35),
            ),
            (
                ax,
                1.16,
                0.050 * arm_scale,
                SkinWeight::two(b_uarm, 0.25, b_larm, 0.75),
            ),
            (ax, 1.06, 0.046 * arm_scale, SkinWeight::one(b_larm)),
            (ax, 0.99, 0.041 * arm_scale, SkinWeight::one(b_larm)),
        ];
        let s_rings: Vec<LoftRing> = sleeve
            .iter()
            .rev()
            .enumerate()
            .map(|(si, &(cx, y, r, sk))| LoftRing {
                center: Vec3::new(cx, y, 0.0),
                right: Vec3::X,
                forward: Vec3::Z,
                rx: r,
                rz: r * 1.04,
                skin: sk,
                color: if si == 0 {
                    trim_col
                } else {
                    [1.0, 1.0, 1.0, 1.0]
                },
                v_coord: (1.50 - y) * 2.0,
                profile: fold_profile,
            })
            .collect();
        m.add_loft(&s_rings, 14, true, true, 1.2);
    }

    m
}

/// Brache / pantaloni articolati sulle cosce e sui polpacci fino al bordo degli stivali (`y = 0.28`).
fn build_trousers_mesh(spec: &CharSpec) -> SkinnedMeshBuf {
    let mut m = SkinnedMeshBuf::default();
    let fem = if spec.female { 1.0f32 } else { 0.0f32 };
    let leg_scale = 1.0 - 0.08 * fem;

    for (side, b_thigh, b_calf) in [
        (1.0f32, B_THIGH_L, B_CALF_L),
        (-1.0f32, B_THIGH_R, B_CALF_R),
    ] {
        let lx = side * 0.092;
        let slices = [
            (
                0.27,
                0.054 * leg_scale,
                0.058 * leg_scale,
                0.002,
                SkinWeight::one(b_calf),
            ),
            (
                0.39,
                0.064 * leg_scale,
                0.068 * leg_scale,
                -0.004,
                SkinWeight::one(b_calf),
            ),
            (
                0.47,
                0.062 * leg_scale,
                0.065 * leg_scale,
                0.010,
                SkinWeight::two(b_thigh, 0.35, b_calf, 0.65),
            ),
            (
                0.53,
                0.066 * leg_scale,
                0.069 * leg_scale,
                0.008,
                SkinWeight::two(b_thigh, 0.70, b_calf, 0.30),
            ),
            (
                0.70,
                0.078 * leg_scale,
                0.082 * leg_scale,
                0.002,
                SkinWeight::one(b_thigh),
            ),
            (
                0.89,
                0.088 * leg_scale,
                0.094 * leg_scale,
                0.000,
                SkinWeight::two(B_PELVIS, 0.35, b_thigh, 0.65),
            ),
        ];
        let rings: Vec<LoftRing> = slices
            .iter()
            .map(|&(y, rx, rz, dz, sk)| LoftRing {
                center: Vec3::new(lx, y, dz),
                right: Vec3::X,
                forward: Vec3::Z,
                rx,
                rz,
                skin: sk,
                color: [1.0, 1.0, 1.0, 1.0],
                v_coord: y * 2.0,
                profile: fold_profile,
            })
            .collect();
        m.add_loft(&rings, 14, true, true, 1.2);
    }

    m
}

/// Cintura con fibbia e scarsella, stivali in cuoio con suola a `Y = 0.0`, bracciali ed eventuale
/// elmo/spallacci della guardia (`leather_metal_mat`).
fn build_gear_mesh(spec: &CharSpec) -> SkinnedMeshBuf {
    let mut m = SkinnedMeshBuf::default();
    let fem = if spec.female { 1.0f32 } else { 0.0f32 };

    // Cintura scolpita in vita (`y = 0.99..1.05`).
    let belt_rx = 0.162 - 0.020 * fem;
    let belt_rz = 0.126 - 0.010 * fem;
    let belt_rings = [
        LoftRing {
            center: Vec3::new(0.0, 0.995, 0.004),
            right: Vec3::X,
            forward: Vec3::Z,
            rx: belt_rx,
            rz: belt_rz,
            skin: torso_skin_at(1.00),
            color: [1.0, 1.0, 1.0, 1.0],
            v_coord: 0.0,
            profile: plain_profile,
        },
        LoftRing {
            center: Vec3::new(0.0, 1.045, 0.005),
            right: Vec3::X,
            forward: Vec3::Z,
            rx: belt_rx * 0.98,
            rz: belt_rz * 0.98,
            skin: torso_skin_at(1.04),
            color: [1.0, 1.0, 1.0, 1.0],
            v_coord: 0.25,
            profile: plain_profile,
        },
    ];
    m.add_loft(&belt_rings, 20, true, true, 2.0);

    // Fibbia forgiata 3D sul fronte della cintura + puntale pendente.
    m.add_ellipsoid(
        Vec3::new(0.0, 1.020, belt_rz + 0.008),
        Vec3::new(0.026, 0.030, 0.010),
        Quat::IDENTITY,
        torso_skin_at(1.02),
        [1.35, 1.22, 0.96, 1.0],
        8,
        12,
        |mut p| {
            let hole = (-((p.x / 0.012).powi(2)) - ((p.y / 0.014).powi(2))).exp();
            p.z -= hole * 0.006;
            p
        },
    );

    // Scarsella / borsa da cintura sul fianco sinistro con patta superiore.
    m.add_ellipsoid(
        Vec3::new(belt_rx + 0.012, 0.965, 0.025),
        Vec3::new(0.026, 0.048, 0.042),
        Quat::from_rotation_z(-0.14),
        SkinWeight::two(B_PELVIS, 0.6, B_SPINE1, 0.4),
        [0.88, 0.84, 0.80, 1.0],
        10,
        12,
        |p| p,
    );

    // Bracciali sagomati in cuoio/acciaio sugli avambracci (per avventuriero, guardia, arciera e ladro).
    if matches!(
        spec.name,
        "giocatore" | "guardia" | "arciera" | "ladro" | "viandante"
    ) {
        let arm_scale = 1.0 - 0.12 * fem;
        for (side, b_larm) in [(1.0f32, B_LARM_L), (-1.0f32, B_LARM_R)] {
            let ax = side * 0.185;
            let bracer = [
                LoftRing {
                    center: Vec3::new(ax, 1.002, 0.0),
                    right: Vec3::X,
                    forward: Vec3::Z,
                    rx: 0.044 * arm_scale,
                    rz: 0.046 * arm_scale,
                    skin: SkinWeight::one(b_larm),
                    color: [0.94, 0.92, 0.90, 1.0],
                    v_coord: 0.0,
                    profile: plain_profile,
                },
                LoftRing {
                    center: Vec3::new(ax, 1.115, 0.0),
                    right: Vec3::X,
                    forward: Vec3::Z,
                    rx: 0.050 * arm_scale,
                    rz: 0.052 * arm_scale,
                    skin: SkinWeight::one(b_larm),
                    color: [1.0, 0.98, 0.96, 1.0],
                    v_coord: 0.45,
                    profile: plain_profile,
                },
            ];
            m.add_loft(&bracer, 12, true, true, 1.0);
        }
    }

    // Stivali medievali con risvolto al polpaccio (`y = 0.30`), collo alla caviglia (`y = 0.09`) e piede appoggiato a `Y = 0.0`!
    for (side, b_calf, b_foot, b_ball) in [
        (1.0f32, B_CALF_L, B_FOOT_L, B_BALL_L),
        (-1.0f32, B_CALF_R, B_FOOT_R, B_BALL_R),
    ] {
        let lx = side * 0.092;
        let shank_rings = [
            LoftRing {
                center: Vec3::new(lx, 0.085, 0.005),
                right: Vec3::X,
                forward: Vec3::Z,
                rx: 0.048,
                rz: 0.056,
                skin: SkinWeight::two(b_calf, 0.35, b_foot, 0.65),
                color: [0.95, 0.95, 0.95, 1.0],
                v_coord: 0.0,
                profile: plain_profile,
            },
            LoftRing {
                center: Vec3::new(lx, 0.19, 0.002),
                right: Vec3::X,
                forward: Vec3::Z,
                rx: 0.055,
                rz: 0.060,
                skin: SkinWeight::one(b_calf),
                color: [1.0, 1.0, 1.0, 1.0],
                v_coord: 0.4,
                profile: plain_profile,
            },
            LoftRing {
                center: Vec3::new(lx, 0.295, 0.002),
                right: Vec3::X,
                forward: Vec3::Z,
                rx: 0.064,
                rz: 0.068,
                skin: SkinWeight::one(b_calf),
                color: [1.05, 1.02, 1.0, 1.0],
                v_coord: 0.8,
                profile: plain_profile,
            },
        ];
        m.add_loft(&shank_rings, 14, true, true, 1.2);

        // Piede dello stivale scolpito lungo `+Z` (tallone `z = -0.055` -> punta `z = +0.185`, suola piatta a `Y = 0.0`).
        let foot_slices = [
            (-0.055, 0.042, 0.042, 0.042, SkinWeight::one(b_foot)),
            (0.010, 0.048, 0.048, 0.048, SkinWeight::one(b_foot)),
            (
                0.085,
                0.050,
                0.036,
                0.036,
                SkinWeight::two(b_foot, 0.45, b_ball, 0.55),
            ),
            (0.145, 0.045, 0.028, 0.028, SkinWeight::one(b_ball)),
            (0.185, 0.026, 0.018, 0.020, SkinWeight::one(b_ball)),
        ];
        let foot_rings: Vec<LoftRing> = foot_slices
            .iter()
            .map(|&(z, rx, ry, yc, sk)| LoftRing {
                center: Vec3::new(lx, yc, z),
                right: Vec3::X,
                forward: Vec3::Y,
                rx,
                rz: ry,
                skin: sk,
                color: [0.92, 0.90, 0.88, 1.0],
                v_coord: (z + 0.06) * 3.0,
                profile: |a: f32| {
                    // Appiattisce la suola inferiore (`cos(a) < 0` poiché `forward = +Y`) esattamente a `Y = 0.0`!
                    if a.cos() < 0.0 {
                        (1.04, 0.98, 0.0)
                    } else {
                        (1.0, 1.0, 0.0)
                    }
                },
            })
            .collect();
        m.add_loft(&foot_rings, 14, true, true, 1.0);
    }

    // Spallacci metallici ed elmo a cappello d'arme per la guardia.
    if spec.pauldrons {
        for (side, b_uarm) in [(1.0f32, B_UARM_L), (-1.0f32, B_UARM_R)] {
            m.add_ellipsoid(
                Vec3::new(side * 0.20, 1.46, 0.0),
                Vec3::new(0.072, 0.058, 0.075),
                Quat::from_rotation_z(-side * 0.30),
                SkinWeight::two(B_SPINE3, 0.4, b_uarm, 0.6),
                [1.0, 1.0, 1.0, 1.0],
                10,
                14,
                |mut p| {
                    if p.y < 0.0 {
                        p.y *= 0.35;
                    }
                    p
                },
            );
        }
        // Elmo in acciaio brunito con cresta longitudinale, tesa ribattuta e nasale protettivo.
        m.add_ellipsoid(
            Vec3::new(0.0, 1.728, 0.006),
            Vec3::new(0.103, 0.097, 0.115),
            Quat::from_rotation_x(-0.08),
            SkinWeight::one(B_HEAD),
            [1.0, 1.0, 1.0, 1.0],
            16,
            22,
            |mut p| {
                let crest = (-((p.x / 0.014).powi(2))).exp() * (p.y / 0.097).max(0.0);
                p.y += crest * 0.012;
                if p.y < -0.015 {
                    let brim = ((-p.y - 0.015) / 0.06).clamp(0.0, 1.0);
                    p.x *= 1.0 + brim * 0.27;
                    p.z *= 1.0 + brim * 0.25;
                    p.y = -0.032;
                }
                p
            },
        );
        // Paranaso forgiato e pettorale corazzato della guardia.
        m.add_ellipsoid(
            Vec3::new(0.0, 1.685, 0.118),
            Vec3::new(0.009, 0.032, 0.007),
            Quat::IDENTITY,
            SkinWeight::one(B_HEAD),
            [0.95, 0.95, 0.98, 1.0],
            6,
            8,
            |p| p,
        );
        let cuirass = [
            LoftRing {
                center: Vec3::new(0.0, 1.07, 0.008),
                right: Vec3::X,
                forward: Vec3::Z,
                rx: 0.158,
                rz: 0.123,
                skin: torso_skin_at(1.07),
                color: [0.94, 0.95, 0.98, 1.0],
                v_coord: 0.0,
                profile: plain_profile,
            },
            LoftRing {
                center: Vec3::new(0.0, 1.28, 0.014),
                right: Vec3::X,
                forward: Vec3::Z,
                rx: 0.184,
                rz: 0.140,
                skin: torso_skin_at(1.28),
                color: [1.0, 1.0, 1.02, 1.0],
                v_coord: 0.5,
                profile: plain_profile,
            },
            LoftRing {
                center: Vec3::new(0.0, 1.43, 0.008),
                right: Vec3::X,
                forward: Vec3::Z,
                rx: 0.156,
                rz: 0.115,
                skin: torso_skin_at(1.43),
                color: [0.96, 0.97, 1.0, 1.0],
                v_coord: 1.0,
                profile: plain_profile,
            },
        ];
        m.add_loft(&cuirass, 20, true, true, 1.8);
    }

    m
}

// ---------------------------------------------------------------------------------------------
// Texture PBR dedicate per pelle, trama stoffa, cuoio/metallo, capelli e iride
// ---------------------------------------------------------------------------------------------

#[inline]
fn smoothstep_f(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn generate_character_textures(tex_dir: &Path) -> Result<(), String> {
    fs::create_dir_all(tex_dir).map_err(|e| e.to_string())?;
    const SZ: usize = 512;

    // 1. Iride e sclera dell'occhio (`eye_iris.png`, 512×512, iride centrata in `(0.5, 0.5)`).
    let mut eye = RgbaImage::new(SZ as u32, SZ as u32);
    for y in 0..SZ as u32 {
        for x in 0..SZ as u32 {
            let u = (x as f32 + 0.5) / SZ as f32 - 0.5;
            let v = (y as f32 + 0.5) / SZ as f32 - 0.5;
            let r = (u * u + v * v).sqrt();
            let ang = v.atan2(u);
            let lid_ao = 1.0 - smoothstep_f(0.04, 0.28, -v) * 0.18;
            let col = if r < 0.082 {
                // Pupilla profonda.
                Vec3::new(0.02, 0.02, 0.03)
            } else if r < 0.228 {
                // Iride nocciola-ambra con cripte stromali radiali, collaretto e anello limbico scuro.
                let t = (r - 0.082) / (0.228 - 0.082);
                let fibers = ((ang * 34.0 + (r * 28.0).sin() * 0.4).sin() * 0.5 + 0.5) * 0.55
                    + ((ang * 67.0 - r * 24.0).cos() * 0.5 + 0.5) * 0.45;
                let collarette = (-((t - 0.34) * 7.5).powi(2)).exp() * 0.25;
                let inner = Vec3::new(0.50, 0.31, 0.13);
                let outer = Vec3::new(0.22, 0.33, 0.22);
                let limbal = 1.0 - ((t - 0.74).max(0.0) / 0.26).powi(2) * 0.78;
                (inner.lerp(outer, t) * (0.74 + 0.44 * fibers)
                    + Vec3::new(0.18, 0.12, 0.04) * collarette)
                    * limbal
                    * lid_ao
            } else {
                // Sclera naturale caldo-avorio con lieve sfumatura vascolare periferica.
                let edge = ((r - 0.228) / 0.45).clamp(0.0, 1.0);
                Vec3::new(0.95, 0.93, 0.90).lerp(Vec3::new(0.85, 0.77, 0.75), edge * 0.58) * lid_ao
            };
            eye.put_pixel(
                x,
                y,
                Rgba([
                    (col.x.clamp(0.0, 1.0) * 255.0) as u8,
                    (col.y.clamp(0.0, 1.0) * 255.0) as u8,
                    (col.z.clamp(0.0, 1.0) * 255.0) as u8,
                    255,
                ]),
            );
        }
    }
    eye.save(tex_dir.join("eye_iris.png"))
        .map_err(|e| e.to_string())?;

    // 2. Micro-trama tessile a spina di pesce (`cloth_weave.png` + `cloth_weave_nor.png`, 512×512).
    let mut cloth = RgbaImage::new(SZ as u32, SZ as u32);
    let mut cloth_nor = RgbaImage::new(SZ as u32, SZ as u32);
    let mut h_grid = vec![0.0f32; SZ * SZ];
    for y in 0..SZ {
        for x in 0..SZ {
            let u = x as f32 / SZ as f32;
            let v = y as f32 / SZ as f32;
            let wu = (u * 96.0 * TAU).sin();
            let wv = (v * 96.0 * TAU).sin();
            let twill = ((x / 2 + y / 2) % 3) == 0;
            let th = if twill {
                wu.abs() * 0.72 + 0.28
            } else {
                wv.abs() * 0.72 + 0.28
            };
            let slub = ((u * 19.0 * TAU).sin() * (v * 13.0 * TAU).cos()) * 0.04;
            let fold = ((u * 3.0 * TAU).sin() * (v * 2.0 * TAU).cos()) * 0.075;
            h_grid[y * SZ + x] = th * 0.58 + slub + fold;
            let shade = (0.85 + 0.19 * th + slub + fold).clamp(0.68, 1.0);
            let b = (shade * 255.0) as u8;
            cloth.put_pixel(
                x as u32,
                y as u32,
                Rgba([b, b, (b as f32 * 0.99) as u8, 255]),
            );
        }
    }
    write_normal_from_heights(&h_grid, SZ, 3.0, &mut cloth_nor);
    cloth
        .save(tex_dir.join("cloth_weave.png"))
        .map_err(|e| e.to_string())?;
    cloth_nor
        .save(tex_dir.join("cloth_weave_nor.png"))
        .map_err(|e| e.to_string())?;

    // 3. Ciocche anisotrope multi-scala dei capelli (`hair_strands.png` + `hair_strands_nor.png`, 512×512).
    let mut hair = RgbaImage::new(SZ as u32, SZ as u32);
    let mut hair_nor = RgbaImage::new(SZ as u32, SZ as u32);
    for y in 0..SZ {
        for x in 0..SZ {
            let u = x as f32 / SZ as f32;
            let v = y as f32 / SZ as f32;
            let lock = ((u * 18.0 + (v * 2.0 * TAU).sin() * 0.22) * TAU).sin() * 0.5 + 0.5;
            let s1 = ((u * 54.0 + (v * 3.0 * TAU).sin() * 0.35) * TAU).sin() * 0.5 + 0.5;
            let s2 = ((u * 164.0 + (v * 5.0 * TAU).cos() * 0.15) * TAU).sin() * 0.5 + 0.5;
            let h = lock * 0.30 + s1 * 0.44 + s2 * 0.26;
            h_grid[y * SZ + x] = h;
            let root_tip = 0.88 + 0.14 * (v * PI).sin();
            let b = (((0.72 + 0.36 * h) * root_tip).clamp(0.0, 1.0) * 255.0) as u8;
            hair.put_pixel(x as u32, y as u32, Rgba([b, b, b, 255]));
        }
    }
    write_normal_from_heights(&h_grid, SZ, 3.4, &mut hair_nor);
    hair.save(tex_dir.join("hair_strands.png"))
        .map_err(|e| e.to_string())?;
    hair_nor
        .save(tex_dir.join("hair_strands_nor.png"))
        .map_err(|e| e.to_string())?;

    // 4. Grana naturale del cuoio pieno fiore / metallo battuto (`leather_grain_nor.png`, 512×512).
    let mut leather_nor = RgbaImage::new(SZ as u32, SZ as u32);
    for y in 0..SZ {
        for x in 0..SZ {
            let u = x as f32 / SZ as f32;
            let v = y as f32 / SZ as f32;
            let pebble = ((u * 46.0 * TAU).sin() * (v * 46.0 * TAU).cos()) * 0.5 + 0.5;
            let fine = ((u * 124.0 * TAU + 1.1).sin() * (v * 116.0 * TAU).sin()) * 0.5 + 0.5;
            h_grid[y * SZ + x] = pebble * 0.58 + fine * 0.42;
        }
    }
    write_normal_from_heights(&h_grid, SZ, 2.3, &mut leather_nor);
    leather_nor
        .save(tex_dir.join("leather_grain_nor.png"))
        .map_err(|e| e.to_string())?;

    // 5. Micro-porosità epidermica naturale (`skin_pore.png` + `skin_pore_nor.png`, 512×512).
    let mut skin_alb = RgbaImage::new(SZ as u32, SZ as u32);
    let mut skin_nor = RgbaImage::new(SZ as u32, SZ as u32);
    for y in 0..SZ {
        for x in 0..SZ {
            let u = x as f32 / SZ as f32;
            let v = y as f32 / SZ as f32;
            let p1 = ((u * 82.0 * TAU + (v * 11.0 * TAU).sin() * 0.5).sin()
                * (v * 84.0 * TAU + (u * 13.0 * TAU).cos() * 0.5).cos())
                * 0.5
                + 0.5;
            let p2 = ((u * 176.0 * TAU + 0.7).sin() * (v * 168.0 * TAU + 1.3).sin()) * 0.5 + 0.5;
            let mottling = ((u * 7.0 * TAU).sin() * (v * 6.0 * TAU).cos()) * 0.5 + 0.5;
            let pore = 1.0 - (1.0 - p1).powi(3) * 0.45;
            h_grid[y * SZ + x] = pore * 0.65 + p2 * 0.35;
            let r = (0.97 + 0.03 * mottling) * (0.96 + 0.04 * pore);
            let g = (0.965 + 0.025 * pore) * (0.985 + 0.015 * (1.0 - mottling));
            let b = (0.96 + 0.025 * pore) * (0.985 + 0.015 * (1.0 - mottling));
            skin_alb.put_pixel(
                x as u32,
                y as u32,
                Rgba([
                    (r.clamp(0.0, 1.0) * 255.0) as u8,
                    (g.clamp(0.0, 1.0) * 255.0) as u8,
                    (b.clamp(0.0, 1.0) * 255.0) as u8,
                    255,
                ]),
            );
        }
    }
    write_normal_from_heights(&h_grid, SZ, 1.25, &mut skin_nor);
    skin_alb
        .save(tex_dir.join("skin_pore.png"))
        .map_err(|e| e.to_string())?;
    skin_nor
        .save(tex_dir.join("skin_pore_nor.png"))
        .map_err(|e| e.to_string())?;

    Ok(())
}

fn write_normal_from_heights(h: &[f32], n: usize, strength: f32, out: &mut RgbaImage) {
    for y in 0..n {
        let ym = (y + n - 1) % n;
        let yp = (y + 1) % n;
        for x in 0..n {
            let xm = (x + n - 1) % n;
            let xp = (x + 1) % n;
            let dx = (h[y * n + xp] - h[y * n + xm]) * strength;
            let dy = (h[yp * n + x] - h[ym * n + x]) * strength;
            let v = Vec3::new(-dx, dy, 1.0).normalize();
            out.put_pixel(
                x as u32,
                y as u32,
                Rgba([
                    ((v.x * 0.5 + 0.5) * 255.0) as u8,
                    ((v.y * 0.5 + 0.5) * 255.0) as u8,
                    ((v.z * 0.5 + 0.5) * 255.0) as u8,
                    255,
                ]),
            );
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Scrittura binaria glTF 2.0 per ciascun personaggio
// ---------------------------------------------------------------------------------------------

struct BinBuilder {
    bytes: Vec<u8>,
    views: Vec<Value>,
    accessors: Vec<Value>,
}

impl BinBuilder {
    fn new() -> Self {
        Self {
            bytes: Vec::new(),
            views: Vec::new(),
            accessors: Vec::new(),
        }
    }

    fn pad4(&mut self) {
        while !self.bytes.len().is_multiple_of(4) {
            self.bytes.push(0);
        }
    }

    fn push_raw_view(&mut self, data: &[u8], target: Option<u32>) -> usize {
        self.pad4();
        let offset = self.bytes.len();
        self.bytes.extend_from_slice(data);
        let idx = self.views.len();
        let mut v = json!({
            "buffer": 0,
            "byteOffset": offset,
            "byteLength": data.len(),
        });
        if let Some(t) = target {
            v["target"] = json!(t);
        }
        self.views.push(v);
        idx
    }

    fn push_f32_scalar(&mut self, vals: &[f32]) -> usize {
        let mut raw = Vec::with_capacity(vals.len() * 4);
        let (mut lo, mut hi) = (f32::INFINITY, f32::NEG_INFINITY);
        for &x in vals {
            lo = lo.min(x);
            hi = hi.max(x);
            raw.extend_from_slice(&x.to_le_bytes());
        }
        let bv = self.push_raw_view(&raw, None);
        let acc = self.accessors.len();
        self.accessors.push(json!({
            "bufferView": bv,
            "componentType": 5126,
            "count": vals.len(),
            "type": "SCALAR",
            "min": [lo],
            "max": [hi],
        }));
        acc
    }

    fn push_vec3(&mut self, vals: &[[f32; 3]], target: Option<u32>, with_bounds: bool) -> usize {
        let mut raw = Vec::with_capacity(vals.len() * 12);
        let mut lo = Vec3::INFINITY;
        let mut hi = Vec3::NEG_INFINITY;
        for v in vals {
            let p = Vec3::from_array(*v);
            lo = lo.min(p);
            hi = hi.max(p);
            for c in v {
                raw.extend_from_slice(&c.to_le_bytes());
            }
        }
        let bv = self.push_raw_view(&raw, target);
        let acc = self.accessors.len();
        let mut obj = json!({
            "bufferView": bv,
            "componentType": 5126,
            "count": vals.len(),
            "type": "VEC3",
        });
        if with_bounds && !vals.is_empty() {
            obj["min"] = json!([lo.x, lo.y, lo.z]);
            obj["max"] = json!([hi.x, hi.y, hi.z]);
        }
        self.accessors.push(obj);
        acc
    }

    fn push_vec2(&mut self, vals: &[[f32; 2]], target: Option<u32>) -> usize {
        let mut raw = Vec::with_capacity(vals.len() * 8);
        for v in vals {
            for c in v {
                raw.extend_from_slice(&c.to_le_bytes());
            }
        }
        let bv = self.push_raw_view(&raw, target);
        let acc = self.accessors.len();
        self.accessors.push(json!({
            "bufferView": bv,
            "componentType": 5126,
            "count": vals.len(),
            "type": "VEC2",
        }));
        acc
    }

    fn push_vec4(&mut self, vals: &[[f32; 4]], target: Option<u32>) -> usize {
        let mut raw = Vec::with_capacity(vals.len() * 16);
        for v in vals {
            for c in v {
                raw.extend_from_slice(&c.to_le_bytes());
            }
        }
        let bv = self.push_raw_view(&raw, target);
        let acc = self.accessors.len();
        self.accessors.push(json!({
            "bufferView": bv,
            "componentType": 5126,
            "count": vals.len(),
            "type": "VEC4",
        }));
        acc
    }

    fn push_joints_u16(&mut self, vals: &[[u16; 4]]) -> usize {
        let mut raw = Vec::with_capacity(vals.len() * 8);
        for v in vals {
            for c in v {
                raw.extend_from_slice(&c.to_le_bytes());
            }
        }
        let bv = self.push_raw_view(&raw, Some(34962));
        let acc = self.accessors.len();
        self.accessors.push(json!({
            "bufferView": bv,
            "componentType": 5123,
            "count": vals.len(),
            "type": "VEC4",
        }));
        acc
    }

    fn push_indices_u32(&mut self, vals: &[u32]) -> usize {
        let mut raw = Vec::with_capacity(vals.len() * 4);
        for &i in vals {
            raw.extend_from_slice(&i.to_le_bytes());
        }
        let bv = self.push_raw_view(&raw, Some(34963));
        let acc = self.accessors.len();
        self.accessors.push(json!({
            "bufferView": bv,
            "componentType": 5125,
            "count": vals.len(),
            "type": "SCALAR",
        }));
        acc
    }

    fn push_mat4(&mut self, mats: &[Mat4]) -> usize {
        let mut raw = Vec::with_capacity(mats.len() * 64);
        for m in mats {
            for c in m.to_cols_array() {
                raw.extend_from_slice(&c.to_le_bytes());
            }
        }
        let bv = self.push_raw_view(&raw, None);
        let acc = self.accessors.len();
        self.accessors.push(json!({
            "bufferView": bv,
            "componentType": 5126,
            "count": mats.len(),
            "type": "MAT4",
        }));
        acc
    }

    fn push_mesh(&mut self, m: &SkinnedMeshBuf, mat_idx: usize) -> Value {
        let pos_acc = self.push_vec3(&m.pos, Some(34962), true);
        let nor_acc = self.push_vec3(&m.nor, Some(34962), false);
        let uv_acc = self.push_vec2(&m.uv, Some(34962));
        let col_acc = self.push_vec4(&m.col, Some(34962));
        let jnt_acc = self.push_joints_u16(&m.joints);
        let wgt_acc = self.push_vec4(&m.weights, Some(34962));
        let idx_acc = self.push_indices_u32(&m.idx);
        json!({
            "primitives": [{
                "attributes": {
                    "POSITION": pos_acc,
                    "NORMAL": nor_acc,
                    "TEXCOORD_0": uv_acc,
                    "COLOR_0": col_acc,
                    "JOINTS_0": jnt_acc,
                    "WEIGHTS_0": wgt_acc,
                },
                "indices": idx_acc,
                "material": mat_idx,
                "mode": 4
            }]
        })
    }
}

fn export_character(out_dir: &Path, spec: &CharSpec) -> Result<(), String> {
    let skeleton = build_skeleton();
    let bind_world = compute_bind_matrices(&skeleton);
    let ibms: Vec<Mat4> = bind_world.iter().map(|m| m.inverse()).collect();

    let mut bin = BinBuilder::new();
    let ibm_acc = bin.push_mat4(&ibms);

    // 6 materiali calibrati per i ShadingDomain PBR di OneEngine:
    // 0: skin_mat (ShadingDomain::Skin -> SSS)
    // 1: eye_mat (ShadingDomain::Eye -> corneal clearcoat)
    // 2: hair_mat (ShadingDomain::Hair -> Kajiya-Kay anisotropy)
    // 3: cloth_tunic_mat (ShadingDomain::Cloth -> Charlie sheen)
    // 4: cloth_trousers_mat (ShadingDomain::Cloth -> Charlie sheen)
    // 5: leather_metal_mat (ShadingDomain::Standard -> cuoio / acciaio)
    let parts: [(&str, SkinnedMeshBuf, usize); 8] = [
        ("part_Head", build_head_mesh(spec), 0),
        ("part_Eyes", build_eyes_mesh(spec), 1),
        ("part_Eyebrows", build_eyebrows_mesh(spec), 2),
        (
            "part_Hair",
            build_hair_mesh(spec),
            if matches!(spec.hair_style, HairStyle::RogueHood) {
                3
            } else {
                2
            },
        ),
        ("body_skin", build_body_skin_mesh(spec), 0),
        ("garment_tunic", build_tunic_mesh(spec), 3),
        ("garment_trousers", build_trousers_mesh(spec), 4),
        ("gear_trim", build_gear_mesh(spec), 5),
    ];

    let mut gltf_meshes = Vec::new();
    let mut part_mesh_indices = Vec::new();
    for (part_name, buf, mat_idx) in &parts {
        if buf.idx.is_empty() {
            continue;
        }
        let m_idx = gltf_meshes.len();
        let mut m_val = bin.push_mesh(buf, *mat_idx);
        m_val["name"] = json!(part_name);
        gltf_meshes.push(m_val);
        part_mesh_indices.push((*part_name, m_idx));
    }

    // Costruzione albero dei nodi glTF:
    // Nodo 0 = "Armature" (radice su cui OneEngine monta `AnimationPlayer`),
    // Nodi 1..=25 = le 25 articolazioni dello scheletro (`root` .. `ball_r`),
    // Nodi 26.. = i nodi mesh skinnati figli di "Armature".
    let joint_offset = 1usize;
    let mut child_lists: Vec<Vec<usize>> = vec![Vec::new(); skeleton.len()];
    for (i, j) in skeleton.iter().enumerate() {
        if let Some(p) = j.parent {
            child_lists[p].push(joint_offset + i);
        }
    }

    let mut armature_children = vec![joint_offset]; // `root`
    let first_mesh_node = joint_offset + skeleton.len();
    for k in 0..part_mesh_indices.len() {
        armature_children.push(first_mesh_node + k);
    }

    let mut nodes = Vec::new();
    nodes.push(json!({
        "name": "Armature",
        "children": armature_children,
    }));

    for (i, j) in skeleton.iter().enumerate() {
        let mut n = json!({
            "name": j.name,
            "translation": [j.translation.x, j.translation.y, j.translation.z],
            "rotation": [j.rotation.x, j.rotation.y, j.rotation.z, j.rotation.w],
        });
        if !child_lists[i].is_empty() {
            n["children"] = json!(child_lists[i]);
        }
        nodes.push(n);
    }

    for &(part_name, m_idx) in &part_mesh_indices {
        nodes.push(json!({
            "name": part_name,
            "mesh": m_idx,
            "skin": 0,
        }));
    }

    let joint_node_ids: Vec<usize> = (0..skeleton.len()).map(|i| joint_offset + i).collect();
    let bin_filename = format!("{}.bin", spec.name);
    bin.pad4();

    let images = json!([
        { "uri": "textures/eye_iris.png" },
        { "uri": "textures/cloth_weave.png" },
        { "uri": "textures/cloth_weave_nor.png" },
        { "uri": "textures/hair_strands.png" },
        { "uri": "textures/hair_strands_nor.png" },
        { "uri": "textures/leather_grain_nor.png" },
        { "uri": "textures/skin_pore.png" },
        { "uri": "textures/skin_pore_nor.png" }
    ]);
    let textures = json!([
        { "source": 0 },
        { "source": 1 },
        { "source": 2 },
        { "source": 3 },
        { "source": 4 },
        { "source": 5 },
        { "source": 6 },
        { "source": 7 }
    ]);

    let s = spec.skin_rgb;
    let h = spec.hair_rgb;
    let t1 = spec.tunic_rgb;
    let tr = spec.trousers_rgb;
    let lt = spec.leather_rgb;
    let _ = spec.secondary_rgb;

    let materials = json!([
        {
            "name": "skin_mat",
            "pbrMetallicRoughness": {
                "baseColorFactor": [s[0], s[1], s[2], 1.0],
                "baseColorTexture": { "index": 6 },
                "metallicFactor": 0.0,
                "roughnessFactor": 0.48
            },
            "normalTexture": { "index": 7 }
        },
        {
            "name": "eye_mat",
            "pbrMetallicRoughness": {
                "baseColorFactor": [1.0, 1.0, 1.0, 1.0],
                "baseColorTexture": { "index": 0 },
                "metallicFactor": 0.0,
                "roughnessFactor": 0.08
            }
        },
        {
            "name": "hair_mat",
            "pbrMetallicRoughness": {
                "baseColorFactor": [h[0], h[1], h[2], 1.0],
                "baseColorTexture": { "index": 3 },
                "metallicFactor": 0.0,
                "roughnessFactor": 0.48
            },
            "normalTexture": { "index": 4 }
        },
        {
            "name": "cloth_tunic_mat",
            "doubleSided": true,
            "pbrMetallicRoughness": {
                "baseColorFactor": [t1[0], t1[1], t1[2], 1.0],
                "baseColorTexture": { "index": 1 },
                "metallicFactor": 0.0,
                "roughnessFactor": 0.84
            },
            "normalTexture": { "index": 2 }
        },
        {
            "name": "cloth_trousers_mat",
            "doubleSided": true,
            "pbrMetallicRoughness": {
                "baseColorFactor": [tr[0], tr[1], tr[2], 1.0],
                "baseColorTexture": { "index": 1 },
                "metallicFactor": 0.0,
                "roughnessFactor": 0.88
            },
            "normalTexture": { "index": 2 }
        },
        {
            "name": "leather_metal_mat",
            "pbrMetallicRoughness": {
                "baseColorFactor": [lt[0], lt[1], lt[2], 1.0],
                "metallicFactor": spec.metallic_gear,
                "roughnessFactor": 0.56 - spec.metallic_gear * 0.24
            },
            "normalTexture": { "index": 5 }
        }
    ]);

    let doc = json!({
        "asset": {
            "version": "2.0",
            "generator": "Planet One Asset Forge (GPLv3)"
        },
        "scene": 0,
        "scenes": [{ "nodes": [0] }],
        "nodes": nodes,
        "meshes": gltf_meshes,
        "skins": [{
            "inverseBindMatrices": ibm_acc,
            "skeleton": joint_offset,
            "joints": joint_node_ids
        }],
        "images": images,
        "textures": textures,
        "materials": materials,
        "buffers": [{
            "uri": bin_filename,
            "byteLength": bin.bytes.len()
        }],
        "bufferViews": bin.views,
        "accessors": bin.accessors
    });

    fs::write(out_dir.join(&bin_filename), &bin.bytes).map_err(|e| e.to_string())?;
    let compact = serde_json::to_string(&doc).map_err(|e| e.to_string())?;
    fs::write(out_dir.join(format!("{}.gltf", spec.name)), compact).map_err(|e| e.to_string())
}

// ---------------------------------------------------------------------------------------------
// Sintesi biomeccanica delle 16 clip d'animazione (`animations.gltf` + `animations.bin`)
// ---------------------------------------------------------------------------------------------

#[derive(Clone)]
struct PoseFrame {
    pelvis_offset: Vec3,
    rot_delta: [Quat; NUM_JOINTS],
}

impl Default for PoseFrame {
    fn default() -> Self {
        Self {
            pelvis_offset: Vec3::ZERO,
            rot_delta: [Quat::IDENTITY; NUM_JOINTS],
        }
    }
}

fn eul(rx: f32, ry: f32, rz: f32) -> Quat {
    Quat::from_euler(glam::EulerRot::XYZ, rx, ry, rz)
}

/// Cinematica di marcia/corsa biomeccanica calibrata sulla velocità al suolo esatta:
/// - `thigh`: `-rx` porta la gamba in avanti (`+Z`), `+rx` all'indietro (`-Z`);
/// - `calf`: `-rx` piega il ginocchio all'indietro (`-Z`);
/// - `foot`: `+rx` solleva la punta (dorsiflessione), `-rx` spinge con la pianta;
/// - `upperarm`: `-rx` oscilla il braccio in avanti (`+Z`), `+rx` all'indietro;
/// - `lowerarm`: `+rx` piega il gomito in avanti (`+Z`).
#[allow(clippy::too_many_arguments)]
fn sample_gait_pose(
    phase01: f32,
    hip_amp: f32,
    stance_knee: f32,
    swing_knee: f32,
    bob_amp: f32,
    lean_fwd: f32,
    arm_amp: f32,
    elbow_base: f32,
    elbow_amp: f32,
    hip_sway: f32,
) -> PoseFrame {
    let mut f = PoseFrame::default();
    let a = phase01 * TAU;

    // Due passi per ciclo: oscillazione verticale a frequenza doppia (minimo in doppio appoggio, massimo a metà appoggio).
    let bob = -(a * 2.0).cos() * bob_amp;
    let lat = a.sin() * hip_sway;
    f.pelvis_offset = Vec3::new(lat, bob - stance_knee * 0.03, 0.0);

    let pelvis_yaw = -a.cos() * 0.08;
    let pelvis_roll = a.sin() * 0.045;
    f.rot_delta[B_PELVIS] = eul(lean_fwd * 0.35, pelvis_yaw, pelvis_roll);
    f.rot_delta[B_SPINE1] = eul(lean_fwd * 0.30, -pelvis_yaw * 0.65, -pelvis_roll * 0.5);
    f.rot_delta[B_SPINE2] = eul(lean_fwd * 0.25, -pelvis_yaw * 0.75, -pelvis_roll * 0.4);
    f.rot_delta[B_SPINE3] = eul(lean_fwd * 0.15, -pelvis_yaw * 0.80, 0.0);
    f.rot_delta[B_NECK] = eul(-lean_fwd * 0.55, pelvis_yaw * 0.35, 0.0);
    f.rot_delta[B_HEAD] = eul(-lean_fwd * 0.35, pelvis_yaw * 0.25, 0.0);

    // Per ottenere una velocità costante del piede d'appoggio al suolo ed evitare scivolamenti:
    // `a_l = 0..PI` è la fase d'appoggio sinistra (da avanti `-hip_amp` a indietro `+hip_amp`),
    // `a_l = PI..TAU` è la fase di volo sinistra con sollevamento morbido del ginocchio!
    for (is_left, b_thigh, b_calf, b_foot, b_uarm, b_larm) in [
        (true, B_THIGH_L, B_CALF_L, B_FOOT_L, B_UARM_L, B_LARM_L),
        (false, B_THIGH_R, B_CALF_R, B_FOOT_R, B_UARM_R, B_LARM_R),
    ] {
        let p = if is_left {
            phase01
        } else {
            (phase01 + 0.5).fract()
        };
        let pa = p * TAU;
        let side = if is_left { 1.0f32 } else { -1.0f32 };

        let (hip_rx, knee_rx, ankle_rx) = if p < 0.5 {
            // Fase d'appoggio (`s` da 0 = contatto tallone avanti a 1 = stacco punta indietro).
            let s = p * 2.0;
            // Progressione quasi lineare smussata agli estremi per tenere costante la velocità al suolo.
            let lin = -1.0 + 2.0 * s;
            let smooth = -(s * PI).cos();
            let sweep = lin * 0.72 + smooth * 0.28;
            let knee = stance_knee * (s * PI).sin();
            let push_off = if s > 0.72 {
                -((s - 0.72) / 0.28) * 0.32
            } else {
                (1.0 - s * 2.5).max(0.0) * 0.14
            };
            (
                sweep * hip_amp + knee * 0.42,
                -knee,
                push_off - sweep * 0.20,
            )
        } else {
            // Fase di oscillazione in aria (`s` da 0 = stacco indietro a 1 = attacco tallone avanti).
            let s = (p - 0.5) * 2.0;
            let sweep = (s * PI).cos();
            let lift = (s * PI).sin();
            let knee = swing_knee * lift.powf(0.85);
            (sweep * hip_amp - lift * 0.18, -knee, lift * 0.22)
        };

        f.rot_delta[b_thigh] = eul(hip_rx, 0.0, side * 0.025);
        f.rot_delta[b_calf] = eul(knee_rx, 0.0, 0.0);
        f.rot_delta[b_foot] = eul(ankle_rx, 0.0, 0.0);

        // Il braccio oscilla in contro-fase rispetto alla gamba dello stesso lato.
        let arm_swing = pa.cos() * arm_amp;
        let elbow = elbow_base + (-pa.cos()).max(0.0) * elbow_amp;
        f.rot_delta[b_uarm] = eul(arm_swing, 0.0, -side * 0.08);
        f.rot_delta[b_larm] = eul(elbow, 0.0, 0.0);
    }

    f
}

fn sample_clip_pose(clip_name: &str, u: f32) -> PoseFrame {
    let mut f = PoseFrame::default();
    let a = u * TAU;
    match clip_name {
        "Idle_Loop" => {
            let breath = a.sin();
            let sway = (a * 1.0).cos();
            f.pelvis_offset = Vec3::new(sway * 0.008, breath * 0.006, 0.0);
            f.rot_delta[B_PELVIS] = eul(0.0, sway * 0.02, sway * 0.015);
            f.rot_delta[B_SPINE1] = eul(0.015 + breath * 0.012, -sway * 0.015, 0.0);
            f.rot_delta[B_SPINE2] = eul(breath * 0.016, 0.0, 0.0);
            f.rot_delta[B_NECK] = eul(-breath * 0.015, sway * 0.025, 0.0);
            f.rot_delta[B_UARM_L] = eul(0.03 + breath * 0.015, 0.0, -0.07);
            f.rot_delta[B_UARM_R] = eul(0.02 - breath * 0.015, 0.0, 0.07);
            f.rot_delta[B_LARM_L] = eul(0.16 + breath * 0.02, 0.0, 0.0);
            f.rot_delta[B_LARM_R] = eul(0.16 + breath * 0.02, 0.0, 0.0);
            f.rot_delta[B_THIGH_L] = eul(-0.03, 0.0, 0.02);
            f.rot_delta[B_THIGH_R] = eul(0.02, 0.0, -0.02);
            f.rot_delta[B_CALF_L] = eul(-0.05, 0.0, 0.0);
            f.rot_delta[B_CALF_R] = eul(-0.03, 0.0, 0.0);
        }
        "Walk_Loop" => {
            // Calibrata per ~0.95 m/s con durata 1.24 s.
            f = sample_gait_pose(u, 0.355, 0.16, 0.56, 0.018, 0.04, 0.28, 0.22, 0.18, 0.018);
        }
        "Jog_Fwd_Loop" => {
            // Calibrata per ~3.20 m/s con durata 0.74 s.
            f = sample_gait_pose(u, 0.72, 0.26, 1.08, 0.042, 0.14, 0.58, 0.85, 0.35, 0.014);
        }
        "Sprint_Loop" => {
            // Calibrata per ~5.00 m/s con durata 0.56 s.
            f = sample_gait_pose(u, 0.90, 0.30, 1.32, 0.052, 0.24, 0.82, 1.10, 0.42, 0.012);
        }
        "Jump_Start" => {
            let crouch = (1.0 - (u * 2.2).clamp(0.0, 1.0)) * (u * 6.0).clamp(0.0, 1.0);
            let push = ((u - 0.35) / 0.65).clamp(0.0, 1.0);
            f.pelvis_offset = Vec3::new(0.0, -0.18 * crouch + 0.08 * push, 0.0);
            f.rot_delta[B_SPINE1] = eul(0.24 * crouch - 0.08 * push, 0.0, 0.0);
            for (b_t, b_c, b_f) in [
                (B_THIGH_L, B_CALF_L, B_FOOT_L),
                (B_THIGH_R, B_CALF_R, B_FOOT_R),
            ] {
                f.rot_delta[b_t] = eul(-0.65 * crouch + 0.12 * push, 0.0, 0.0);
                f.rot_delta[b_c] = eul(-1.10 * crouch - 0.15 * push, 0.0, 0.0);
                f.rot_delta[b_f] = eul(0.40 * crouch - 0.35 * push, 0.0, 0.0);
            }
            f.rot_delta[B_UARM_L] = eul(0.40 * crouch - 0.85 * push, 0.0, -0.16);
            f.rot_delta[B_UARM_R] = eul(0.40 * crouch - 0.85 * push, 0.0, 0.16);
            f.rot_delta[B_LARM_L] = eul(0.65, 0.0, 0.0);
            f.rot_delta[B_LARM_R] = eul(0.65, 0.0, 0.0);
        }
        "Jump_Loop" => {
            let fl = a.sin() * 0.06;
            f.rot_delta[B_SPINE1] = eul(0.08, 0.0, 0.0);
            f.rot_delta[B_THIGH_L] = eul(-0.42 + fl, 0.0, 0.05);
            f.rot_delta[B_THIGH_R] = eul(-0.24 - fl, 0.0, -0.05);
            f.rot_delta[B_CALF_L] = eul(-0.75, 0.0, 0.0);
            f.rot_delta[B_CALF_R] = eul(-0.52, 0.0, 0.0);
            f.rot_delta[B_UARM_L] = eul(-0.55 + fl, 0.0, -0.32);
            f.rot_delta[B_UARM_R] = eul(-0.55 - fl, 0.0, 0.32);
            f.rot_delta[B_LARM_L] = eul(0.75, 0.0, 0.0);
            f.rot_delta[B_LARM_R] = eul(0.75, 0.0, 0.0);
        }
        "Jump_Land" => {
            let absorb = (u * PI).sin().powf(0.8);
            f.pelvis_offset = Vec3::new(0.0, -0.22 * absorb, 0.0);
            f.rot_delta[B_SPINE1] = eul(0.26 * absorb, 0.0, 0.0);
            for (b_t, b_c, b_f) in [
                (B_THIGH_L, B_CALF_L, B_FOOT_L),
                (B_THIGH_R, B_CALF_R, B_FOOT_R),
            ] {
                f.rot_delta[b_t] = eul(-0.70 * absorb, 0.0, 0.0);
                f.rot_delta[b_c] = eul(-1.18 * absorb, 0.0, 0.0);
                f.rot_delta[b_f] = eul(0.46 * absorb, 0.0, 0.0);
            }
            f.rot_delta[B_UARM_L] = eul(-0.30 * absorb, 0.0, -0.24 * absorb - 0.06);
            f.rot_delta[B_UARM_R] = eul(-0.30 * absorb, 0.0, 0.24 * absorb + 0.06);
            f.rot_delta[B_LARM_L] = eul(0.50 * absorb + 0.16, 0.0, 0.0);
            f.rot_delta[B_LARM_R] = eul(0.50 * absorb + 0.16, 0.0, 0.0);
        }
        "Sword_Idle" => {
            let b = a.sin();
            f.pelvis_offset = Vec3::new(0.0, -0.04 + b * 0.008, 0.0);
            f.rot_delta[B_PELVIS] = eul(0.05, -0.28, 0.0);
            f.rot_delta[B_SPINE1] = eul(0.06, 0.14, 0.0);
            f.rot_delta[B_SPINE3] = eul(0.04, 0.14, 0.0);
            f.rot_delta[B_THIGH_L] = eul(-0.22, 0.0, 0.06);
            f.rot_delta[B_CALF_L] = eul(-0.32, 0.0, 0.0);
            f.rot_delta[B_THIGH_R] = eul(0.14, 0.0, -0.06);
            f.rot_delta[B_CALF_R] = eul(-0.24, 0.0, 0.0);
            f.rot_delta[B_UARM_R] = eul(-0.42 + b * 0.03, -0.20, 0.18);
            f.rot_delta[B_LARM_R] = eul(1.05 + b * 0.04, 0.0, 0.0);
            f.rot_delta[B_UARM_L] = eul(-0.38 - b * 0.03, 0.25, -0.18);
            f.rot_delta[B_LARM_L] = eul(1.10, 0.0, 0.0);
        }
        "Sword_Attack" => {
            // Fendente diagonale potente con torsione del busto: carica (0..0.32), taglio (0.32..0.64), ritorno (0.64..1.0).
            let windup = if u < 0.32 {
                (u / 0.32 * FRAC_PI_2).sin()
            } else {
                0.0
            };
            let slash = if (0.32..0.68).contains(&u) {
                ((u - 0.32) / 0.36 * FRAC_PI_2).sin()
            } else if u >= 0.68 {
                1.0 - ((u - 0.68) / 0.32).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let w = windup * (1.0 - slash);
            f.pelvis_offset = Vec3::new(0.0, -0.06 * (w + slash), 0.06 * slash);
            f.rot_delta[B_PELVIS] = eul(0.08 * slash, -0.32 * w + 0.36 * slash, 0.0);
            f.rot_delta[B_SPINE2] = eul(0.14 * slash - 0.08 * w, -0.24 * w + 0.38 * slash, 0.0);
            f.rot_delta[B_UARM_R] = eul(
                -1.45 * w - 0.35 * slash,
                -0.35 * w + 0.65 * slash,
                0.45 * w - 0.25 * slash,
            );
            f.rot_delta[B_LARM_R] = eul(1.30 * w + 0.35 * slash + 0.2, 0.0, 0.0);
            f.rot_delta[B_HAND_R] = eul(-0.35 * slash, 0.0, 0.0);
            f.rot_delta[B_UARM_L] = eul(-0.35 + 0.30 * slash, 0.20, -0.22);
            f.rot_delta[B_LARM_L] = eul(0.95, 0.0, 0.0);
            f.rot_delta[B_THIGH_L] = eul(-0.28 * (w + slash), 0.0, 0.05);
            f.rot_delta[B_CALF_L] = eul(-0.38 * (w + slash), 0.0, 0.0);
        }
        "Punch_Jab" => {
            // Jab sinistro rapido con guardia alta.
            let ext = if u < 0.32 {
                (u / 0.32 * FRAC_PI_2).sin()
            } else {
                (1.0 - (u - 0.32) / 0.68).clamp(0.0, 1.0).powf(1.3)
            };
            f.rot_delta[B_SPINE2] = eul(0.10 * ext, -0.38 * ext, 0.0);
            f.rot_delta[B_SPINE3] = eul(0.06 * ext, -0.28 * ext, 0.0);
            f.rot_delta[B_UARM_L] = eul(-1.42 * ext - 0.35 * (1.0 - ext), -0.18 * ext, -0.10);
            f.rot_delta[B_LARM_L] = eul(0.15 * ext + 1.45 * (1.0 - ext), 0.0, 0.0);
            f.rot_delta[B_UARM_R] = eul(-0.42, 0.15, 0.14);
            f.rot_delta[B_LARM_R] = eul(1.50, 0.0, 0.0);
        }
        "Punch_Jab_R" => {
            // Jab destro speculare (tasto destro a mani nude, beta 067).
            let ext = if u < 0.32 {
                (u / 0.32 * FRAC_PI_2).sin()
            } else {
                (1.0 - (u - 0.32) / 0.68).clamp(0.0, 1.0).powf(1.3)
            };
            f.rot_delta[B_SPINE2] = eul(0.10 * ext, 0.38 * ext, 0.0);
            f.rot_delta[B_SPINE3] = eul(0.06 * ext, 0.28 * ext, 0.0);
            f.rot_delta[B_UARM_R] = eul(-1.42 * ext - 0.35 * (1.0 - ext), 0.18 * ext, 0.10);
            f.rot_delta[B_LARM_R] = eul(0.15 * ext + 1.45 * (1.0 - ext), 0.0, 0.0);
            f.rot_delta[B_UARM_L] = eul(-0.42, -0.15, -0.14);
            f.rot_delta[B_LARM_L] = eul(1.50, 0.0, 0.0);
        }
        "Hit_Chest" => {
            let k = if u < 0.22 {
                (u / 0.22 * FRAC_PI_2).sin()
            } else {
                (1.0 - (u - 0.22) / 0.78).clamp(0.0, 1.0)
            };
            f.pelvis_offset = Vec3::new(0.0, -0.04 * k, -0.08 * k);
            f.rot_delta[B_SPINE1] = eul(-0.24 * k, 0.12 * k, 0.0);
            f.rot_delta[B_SPINE3] = eul(-0.22 * k, 0.08 * k, 0.0);
            f.rot_delta[B_HEAD] = eul(-0.28 * k, -0.10 * k, 0.0);
            f.rot_delta[B_UARM_L] = eul(-0.35 * k, 0.0, -0.35 * k - 0.06);
            f.rot_delta[B_UARM_R] = eul(-0.35 * k, 0.0, 0.35 * k + 0.06);
            f.rot_delta[B_LARM_L] = eul(0.75 * k + 0.15, 0.0, 0.0);
            f.rot_delta[B_LARM_R] = eul(0.75 * k + 0.15, 0.0, 0.0);
        }
        "Death01" => {
            let fall = (u / 0.78).clamp(0.0, 1.0);
            let s = fall * fall * (3.0 - 2.0 * fall);
            // Caduta all'indietro sul terreno (`y` del bacino scende da `0.92` a `0.11`).
            f.pelvis_offset = Vec3::new(0.0, -0.81 * s, -0.26 * s);
            f.rot_delta[B_PELVIS] = eul(-FRAC_PI_2 * s, 0.12 * s, 0.0);
            f.rot_delta[B_SPINE1] = eul(-0.08 * (1.0 - s), 0.0, 0.0);
            f.rot_delta[B_HEAD] = eul(0.18 * s, 0.25 * s, 0.0);
            f.rot_delta[B_UARM_L] = eul(-0.20 * (1.0 - s), 0.0, -0.55 * s - 0.06);
            f.rot_delta[B_UARM_R] = eul(-0.20 * (1.0 - s), 0.0, 0.48 * s + 0.06);
            f.rot_delta[B_LARM_L] = eul(0.35 * (1.0 - s) + 0.12, 0.0, 0.0);
            f.rot_delta[B_LARM_R] = eul(0.35 * (1.0 - s) + 0.15, 0.0, 0.0);
            f.rot_delta[B_THIGH_L] = eul(-0.18 * (1.0 - s), 0.0, 0.12 * s);
            f.rot_delta[B_THIGH_R] = eul(-0.12 * (1.0 - s), 0.0, -0.14 * s);
            f.rot_delta[B_CALF_L] = eul(-0.28 * (1.0 - s) - 0.08 * s, 0.0, 0.0);
            f.rot_delta[B_CALF_R] = eul(-0.22 * (1.0 - s) - 0.06 * s, 0.0, 0.0);
        }
        "Idle_Talking_Loop" => {
            let g1 = a.sin();
            let g2 = (a * 2.0).sin();
            f.pelvis_offset = Vec3::new(g1 * 0.010, g2 * 0.006, 0.0);
            f.rot_delta[B_SPINE2] = eul(0.03 + g2 * 0.02, g1 * 0.05, 0.0);
            f.rot_delta[B_HEAD] = eul(g2 * 0.045, -g1 * 0.06, g1 * 0.03);
            f.rot_delta[B_UARM_L] = eul(-0.32 - g1.max(0.0) * 0.18, 0.12, -0.12);
            f.rot_delta[B_LARM_L] = eul(1.10 + g2 * 0.18, 0.0, 0.0);
            f.rot_delta[B_UARM_R] = eul(-0.26 - (-g1).max(0.0) * 0.20, -0.12, 0.12);
            f.rot_delta[B_LARM_R] = eul(1.02 - g2 * 0.16, 0.0, 0.0);
        }
        "Interact" => {
            let reach = (u * PI).sin();
            f.rot_delta[B_SPINE1] = eul(0.18 * reach, 0.08 * reach, 0.0);
            f.rot_delta[B_SPINE3] = eul(0.12 * reach, 0.10 * reach, 0.0);
            f.rot_delta[B_UARM_R] = eul(-0.95 * reach, 0.10 * reach, 0.08);
            f.rot_delta[B_LARM_R] = eul(0.55 * reach + 0.16, 0.0, 0.0);
            f.rot_delta[B_UARM_L] = eul(-0.18 * reach, 0.0, -0.08);
            f.rot_delta[B_LARM_L] = eul(0.32, 0.0, 0.0);
        }
        "Spell_Simple_Shoot" => {
            // Usata sia per il lancio d'incantesimo sia per il tiro con l'arco (`Anim::BowShot`).
            let cast = if u < 0.42 {
                (u / 0.42 * FRAC_PI_2).sin()
            } else {
                (1.0 - (u - 0.42) / 0.58).clamp(0.0, 1.0)
            };
            f.rot_delta[B_SPINE2] = eul(0.08 * cast, 0.22 * cast, 0.0);
            f.rot_delta[B_UARM_R] = eul(-1.38 * cast, 0.08 * cast, 0.10);
            f.rot_delta[B_LARM_R] = eul(0.28 * cast + 0.20 * (1.0 - cast), 0.0, 0.0);
            f.rot_delta[B_UARM_L] = eul(-0.85 * cast, -0.22 * cast, -0.14);
            f.rot_delta[B_LARM_L] = eul(0.85 * cast + 0.20, 0.0, 0.0);
        }
        _ => {}
    }
    f
}

fn export_animations(out_dir: &Path) -> Result<(), String> {
    let skeleton = build_skeleton();
    // Ordine esatto richiesto da `figure::CLIPS`:
    let clips: [(&str, f32, usize); 16] = [
        ("Idle_Loop", 3.20, 33),
        ("Walk_Loop", 1.27, 33),
        ("Jog_Fwd_Loop", 0.81, 29),
        ("Sprint_Loop", 0.71, 29),
        ("Jump_Start", 0.34, 15),
        ("Jump_Loop", 0.90, 19),
        ("Jump_Land", 0.40, 17),
        ("Sword_Idle", 2.20, 25),
        ("Sword_Attack", 0.62, 25),
        ("Punch_Jab", 0.44, 19),
        ("Hit_Chest", 0.46, 19),
        ("Death01", 1.30, 27),
        ("Idle_Talking_Loop", 2.80, 29),
        ("Interact", 0.72, 19),
        ("Spell_Simple_Shoot", 0.58, 21),
        ("Punch_Jab_R", 0.44, 19),
    ];

    let mut bin = BinBuilder::new();
    let joint_offset = 1usize;

    let mut child_lists: Vec<Vec<usize>> = vec![Vec::new(); skeleton.len()];
    for (i, j) in skeleton.iter().enumerate() {
        if let Some(p) = j.parent {
            child_lists[p].push(joint_offset + i);
        }
    }
    let mut nodes = Vec::new();
    nodes.push(json!({
        "name": "Armature",
        "children": [joint_offset],
    }));
    for (i, j) in skeleton.iter().enumerate() {
        let mut n = json!({
            "name": j.name,
            "translation": [j.translation.x, j.translation.y, j.translation.z],
            "rotation": [j.rotation.x, j.rotation.y, j.rotation.z, j.rotation.w],
        });
        if !child_lists[i].is_empty() {
            n["children"] = json!(child_lists[i]);
        }
        nodes.push(n);
    }

    let mut gltf_anims = Vec::new();
    for &(name, duration, samples) in &clips {
        let times: Vec<f32> = (0..samples)
            .map(|k| duration * (k as f32 / (samples - 1) as f32))
            .collect();
        let time_acc = bin.push_f32_scalar(&times);

        let frames: Vec<PoseFrame> = (0..samples)
            .map(|k| sample_clip_pose(name, k as f32 / (samples - 1) as f32))
            .collect();

        let mut samplers = Vec::new();
        let mut channels = Vec::new();

        // Traslazione del bacino (`pelvis`).
        let pelvis_trans: Vec<[f32; 3]> = frames
            .iter()
            .map(|fr| (skeleton[B_PELVIS].translation + fr.pelvis_offset).to_array())
            .collect();
        let pt_acc = bin.push_vec3(&pelvis_trans, None, false);
        let s_idx = samplers.len();
        samplers.push(json!({
            "input": time_acc,
            "interpolation": "LINEAR",
            "output": pt_acc
        }));
        channels.push(json!({
            "sampler": s_idx,
            "target": { "node": joint_offset + B_PELVIS, "path": "translation" }
        }));

        // Rotazioni di tutte le articolazioni animate.
        for (bi, jdef) in skeleton.iter().enumerate().skip(1) {
            let mut prev_q = Vec4::ZERO;
            let rots: Vec<[f32; 4]> = frames
                .iter()
                .enumerate()
                .map(|(fi, fr)| {
                    // Per le articolazioni il cui bind ha `Rz(PI)` (`upperarm` / `thigh`), la delta espressa
                    // nel frame locale dell'osso o del genitore viene composta in modo coerente:
                    // `upperarm` e `thigh` hanno genitore con rotazione identità, quindi `delta * jdef.rotation`
                    // ruota direttamente nello spazio del modello! Le articolazioni figlie (`lowerarm`, `calf`, `foot`, `hand`)
                    // usano `jdef.rotation * delta` (= `delta` poiché `jdef.rotation == IDENTITY`).
                    let q = (fr.rot_delta[bi] * jdef.rotation).normalize();
                    let mut v = Vec4::new(q.x, q.y, q.z, q.w);
                    if fi > 0 && v.dot(prev_q) < 0.0 {
                        v = -v;
                    }
                    prev_q = v;
                    [v.x, v.y, v.z, v.w]
                })
                .collect();
            let r_acc = bin.push_vec4(&rots, None);
            let rs_idx = samplers.len();
            samplers.push(json!({
                "input": time_acc,
                "interpolation": "LINEAR",
                "output": r_acc
            }));
            channels.push(json!({
                "sampler": rs_idx,
                "target": { "node": joint_offset + bi, "path": "rotation" }
            }));
        }

        gltf_anims.push(json!({
            "name": name,
            "samplers": samplers,
            "channels": channels
        }));
    }

    bin.pad4();
    let doc = json!({
        "asset": {
            "version": "2.0",
            "generator": "Planet One Asset Forge (GPLv3)"
        },
        "scene": 0,
        "scenes": [{ "nodes": [0] }],
        "nodes": nodes,
        "animations": gltf_anims,
        "buffers": [{
            "uri": "animations.bin",
            "byteLength": bin.bytes.len()
        }],
        "bufferViews": bin.views,
        "accessors": bin.accessors
    });

    fs::write(out_dir.join("animations.bin"), &bin.bytes).map_err(|e| e.to_string())?;
    let compact = serde_json::to_string(&doc).map_err(|e| e.to_string())?;
    fs::write(out_dir.join("animations.gltf"), compact).map_err(|e| e.to_string())
}

pub fn generate_all_characters(root: &Path) -> Result<(), String> {
    let out_dir = root.join("assets/models/characters");
    let tex_dir = out_dir.join("textures");
    generate_character_textures(&tex_dir)?;

    CHARACTERS
        .par_iter()
        .try_for_each(|spec| export_character(&out_dir, spec))?;

    export_animations(&out_dir)
}
