//! Alberi botanici multi-ordine 3D: conifere (abeti/pini con contrafforti radicali, rami legnosi
//! primari e palchi a fronde multiple) e latifoglie antiche (querce con tronco tortuoso, 4 branche
//! primarie, 12 rami secondari e cupole fogliari volumetriche) + arbusti mediterranei.

use crate::pbr;
use one_engine::asset::RenderAssetUsages;
use one_engine::mesh::{Indices, PrimitiveTopology};
use one_engine::prelude::*;
use one_engine::render::{CustomShaderKind, ShadingDomain};
use std::f32::consts::TAU;

/// Altezza dell'abete (m) a scala 1.
pub const FIR_HEIGHT: f32 = 6.5;

/// Riquadri `(u0, u1, v0, v1)` dei 4 rametti nell'atlante procedurale 1024×1024 dell'abete:
/// la punta è in alto (`v0`), l'attacco legnoso in basso (`v1`).
const TWIGS: [[f32; 4]; 4] = [
    [0.015, 0.485, 0.015, 0.485],
    [0.515, 0.985, 0.015, 0.485],
    [0.015, 0.485, 0.515, 0.985],
    [0.515, 0.985, 0.515, 0.985],
];

/// Riquadri `(u0, u1, v0, v1)` dei 4 rametti nell'atlante procedurale 512×512 di quercia (`oak_sprig_maps`).
const OAK_SPRIGS: [[f32; 4]; 4] = [
    [0.015, 0.485, 0.015, 0.485],
    [0.515, 0.985, 0.015, 0.485],
    [0.015, 0.485, 0.515, 0.985],
    [0.515, 0.985, 0.515, 0.985],
];

#[derive(Default)]
struct Buf {
    pos: Vec<[f32; 3]>,
    nor: Vec<[f32; 3]>,
    uv: Vec<[f32; 2]>,
    col: Vec<[f32; 4]>,
    idx: Vec<u32>,
}

impl Buf {
    fn vertex_col(&mut self, p: Vec3, n: Vec3, uv: [f32; 2], col: [f32; 4]) -> u32 {
        self.pos.push(p.to_array());
        self.nor.push(n.to_array());
        self.uv.push(uv);
        self.col.push(col);
        self.pos.len() as u32 - 1
    }

    fn finish(self) -> Mesh {
        let mut m = Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        );
        m.insert_attribute(Mesh::ATTRIBUTE_POSITION, self.pos);
        m.insert_attribute(Mesh::ATTRIBUTE_NORMAL, self.nor);
        m.insert_attribute(Mesh::ATTRIBUTE_UV_0, self.uv);
        if !self.col.is_empty() {
            m.insert_attribute(Mesh::ATTRIBUTE_COLOR, self.col);
        }
        m.insert_indices(Indices::U32(self.idx));
        m.with_generated_tangents().expect("mesh botanica con UV")
    }
}

/// Ramo o segmento legnoso tubolare curvo fra `p0 -> p1 -> p2` (Bézier quadratica) con scanalature
/// radicali opzionali alla base (`flutes`) e occlusione ambientale morbida.
#[allow(clippy::too_many_arguments)]
fn curved_limb(
    b: &mut Buf,
    p0: Vec3,
    p1: Vec3,
    p2: Vec3,
    r0: f32,
    r2: f32,
    sides: u32,
    rings: u32,
    flutes: f32,
    uv_scale: f32,
) {
    let base = b.pos.len() as u32;
    let mut prev_pt = p0;
    let mut v_acc = 0.0f32;
    for r in 0..=rings {
        let t = r as f32 / rings as f32;
        let omt = 1.0 - t;
        let center = p0 * (omt * omt) + p1 * (2.0 * omt * t) + p2 * (t * t);
        if r > 0 {
            v_acc += center.distance(prev_pt);
        }
        prev_pt = center;
        let tangent = ((p1 - p0) * omt + (p2 - p1) * t).normalize_or(Vec3::Y);
        let ref_up = if tangent.y.abs() > 0.94 {
            Vec3::X
        } else {
            Vec3::Y
        };
        let x_ax = tangent.cross(ref_up).normalize_or(Vec3::X);
        let z_ax = x_ax.cross(tangent).normalize_or(Vec3::Z);
        let rad_base = r0 + (r2 - r0) * t.powf(0.85);
        let root_flare = if flutes > 0.0 {
            (1.0 - (t * 2.8).clamp(0.0, 1.0)).powi(2) * flutes
        } else {
            0.0
        };
        let ao = (0.70 + 0.30 * ((center.y + 0.25) / 1.15).clamp(0.0, 1.0)).clamp(0.68, 1.0);
        for s in 0..=sides {
            let u_frac = s as f32 / sides as f32;
            let a = u_frac * TAU;
            let lobe = if root_flare > 0.0 {
                1.0 + root_flare * ((a * 5.0 + 0.4).cos() * 0.5 + 0.5).powf(1.4)
            } else {
                1.0 + 0.04 * (a * 3.0 + t * 4.0).sin()
            };
            let n = (x_ax * a.cos() + z_ax * a.sin() + tangent * 0.06).normalize();
            let pos = center + (x_ax * a.cos() + z_ax * a.sin()) * (rad_base * lobe);
            b.vertex_col(
                pos,
                n,
                [u_frac * uv_scale, v_acc / 1.4],
                [ao, ao * 0.99, ao * 0.96, 1.0],
            );
        }
    }
    for r in 0..rings {
        for s in 0..sides {
            let i = base + r * (sides + 1) + s;
            let up = i + sides + 1;
            b.idx.extend([i, up, i + 1, i + 1, up, up + 1]);
        }
    }
}

/// Tronco botanico dell'abete: contrafforti radicali a 5 lobi, lieve curvatura organica e monconi
/// legnosi dei palchi primari visibili guardando dentro la chioma.
fn trunk() -> Mesh {
    let mut b = Buf::default();
    curved_limb(
        &mut b,
        Vec3::new(0.0, -0.42, 0.0),
        Vec3::new(0.04, FIR_HEIGHT * 0.44, -0.03),
        Vec3::new(0.0, FIR_HEIGHT + 0.05, 0.0),
        0.26,
        0.018,
        12,
        8,
        0.44,
        1.6,
    );
    // Rami legnosi primari interni ai palchi principali.
    for l in 0..9 {
        let t = l as f32 / 8.0;
        let y = 1.45 + t * (FIR_HEIGHT - 2.1);
        let len = (1.35 * (1.0 - t).powf(0.85) + 0.25) * 0.72;
        let r0 = 0.052 * (1.0 - t * 0.65);
        for k in 0..3 {
            let a = (k as f32 / 3.0 + l as f32 * 0.38) * TAU;
            let dir = Vec3::new(a.cos(), -0.08 + 0.18 * t, a.sin()).normalize();
            let start = Vec3::new(a.cos() * 0.06, y, a.sin() * 0.06);
            let mid = start + dir * (len * 0.52) + Vec3::Y * 0.04;
            let end = start + dir * len - Vec3::Y * (0.14 * (1.0 - t));
            curved_limb(&mut b, start, mid, end, r0, r0 * 0.26, 5, 2, 0.0, 0.8);
        }
    }
    b.finish()
}

/// Carta fogliare arcuata a 2 segmenti con normali a cupola, AO volumetrico e peso del vento in `col.a`.
#[allow(clippy::too_many_arguments)]
fn sprig_card(
    b: &mut Buf,
    base: Vec3,
    dir: Vec3,
    len: f32,
    droop: f32,
    rect: [f32; 4],
    wide: f32,
    tilt_roll: f32,
    crown_center: Vec3,
    crown_rad: f32,
    sway_base: f32,
    sway_tip: f32,
) {
    let [u0, u1, v0, v1] = rect;
    let raw_side = dir.cross(Vec3::Y).normalize_or(Vec3::X);
    let up_local = raw_side.cross(dir).normalize_or(Vec3::Y);
    let (sr, cr) = tilt_roll.sin_cos();
    let side = (raw_side * cr + up_local * sr).normalize_or(raw_side);
    let width = len * wide;
    let vmid = (v0 + v1) * 0.5;
    let mid = base + dir * (len * 0.52) + up_local * (len * 0.06);
    let tip = mid + (dir + Vec3::NEG_Y * droop).normalize_or(dir) * (len * 0.50);

    let mut row = |p: Vec3, v: f32, w: f32, sway: f32| {
        let dome_n = ((p - crown_center).normalize_or(Vec3::Y) * 0.68 + Vec3::Y * 0.42).normalize();
        let out = (p.distance(crown_center) / crown_rad.max(0.4)).clamp(0.0, 1.15);
        let ao = (0.60 + 0.42 * out).clamp(0.58, 1.04);
        let alpha_sway = (0.5 + 0.49 * sway.clamp(0.0, 1.0)).clamp(0.5, 0.99);
        let col = [ao * 0.98, ao, ao * 0.96, alpha_sway];
        (
            b.vertex_col(p - side * w, dome_n, [u0, v], col),
            b.vertex_col(p + side * w, dome_n, [u1, v], col),
        )
    };
    let (a0, a1) = row(base, v1, width * 0.26, sway_base);
    let (m0, m1) = row(mid, vmid, width * 0.52, (sway_base + sway_tip) * 0.5);
    let (t0, t1) = row(tip, v0, width * 0.32, sway_tip);
    b.idx
        .extend([a0, a1, m0, m0, a1, m1, m0, m1, t0, t0, m1, t1]);
}

/// Chioma botanica dell'abete: 17 palchi con fronda principale + due fronde secondarie laterali
/// inclinate per dare pieno volume 3D agli aghi da qualunque angolo di visuale.
fn foliage(seed: f32) -> Mesh {
    let mut b = Buf::default();
    let levels = 17usize;
    let crown_center = Vec3::new(0.0, FIR_HEIGHT * 0.46, 0.0);
    for l in 0..levels {
        let t = l as f32 / (levels - 1) as f32;
        let y = 1.18 + t * (FIR_HEIGHT - 1.38);
        let skirt = 1.0 + 0.14 * (l as f32 * 2.1 + seed).sin();
        let len = (2.25 * (1.0 - t).powf(0.84) + 0.34) * skirt;
        let count = 7 - (t * 3.5) as usize;
        let lift = 0.28 * t - 0.08;
        for c in 0..count {
            let a = (c as f32 + l as f32 * 0.39 + seed) / count as f32 * TAU
                + (l as f32 * 7.3 + c as f32 * 3.1 + seed).sin() * 0.22;
            let dir = Vec3::new(a.cos(), lift, a.sin()).normalize();
            let k = (l + c) % TWIGS.len();
            let base = Vec3::new(a.cos() * 0.09, y, a.sin() * 0.09);
            let droop = 0.56 - 0.30 * t;
            sprig_card(
                &mut b,
                base,
                dir,
                len,
                droop,
                TWIGS[k],
                0.86,
                0.18 * ((c as f32 + seed).sin()),
                crown_center,
                2.4,
                0.08 + 0.20 * t,
                0.65 + 0.35 * (1.0 - t * 0.3),
            );
            // Fronde secondarie biforcate a metà ramo nei palchi bassi e medi.
            if t < 0.78 {
                let fork = base + dir * (len * 0.36);
                for side_sign in [-1.0f32, 1.0] {
                    let fa = a + side_sign * 0.46;
                    let fdir = Vec3::new(fa.cos(), lift - 0.05, fa.sin()).normalize();
                    sprig_card(
                        &mut b,
                        fork,
                        fdir,
                        len * 0.58,
                        droop * 0.9,
                        TWIGS[(k + 1 + usize::from(side_sign > 0.0)) % TWIGS.len()],
                        0.82,
                        side_sign * 0.38,
                        crown_center,
                        2.4,
                        0.32,
                        0.92,
                    );
                }
            }
        }
    }
    // Cimale apicale incrociato.
    for a in [0.0f32, 1.05, 2.10] {
        let dir = Vec3::new(a.cos() * 0.10, 1.0, a.sin() * 0.10).normalize();
        sprig_card(
            &mut b,
            Vec3::Y * (FIR_HEIGHT - 0.65),
            dir,
            0.92,
            0.0,
            TWIGS[0],
            0.78,
            0.0,
            crown_center,
            2.4,
            0.35,
            0.85,
        );
    }
    b.finish()
}

/// Chioma semplificata dell'abete per i boschi lontani (LOD): rami ampi a basso numero di triangoli.
pub fn fir_foliage_far(seed: f32) -> Mesh {
    let mut b = Buf::default();
    let levels = 8usize;
    let crown_center = Vec3::new(0.0, FIR_HEIGHT * 0.46, 0.0);
    for l in 0..levels {
        let t = l as f32 / (levels - 1) as f32;
        let y = 1.35 + t * (FIR_HEIGHT - 1.65);
        let len = 2.5 * (1.0 - t).powf(0.85) + 0.55;
        for c in 0..5 {
            let a = (c as f32 + l as f32 * 0.5 + seed) / 5.0 * TAU;
            let dir = Vec3::new(a.cos(), 0.05, a.sin()).normalize();
            let k = (l + c) % TWIGS.len();
            sprig_card(
                &mut b,
                Vec3::new(0.0, y, 0.0),
                dir,
                len,
                0.42,
                TWIGS[k],
                1.95,
                0.0,
                crown_center,
                2.4,
                0.15,
                0.75,
            );
        }
    }
    b.finish()
}

type BranchSegment = (Vec3, Vec3, Vec3, f32, f32);

/// Calcola gli estremi dei 12 rami secondari della quercia botanica per ancorarvi esattamente le cupole di foglie.
fn oak_branch_architecture(seed: f32) -> (Vec3, Vec<BranchSegment>, Vec<Vec3>) {
    let fork = Vec3::new((seed * 1.7).sin() * 0.14, 2.35, (seed * 2.3).cos() * 0.14);
    let mut limbs = Vec::with_capacity(16);
    let mut canopy_nodes = Vec::with_capacity(13);
    for bi in 0..4 {
        let fb = bi as f32;
        let az = fb / 4.0 * TAU + 0.35 + seed * 0.7 + (fb * 2.9 + seed).sin() * 0.24;
        let reach = 1.55 + 0.32 * ((fb * 1.9 + seed).cos() * 0.5 + 0.5);
        let rise = 1.45 + 0.35 * ((fb * 3.1 + seed).sin() * 0.5 + 0.5);
        let p_end = fork + Vec3::new(az.cos() * reach, rise, az.sin() * reach);
        let p_mid = fork.lerp(p_end, 0.5) + Vec3::new(az.cos() * 0.18, 0.24, az.sin() * 0.18);
        limbs.push((fork, p_mid, p_end, 0.185, 0.095));

        for si in 0..3 {
            let fs = si as f32 - 1.0;
            let saz = az + fs * 0.58 + (fb * 4.1 + si as f32 * 2.3 + seed).sin() * 0.16;
            let s_len = 1.18 + 0.28 * ((si as f32 * 2.7 + fb + seed).cos() * 0.5 + 0.5);
            let s_rise = if si == 1 { 1.05 } else { 0.58 };
            let s_start = p_mid.lerp(p_end, if si == 1 { 0.96 } else { 0.72 });
            let s_end = s_start + Vec3::new(saz.cos() * s_len, s_rise, saz.sin() * s_len);
            let s_mid = s_start.lerp(s_end, 0.5) + Vec3::Y * 0.16;
            limbs.push((s_start, s_mid, s_end, 0.088, 0.026));
            canopy_nodes.push(s_end);
        }
    }
    canopy_nodes.push(fork + Vec3::Y * 2.75);
    (fork, limbs, canopy_nodes)
}

/// Tronco botanico multi-ordine di quercia/latifoglia: contrafforti radicali scanalati, fusto
/// leggermente tortuoso, 4 branche primarie e 12 rami secondari ramificati.
pub fn botanical_oak_trunk(seed: f32) -> Mesh {
    let mut b = Buf::default();
    let (fork, limbs, _) = oak_branch_architecture(seed);
    curved_limb(
        &mut b,
        Vec3::new(0.0, -0.42, 0.0),
        Vec3::new(fork.x * 0.45, 1.15, fork.z * 0.45),
        fork + Vec3::Y * 0.12,
        0.36,
        0.23,
        10,
        6,
        0.48,
        1.8,
    );
    for (p0, p1, p2, r0, r2) in limbs {
        let (sides, rings) = if r0 > 0.12 { (7, 4) } else { (5, 3) };
        curved_limb(&mut b, p0, p1, p2, r0, r2, sides, rings, 0.0, 1.1);
    }
    b.finish()
}

/// Tronco di quercia semplificato per il LOD lontano.
pub fn botanical_oak_trunk_far(seed: f32) -> Mesh {
    let mut b = Buf::default();
    let (fork, limbs, _) = oak_branch_architecture(seed);
    curved_limb(
        &mut b,
        Vec3::new(0.0, -0.4, 0.0),
        fork * 0.5,
        fork,
        0.35,
        0.22,
        6,
        3,
        0.25,
        1.6,
    );
    for (p0, p1, p2, r0, r2) in limbs.into_iter().filter(|l| l.3 > 0.12) {
        curved_limb(&mut b, p0, p1, p2, r0, r2 * 0.5, 4, 2, 0.0, 1.0);
    }
    b.finish()
}

/// Chioma botanica di quercia: cupole fogliari volumetriche ancorate ai 13 nodi secondari della ramificazione.
pub fn botanical_oak_foliage(seed: f32, cards_per_cluster: usize) -> Mesh {
    let mut b = Buf::default();
    let (_, _, nodes) = oak_branch_architecture(seed);
    let crown_center = Vec3::new(0.0, 4.35, 0.0);
    let card_len = if cards_per_cluster >= 10 { 1.12 } else { 1.85 };
    let wide = if cards_per_cluster >= 10 { 0.96 } else { 1.45 };

    for (ni, &node) in nodes.iter().enumerate() {
        let cluster_r = if ni + 1 == nodes.len() { 0.95 } else { 0.82 };
        for ci in 0..cards_per_cluster {
            let t = (ci as f32 + 0.5) / cards_per_cluster as f32;
            let phi = (1.0 - 1.65 * t).clamp(-0.9, 1.0).acos();
            let theta = ci as f32 * 2.399_963 + ni as f32 * 1.71 + seed;
            let local_d = Vec3::new(
                phi.sin() * theta.cos(),
                phi.cos() * 0.78 + 0.18,
                phi.sin() * theta.sin(),
            )
            .normalize_or(Vec3::Y);
            let anchor = node + local_d * (cluster_r * 0.34);
            let out_dir = ((anchor - crown_center).normalize_or(local_d) * 0.45 + local_d * 0.55)
                .normalize_or(Vec3::Y);
            let roll = ((ci * 3 + ni) as f32 * 1.9 + seed).sin() * 0.55;
            let sprig = OAK_SPRIGS[(ni + ci) % OAK_SPRIGS.len()];
            sprig_card(
                &mut b,
                anchor,
                out_dir,
                card_len,
                0.28,
                sprig,
                wide,
                roll,
                crown_center,
                3.2,
                0.35,
                0.96,
            );
        }
    }
    b.finish()
}

/// Tronco di latifoglia di fallback.
pub fn broadleaf_trunk() -> Mesh {
    botanical_oak_trunk(0.7)
}

/// Chioma di latifoglia di fallback.
#[allow(dead_code)]
pub fn broadleaf_foliage(seed: f32, cards: usize) -> Mesh {
    let per_cluster = (cards / 13).max(3);
    botanical_oak_foliage(seed, per_cluster)
}

/// Arbusto botanico: 24 rametti arcuati disposti su due corone sovrapposte con ombra di contatto alla radice.
pub fn bush(seed: f32) -> Mesh {
    bush_with_atlas(seed, &TWIGS)
}

/// Arbusto botanico a foglia larga (macchia mediterranea / sottobosco di quercia).
pub fn broadleaf_bush(seed: f32) -> Mesh {
    bush_with_atlas(seed, &OAK_SPRIGS)
}

fn bush_with_atlas(seed: f32, atlas: &[[f32; 4]; 4]) -> Mesh {
    let mut b = Buf::default();
    let center = Vec3::new(0.0, 0.36, 0.0);
    for i in 0..24 {
        let fi = i as f32;
        let inner = i >= 15;
        let a = fi * 2.399_963 + seed;
        let lift = if inner {
            0.72 + 0.22 * (fi * 1.7).sin()
        } else {
            0.34 + 0.26 * (fi * 1.3).cos()
        };
        let dir = Vec3::new(a.cos(), lift, a.sin()).normalize();
        let base = Vec3::new(
            a.cos() * 0.08,
            0.06 + if inner { 0.12 } else { 0.0 },
            a.sin() * 0.08,
        );
        let len = if inner { 0.74 } else { 0.92 };
        let roll = (fi * 2.1 + seed).sin() * 0.42;
        sprig_card(
            &mut b,
            base,
            dir,
            len,
            0.42,
            atlas[i % atlas.len()],
            0.92,
            roll,
            center,
            0.95,
            0.05,
            0.82,
        );
    }
    b.finish()
}

/// Mesh e materiali degli abeti (condivisi fra `world_props` e `nature`).
pub struct FirAssets {
    pub trunk: Handle<Mesh>,
    pub foliage: [Handle<Mesh>; 3],
    pub bark: Handle<StandardMaterial>,
    pub needles: [Handle<StandardMaterial>; 3],
    pub snow: Handle<StandardMaterial>,
}

impl FirAssets {
    pub fn new(
        meshes: &mut Assets<Mesh>,
        materials: &mut Assets<StandardMaterial>,
        server: &AssetServer,
    ) -> Self {
        let twig = pbr::load_tex(server, "textures/pbr/fir_twig_diff.png".into(), true);
        let nor = pbr::load_tex(server, "textures/pbr/fir_twig_nor.jpg".into(), false);
        let arm = pbr::load_tex(server, "textures/pbr/fir_twig_arm.jpg".into(), false);
        let needles = [0, 1, 2].map(|_| {
            materials.add(StandardMaterial {
                base_color_texture: Some(twig.clone()),
                normal_map_texture: Some(nor.clone()),
                metallic_roughness_texture: Some(arm.clone()),
                occlusion_texture: Some(arm.clone()),
                diffuse_transmission: 0.34,
                shading_domain: ShadingDomain::Foliage,
                subsurface_strength: 0.72,
                custom_shader_kind: CustomShaderKind::FoliageWind {
                    params: [0.92, 0.045, 0.93, 0.36],
                },
                alpha_mode: AlphaMode::Mask(0.30),
                double_sided: true,
                cull_mode: None,
                perceptual_roughness: 0.84,
                ..default()
            })
        });
        let snow = materials.add(StandardMaterial {
            base_color: Color::srgb(0.95, 0.97, 1.0),
            base_color_texture: Some(twig),
            emissive: LinearRgba::rgb(0.45, 0.48, 0.52),
            custom_shader_kind: CustomShaderKind::FoliageWind {
                params: [0.92, 0.045, 0.93, 0.36],
            },
            alpha_mode: AlphaMode::Mask(0.45),
            double_sided: true,
            cull_mode: None,
            ..default()
        });
        Self {
            trunk: meshes.add(trunk()),
            foliage: [0.0, 1.7, 3.9].map(|s| meshes.add(foliage(s))),
            bark: materials.add(pbr::material(server, "fir_bark", Vec2::ONE)),
            needles,
            snow,
        }
    }
}
