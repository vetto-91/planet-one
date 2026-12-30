//! Generatore procedurale deterministico dei 14 set di materiali PBR fotorealistici 1024×1024
//! (e copie `half/` 512×512) in `assets/textures/pbr/`.
//!
//! 100% codice originale del progetto (GPLv3): nessun file o campione esterno.
//! Tutte le funzioni di rumore, le stratificazioni petrografiche/botaniche e i campi cellulari
//! sono rigorosamente periodici su `[0, 1)²` per garantire una piastrellatura priva di cuciture.

use glam::{Vec2, Vec3};
use image::codecs::jpeg::JpegEncoder;
use image::{ImageBuffer, Rgba, RgbaImage};
use rayon::prelude::*;
use std::f32::consts::{FRAC_1_SQRT_2, PI, TAU};
use std::fs::{self, File};
use std::io::BufWriter;
use std::path::Path;

const FULL_SIZE: u32 = 1024;
const HALF_SIZE: u32 = 512;

#[derive(Clone, Copy)]
enum PbrKind {
    Grass,
    Sand,
    Cobble,
    Plaster,
    Planks,
    Stone,
    Tiles,
    Slate,
    Thatch,
    Cloth,
    Iron,
    Pebbles,
    FirBark,
    FirTwig,
}

const ALL_KINDS: [(PbrKind, &str, bool); 14] = [
    (PbrKind::Grass, "grass", false),
    (PbrKind::Sand, "sand", false),
    (PbrKind::Cobble, "cobble", false),
    (PbrKind::Plaster, "plaster", false),
    (PbrKind::Planks, "planks", false),
    (PbrKind::Stone, "stone", false),
    (PbrKind::Tiles, "tiles", false),
    (PbrKind::Slate, "slate", false),
    (PbrKind::Thatch, "thatch", false),
    (PbrKind::Cloth, "cloth", false),
    (PbrKind::Iron, "iron", false),
    (PbrKind::Pebbles, "pebbles", false),
    (PbrKind::FirBark, "fir_bark", false),
    (PbrKind::FirTwig, "fir_twig", true),
];

struct Sample {
    albedo: Vec3,
    alpha: f32,
    height: f32,
    roughness: f32,
    metallic: f32,
    cavity_ao: f32,
}

#[inline]
fn hash_u32(mut x: u32) -> u32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^ (x >> 16)
}

#[inline]
fn cell_hash(ix: i32, iy: i32, px: i32, py: i32, seed: u32) -> u32 {
    let wx = ix.rem_euclid(px) as u32;
    let wy = iy.rem_euclid(py) as u32;
    hash_u32(
        wx.wrapping_mul(374_761_393)
            .wrapping_add(wy.wrapping_mul(668_265_263))
            .wrapping_add(seed.wrapping_mul(2_246_822_519)),
    )
}

#[inline]
fn cell_f32(ix: i32, iy: i32, px: i32, py: i32, seed: u32) -> f32 {
    (cell_hash(ix, iy, px, py, seed) & 0x00ff_ffff) as f32 / 16_777_215.0
}

/// Rumore a gradiente periodico quintico su griglia `px × py`, risultato in `[0, 1]`.
fn grad_noise(u: f32, v: f32, px: i32, py: i32, seed: u32) -> f32 {
    let x = u * px as f32;
    let y = v * py as f32;
    let x0 = x.floor() as i32;
    let y0 = y.floor() as i32;
    let fx = x - x0 as f32;
    let fy = y - y0 as f32;
    let ux = fx * fx * fx * (fx * (fx * 6.0 - 15.0) + 10.0);
    let uy = fy * fy * fy * (fy * (fy * 6.0 - 15.0) + 10.0);

    let dot_corner = |cx: i32, cy: i32, dx: f32, dy: f32| -> f32 {
        let ang = cell_f32(cx, cy, px, py, seed) * TAU;
        ang.cos() * dx + ang.sin() * dy
    };

    let n00 = dot_corner(x0, y0, fx, fy);
    let n10 = dot_corner(x0 + 1, y0, fx - 1.0, fy);
    let n01 = dot_corner(x0, y0 + 1, fx, fy - 1.0);
    let n11 = dot_corner(x0 + 1, y0 + 1, fx - 1.0, fy - 1.0);

    let nx0 = n00 + (n10 - n00) * ux;
    let nx1 = n01 + (n11 - n01) * ux;
    ((nx0 + (nx1 - nx0) * uy) * FRAC_1_SQRT_2 + 0.5).clamp(0.0, 1.0)
}

fn fbm(u: f32, v: f32, base_px: i32, base_py: i32, octaves: u32, seed: u32) -> f32 {
    let mut sum = 0.0;
    let mut amp = 0.5;
    let mut norm = 0.0;
    let mut px = base_px;
    let mut py = base_py;
    for oct in 0..octaves {
        sum += grad_noise(u, v, px, py, seed.wrapping_add(oct * 97)) * amp;
        norm += amp;
        amp *= 0.5;
        px *= 2;
        py *= 2;
    }
    sum / norm.max(1e-5)
}

fn ridged_fbm(u: f32, v: f32, base_px: i32, base_py: i32, octaves: u32, seed: u32) -> f32 {
    let mut sum = 0.0;
    let mut amp = 0.5;
    let mut norm = 0.0;
    let mut px = base_px;
    let mut py = base_py;
    for oct in 0..octaves {
        let n = grad_noise(u, v, px, py, seed.wrapping_add(oct * 131));
        let r = 1.0 - (n * 2.0 - 1.0).abs();
        sum += r * r * amp;
        norm += amp;
        amp *= 0.5;
        px *= 2;
        py *= 2;
    }
    sum / norm.max(1e-5)
}

struct VoronoiHit {
    border: f32,
    local: Vec2,
    id1: f32,
    id2: f32,
    id3: f32,
}

/// Voronoi periodico su griglia `cx × cy` con vettore locale al centro della pietra per inclinazioni planari 3D.
fn voronoi(u: f32, v: f32, cx: i32, cy: i32, jitter: f32, seed: u32) -> VoronoiHit {
    let gx = u * cx as f32;
    let gy = v * cy as f32;
    let ix = gx.floor() as i32;
    let iy = gy.floor() as i32;
    let pos = Vec2::new(gx, gy);

    let mut d1 = 1e9f32;
    let mut p1 = Vec2::ZERO;
    let mut h1 = 0.0f32;
    let mut h2 = 0.0f32;
    let mut h3 = 0.0f32;
    let mut pts = [Vec2::ZERO; 9];
    let mut idx = 0usize;

    for dy in -1..=1 {
        for dx in -1..=1 {
            let nx = ix + dx;
            let ny = iy + dy;
            let jx = 0.5 + (cell_f32(nx, ny, cx, cy, seed) - 0.5) * jitter;
            let jy = 0.5 + (cell_f32(nx, ny, cx, cy, seed + 19) - 0.5) * jitter;
            let pt = Vec2::new(nx as f32 + jx, ny as f32 + jy);
            pts[idx] = pt;
            idx += 1;
            let dist = pt.distance(pos);
            if dist < d1 {
                d1 = dist;
                p1 = pt;
                h1 = cell_f32(nx, ny, cx, cy, seed + 47);
                h2 = cell_f32(nx, ny, cx, cy, seed + 83);
                h3 = cell_f32(nx, ny, cx, cy, seed + 137);
            }
        }
    }

    let mut border = 1e9f32;
    for pt in pts {
        let diff = pt - p1;
        let len = diff.length();
        if len > 1e-4 {
            let mid = (p1 + pt) * 0.5;
            let b = (mid - pos).dot(diff / len);
            border = border.min(b);
        }
    }
    VoronoiHit {
        border: border.max(0.0),
        local: pos - p1,
        id1: h1,
        id2: h2,
        id3: h3,
    }
}

#[inline]
fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn sample_material(kind: PbrKind, u: f32, v: f32) -> Sample {
    match kind {
        PbrKind::Grass => {
            // Prato naturale ad alta frequenza: micro-steli intrecciati, muschio umido, humus e paglia secca.
            let macro_patch = fbm(u, v, 4, 4, 4, 1001);
            let moss_patch = fbm(u + 0.23, v + 0.41, 12, 12, 3, 1033);
            let blades_a = ridged_fbm(u + v * 0.22, v, 64, 32, 3, 1061);
            let blades_b = ridged_fbm(u, v - u * 0.28, 32, 64, 3, 1097);
            let micro_tuft = grad_noise(u, v, 192, 192, 1123);
            let blades = (blades_a * 0.55 + blades_b * 0.45) * 0.78 + micro_tuft * 0.22;
            let soil_peek = smoothstep(0.38, 0.19, blades * 0.68 + macro_patch * 0.32);

            let deep_turf = Vec3::new(0.15, 0.24, 0.09);
            let meadow_green = Vec3::new(0.25, 0.38, 0.14);
            let dry_fescue = Vec3::new(0.40, 0.39, 0.20);
            let humus = Vec3::new(0.21, 0.16, 0.11);

            let mut col = deep_turf.lerp(
                meadow_green,
                (blades * 0.70 + moss_patch * 0.30).clamp(0.0, 1.0),
            );
            col = col.lerp(dry_fescue, smoothstep(0.58, 0.88, macro_patch) * 0.34);
            col = col.lerp(humus, soil_peek * 0.58);
            col *= 0.92 + 0.16 * micro_tuft;

            let h = blades * 0.52 + moss_patch * 0.22 + micro_tuft * 0.16 + macro_patch * 0.10
                - soil_peek * 0.20;
            Sample {
                albedo: col,
                alpha: 1.0,
                height: h,
                roughness: 0.80 + 0.12 * soil_peek - 0.07 * blades,
                metallic: 0.0,
                cavity_ao: (0.74 + 0.26 * blades - 0.15 * soil_peek).clamp(0.46, 1.0),
            }
        }
        PbrKind::Sand => {
            // Sabbia marina quarzosa fine con micro-increspature eoliche asimmetriche e granuli minerali.
            let warp = (fbm(u, v, 5, 5, 3, 2003) - 0.5) * 0.055;
            let phase = (v * 11.0 + warp * 12.0 + (u * TAU * 2.0).sin() * 0.22).fract();
            // Profilo asimmetrico reale delle increspature di sabbia (pendio dolce sopravento, cresta netta sottovento).
            let ripple = if phase < 0.72 {
                smoothstep(0.0, 0.72, phase)
            } else {
                1.0 - smoothstep(0.72, 1.0, phase)
            };
            let quartz_fine = grad_noise(u, v, 320, 320, 2029);
            let mineral_dark = grad_noise(u, v, 256, 256, 2053);
            let shells = (grad_noise(u, v, 160, 160, 2063) - 0.84).max(0.0) * 5.2;
            let macro_dune = fbm(u, v, 6, 6, 4, 2089);

            let dry_sand = Vec3::new(0.74, 0.67, 0.54);
            let damp_trough = Vec3::new(0.61, 0.54, 0.42);
            let shell_grain = Vec3::new(0.87, 0.84, 0.78);

            let mut col = damp_trough.lerp(dry_sand, ripple * 0.52 + macro_dune * 0.48);
            col *= 0.93 + 0.14 * quartz_fine - 0.06 * smoothstep(0.72, 0.95, mineral_dark);
            col = col.lerp(shell_grain, shells.clamp(0.0, 0.55));

            let h = ripple * 0.38 + macro_dune * 0.32 + quartz_fine * 0.20 + shells * 0.10;
            Sample {
                albedo: col,
                alpha: 1.0,
                height: h,
                roughness: 0.74 + 0.13 * (1.0 - quartz_fine) - 0.12 * shells.min(1.0),
                metallic: 0.0,
                cavity_ao: (0.88 + 0.12 * ripple).clamp(0.68, 1.0),
            }
        }
        PbrKind::Cobble => {
            // Selciato storico europeo in sampietrini e ciottoli squadrati di porfido/granito/calcare
            // a corsi leggermente arcuati, fughe strette di sabbia/terra e inclinazione 3D per ogni pietra.
            let row_warp = (u * TAU * 2.0).sin() * 0.018;
            let wu = u + (fbm(u, v, 10, 10, 2, 3001) - 0.5) * 0.022;
            let wv = v + row_warp + (fbm(u, v, 10, 10, 2, 3019) - 0.5) * 0.020;
            let hit = voronoi(wu, wv, 16, 15, 0.62, 3041);

            // Smussatura organica degli angoli poligonali di Voronoi + micro-scheggiatura degli spigoli.
            let corner_round = (hit.local.length() * 0.14).powi(2);
            let chip = (fbm(u, v, 64, 64, 3, 3061) - 0.5) * 0.028;
            let b_chipped = (hit.border - corner_round + chip).max(0.0);
            let stone_mask = smoothstep(0.010, 0.052, b_chipped);
            let crown = smoothstep(0.012, 0.25, b_chipped).powf(0.52);

            let tilt = hit.local.x * (hit.id1 - 0.5) * 0.22 + hit.local.y * (hit.id2 - 0.5) * 0.22;

            let macro_rock = fbm(u, v, 36, 36, 4, 3079);
            let speckle = grad_noise(u, v, 256, 256, 3109);
            let vein = smoothstep(
                0.85,
                0.96,
                ridged_fbm(u + hit.id1, v + hit.id2, 24, 24, 3, 3137),
            );
            let edge_dust = smoothstep(0.14, 0.015, b_chipped) * stone_mask;

            let porphyry = Vec3::new(0.44, 0.39, 0.37);
            let grey_granite = Vec3::new(0.46, 0.46, 0.45);
            let warm_gneiss = Vec3::new(0.50, 0.47, 0.42);
            let dark_basalt = Vec3::new(0.37, 0.38, 0.39);

            let stone_base = if hit.id1 < 0.28 {
                porphyry.lerp(grey_granite, hit.id2)
            } else if hit.id1 < 0.62 {
                grey_granite.lerp(warm_gneiss, hit.id2)
            } else {
                warm_gneiss.lerp(dark_basalt, hit.id2 * 0.72)
            };

            let mut stone_col = stone_base * (0.88 + 0.19 * macro_rock) * (0.92 + 0.15 * speckle);
            stone_col = stone_col.lerp(Vec3::new(0.60, 0.58, 0.54), vein * 0.20);
            stone_col = stone_col.lerp(Vec3::new(0.46, 0.43, 0.39), edge_dust * 0.34);

            // Letto di sabbia e terra compatta con contrasto naturale (mai righe nere attorno ai sassi!).
            let moss_hint = smoothstep(0.66, 0.90, fbm(u, v, 10, 10, 3, 3163));
            let grit_sand = Vec3::new(0.37, 0.34, 0.30) * (0.86 + 0.26 * speckle);
            let joint_col = grit_sand.lerp(Vec3::new(0.30, 0.34, 0.23), moss_hint * 0.28);

            let col = joint_col.lerp(stone_col, stone_mask);
            let h = stone_mask * (0.34 + 0.40 * crown + tilt + 0.14 * macro_rock + 0.06 * speckle)
                + (1.0 - stone_mask) * (0.12 * speckle);
            let worn_top = crown * (0.65 + 0.35 * hit.id3);
            Sample {
                albedo: col,
                alpha: 1.0,
                height: h,
                roughness: (1.0 - stone_mask) * 0.93
                    + stone_mask * (0.74 - 0.24 * worn_top + 0.08 * speckle),
                metallic: 0.0,
                cavity_ao: (0.56 + 0.44 * stone_mask * (0.80 + 0.20 * crown)).clamp(0.46, 1.0),
            }
        }
        PbrKind::Plaster => {
            // Intonaco storico a calce e sabbia fine di fiume: velature minerali morbide, passate
            // larghe di cazzuola e micro-granulometria sabbiosa (senza macchie scure ripetitive!).
            let trowel_a = fbm(u * 1.0 + v * 0.25, v * 1.0 - u * 0.20, 5, 5, 4, 4007);
            let trowel_b = fbm(u, v, 14, 14, 3, 4027);
            let wash_cloud = fbm(u + 0.37, v + 0.19, 3, 3, 4, 4049);
            let fine_stucco = fbm(u, v, 48, 48, 3, 4073);
            let quartz_sand = grad_noise(u, v, 256, 256, 4091);
            let micro_grit = grad_noise(u, v, 384, 384, 4111);

            // Micro-cavillatura capillare sottilissima della calce stagionata (solo un filo d'ombra < 6%).
            let hairline_a = ridged_fbm(u, v, 8, 8, 4, 4129);
            let hairline = smoothstep(0.965, 0.996, hairline_a) * 0.18;

            let fresh_lime = Vec3::new(0.84, 0.81, 0.75);
            let warm_travertine = Vec3::new(0.78, 0.74, 0.67);
            let sun_aged = Vec3::new(0.81, 0.77, 0.70);

            let mut col = warm_travertine.lerp(fresh_lime, wash_cloud * 0.62 + trowel_a * 0.38);
            col = col.lerp(sun_aged, trowel_b * 0.35);
            col *= 0.965 + 0.045 * quartz_sand + 0.025 * (fine_stucco - 0.5);
            col *= 1.0 - hairline * 0.28;

            let h = trowel_a * 0.34
                + trowel_b * 0.22
                + fine_stucco * 0.20
                + quartz_sand * 0.15
                + micro_grit * 0.09
                - hairline * 0.32;
            Sample {
                albedo: col,
                alpha: 1.0,
                height: h,
                roughness: (0.83 + 0.10 * (1.0 - trowel_a) + 0.05 * quartz_sand).clamp(0.74, 0.96),
                metallic: 0.0,
                cavity_ao: (0.96 - hairline * 0.26 - (1.0 - fine_stucco) * 0.04).clamp(0.72, 1.0),
            }
        }
        PbrKind::Planks => {
            // Tavolato autentico di rovere e castagno stagionato a 8 corsi con giunti a micro-bisello
            // sottilissimi (niente contorni neri da fumetto!), fibre longitudinali ad alta risoluzione,
            // archetti di durame ("cattedrali"), pori vascolari e specchiature midollari.
            let courses = 8.0f32;
            let row_f = v * courses;
            let row = row_f.floor() as i32;
            let rv = row_f.fract();

            // Ogni corso contiene 2 tavole sfalsate con giunto di testa sottile.
            let stagger = cell_f32(row, 0, 8, 1, 5003);
            let u_shifted = (u + stagger).fract() * 2.0;
            let plank_col = u_shifted.floor() as i32;
            let bu = u_shifted.fract();

            // Micro-bisello capillare realistico (~0.7% dell'altezza tavola, non una riga nera spessa!).
            let seam_y = smoothstep(0.002, 0.014, rv.min(1.0 - rv));
            let seam_x = smoothstep(0.001, 0.007, bu.min(1.0 - bu));
            let board_mask = seam_y * seam_x;
            let edge_wear = smoothstep(0.045, 0.004, rv.min(1.0 - rv));

            let board_id = cell_f32(row, plank_col, 8, 2, 5021);
            let hue_id = cell_f32(row + 3, plank_col + 1, 8, 2, 5039);

            // Piccolo nodo naturale raro con deviazione sottile delle fibre.
            let has_knot = if cell_f32(row, plank_col, 8, 2, 5077) > 0.78 {
                1.0
            } else {
                0.0
            };
            let knot_u = 0.22 + 0.56 * cell_f32(row + 1, plank_col, 8, 2, 5051);
            let knot_v = 0.28 + 0.44 * cell_f32(row + 2, plank_col, 8, 2, 5059);
            let dk = Vec2::new((bu - knot_u) * 5.4, (rv - knot_v) * 1.4).length();
            let knot_deflect = has_knot * (-dk * 8.0).exp() * 0.26;

            // Fibre longitudinali fini del rovere (basse frequenze lungo U, altissime lungo V).
            let long_wave = fbm(bu, rv * 0.18 + board_id, 6, 32, 3, 5099);
            let fine_fibers = fbm(bu, rv + board_id, 14, 256, 3, 5107);
            let vessel_pores = grad_noise(u, v, 28, 416, 5119);
            let medullary_rays = smoothstep(0.78, 0.95, grad_noise(u, v, 96, 36, 5147));

            // Anelli di accrescimento a cattedrale allungata morbidi e fotografici (senza onde marcate!).
            let heart_u = 0.15 + 0.70 * hue_id;
            let heart_v = (hue_id - 0.5) * 1.2 + 0.5;
            let radial =
                (((bu - heart_u) * 0.95).powi(2) * 0.16 + ((rv - heart_v) * 1.55).powi(2)).sqrt();
            let ring_phase =
                radial * (4.2 + board_id * 2.8) + knot_deflect + (long_wave - 0.5) * 0.55;
            let latewood = smoothstep(0.62, 0.95, (ring_phase * TAU).cos() * 0.5 + 0.5);

            let honey_oak = Vec3::new(0.48, 0.36, 0.24);
            let aged_chestnut = Vec3::new(0.42, 0.30, 0.19);
            let late_umber = Vec3::new(0.35, 0.24, 0.15);

            let base_plank =
                honey_oak.lerp(aged_chestnut, hue_id * 0.72) * (0.93 + 0.13 * board_id);
            let mut wood = base_plank.lerp(late_umber, latewood * 0.26);
            wood *= 0.91 + 0.14 * fine_fibers + 0.05 * medullary_rays;
            let pore_pit = smoothstep(0.26, 0.05, vessel_pores) * (0.45 + 0.55 * latewood);
            wood *= 1.0 - pore_pit * 0.14;
            wood = wood.lerp(base_plank * 1.05, edge_wear * 0.18);
            let knot_core = has_knot * smoothstep(0.085, 0.015, dk);
            wood = wood.lerp(Vec3::new(0.24, 0.16, 0.10), knot_core * 0.62);

            let crevice_col = Vec3::new(0.25, 0.17, 0.11);
            let col = crevice_col.lerp(wood, board_mask);
            let h = 0.24
                + board_mask
                    * (0.40 + 0.16 * fine_fibers + 0.10 * (1.0 - latewood) - 0.12 * pore_pit
                        + 0.06 * long_wave);
            Sample {
                albedo: col,
                alpha: 1.0,
                height: h,
                roughness: (1.0 - board_mask) * 0.92
                    + board_mask
                        * (0.58 + 0.18 * latewood + 0.10 * pore_pit - 0.06 * medullary_rays),
                metallic: 0.0,
                cavity_ao: (0.58 + 0.42 * board_mask - pore_pit * 0.10).clamp(0.46, 1.0),
            }
        }
        PbrKind::Stone => {
            // Muratura storica in pietra calcarea e arenaria spaccata a corsi di altezza variabile
            // (non una griglia regolare di mattoni!), con fughe strette incassate di malta sabbiosa.
            const COURSE_EDGES: [f32; 9] = [0.0, 0.11, 0.26, 0.38, 0.55, 0.67, 0.81, 0.90, 1.0];
            let wy = (v + (fbm(u, v, 10, 10, 2, 6007) - 0.5) * 0.010).fract();
            let mut row = 0usize;
            for r in 0..8 {
                if wy >= COURSE_EDGES[r] && wy < COURSE_EDGES[r + 1] {
                    row = r;
                    break;
                }
            }
            let h_course = COURSE_EDGES[row + 1] - COURSE_EDGES[row];
            let rv = ((wy - COURSE_EDGES[row]) / h_course).clamp(0.0, 1.0);

            let blocks_in_row = [5i32, 4, 6, 4, 5, 4, 6, 5][row];
            let stagger = cell_f32(row as i32, 0, 8, 1, 6029);
            let wx = (u + stagger + (fbm(u, v, 14, 14, 2, 6043) - 0.5) * 0.014).fract();
            let bx_f = wx * blocks_in_row as f32;
            let col_idx = bx_f.floor() as i32;
            let bu = bx_f.fract();

            // Sbeccatura irregolare degli spigoli del concio e fuga stretta in malta di calce scura.
            let edge_chip = (fbm(u, v, 64, 64, 3, 6053) - 0.5) * 0.042;
            let dist_y = (rv.min(1.0 - rv) * h_course * 7.5 + edge_chip * 0.45).max(0.0);
            let dist_x =
                (bu.min(1.0 - bu) * (5.0 / blocks_in_row as f32) + edge_chip * 0.45).max(0.0);
            let joint_h = smoothstep(0.010, 0.038, dist_y);
            let joint_v = smoothstep(0.008, 0.034, dist_x);
            let block_mask = joint_h * joint_v;
            let arris = smoothstep(0.015, 0.19, dist_y.min(dist_x)).powf(0.45);

            let bid = cell_f32(col_idx, row as i32, blocks_in_row, 8, 6067);
            let bid2 = cell_f32(col_idx + 5, row as i32 + 2, blocks_in_row, 8, 6079);
            let tilt = (bu - 0.5) * (bid - 0.5) * 0.16 + (rv - 0.5) * (bid2 - 0.5) * 0.16;

            // Stratificazione sedimentaria orizzontale, fratture di spacco e granuli cristallini.
            let cleavage = ridged_fbm(u, v, 18, 18, 4, 6089);
            let strata = fbm(u * 0.5, v + bid, 8, 48, 3, 6101);
            let mineral_grain = grad_noise(u, v, 256, 256, 6113);
            let weather_streak = fbm(u, v * 0.4, 24, 6, 3, 6131);

            let pale_limestone = Vec3::new(0.57, 0.54, 0.49);
            let warm_sandstone = Vec3::new(0.56, 0.49, 0.40);
            let cool_dolomite = Vec3::new(0.47, 0.47, 0.46);

            let base = if bid < 0.42 {
                pale_limestone.lerp(warm_sandstone, bid2)
            } else {
                warm_sandstone.lerp(cool_dolomite, bid2 * 0.85)
            } * (0.90 + 0.18 * bid);

            let mut block_col = base
                * (0.86 + 0.18 * cleavage + 0.08 * strata)
                * (0.92 + 0.15 * mineral_grain)
                * (0.94 + 0.10 * weather_streak);
            // Spigoli leggermente schiariti dalla lavorazione a scalpello.
            let chipped_edge = smoothstep(0.11, 0.02, dist_y.min(dist_x)) * block_mask;
            block_col = block_col.lerp(base * 1.10, chipped_edge * 0.25);

            // Malta storica di calce e sabbia incassata in ombra (mai più chiara della pietra attorno!).
            let mortar = Vec3::new(0.40, 0.38, 0.34) * (0.82 + 0.30 * mineral_grain);

            let col = mortar.lerp(block_col, block_mask);
            let h = block_mask
                * (0.34
                    + 0.34 * arris
                    + tilt
                    + 0.18 * cleavage
                    + 0.08 * strata
                    + 0.06 * mineral_grain)
                + (1.0 - block_mask) * (0.10 * mineral_grain);
            Sample {
                albedo: col,
                alpha: 1.0,
                height: h,
                roughness: (1.0 - block_mask) * 0.94
                    + block_mask * (0.74 + 0.14 * (1.0 - cleavage) + 0.05 * mineral_grain),
                metallic: 0.0,
                cavity_ao: (0.48 + 0.52 * block_mask * (0.82 + 0.18 * arris)).clamp(0.40, 1.0),
            }
        }
        PbrKind::Tiles => {
            // Coppi storici in cotto fatto a mano (10 file longitudinali × 6 corsi embricati):
            // alternanza realistica tra canale concavo inferiore e coppo convesso superiore con gradino netto.
            let cols = 10.0f32;
            let rows = 6.0f32;
            let cu_f = u * cols;
            let col_i = cu_f.floor() as i32;
            let cu = cu_f.fract();
            let rv_f = v * rows + (fbm(u, v, 16, 16, 2, 7001) - 0.5) * 0.04;
            let row_i = rv_f.floor() as i32;
            let rv = rv_f.fract();

            // Coppo convesso centrale (`0.16..0.84`) appoggiato sui canali concavi laterali.
            let cap_mask = smoothstep(0.11, 0.21, cu) * smoothstep(0.89, 0.79, cu);
            let cap_u = ((cu - 0.16) / 0.68).clamp(0.0, 1.0);
            let cap_arch = (cap_u * PI).sin().powf(0.68);
            let pan_trough = 1.0 - (((cu + 0.5).fract() - 0.5).abs() * 2.0).powf(1.4) * 0.35;
            let lip_step = smoothstep(0.015, 0.095, rv);

            let tid = cell_f32(col_i, row_i, 10, 6, 7013);
            let tid_pan = cell_f32(col_i + 3, row_i, 10, 6, 7019);
            let clay_body = fbm(u, v, 24, 24, 4, 7027);
            let ceramic_grit = grad_noise(u, v, 256, 256, 7043);
            let soot_wash = fbm(u, v * 0.5, 12, 8, 3, 7057);
            let lichen = smoothstep(0.74, 0.92, fbm(u, v, 28, 28, 3, 7079));

            let sienna_fired = Vec3::new(0.58, 0.31, 0.19);
            let weathered_ochre = Vec3::new(0.63, 0.39, 0.24);
            let dark_kiln = Vec3::new(0.45, 0.24, 0.16);

            let pick_clay = |k: f32| -> Vec3 {
                if k < 0.45 {
                    dark_kiln.lerp(sienna_fired, k / 0.45)
                } else {
                    sienna_fired.lerp(weathered_ochre, (k - 0.45) / 0.55)
                }
            };
            let mut tile_col = pick_clay(tid_pan).lerp(pick_clay(tid), cap_mask);
            tile_col *= 0.88 + 0.20 * clay_body + 0.08 * (ceramic_grit - 0.5);
            // Deposito naturale di polvere/fuliggine nei canali concavi tra i coppi e sotto il labbro d'imbocco.
            let valley_shade = 0.72 + 0.28 * (cap_mask * cap_arch);
            tile_col *= valley_shade * (0.80 + 0.20 * lip_step) * (0.90 + 0.16 * soot_wash);
            tile_col = tile_col.lerp(Vec3::new(0.48, 0.49, 0.34), lichen * 0.36);

            let profile_h = pan_trough * 0.22 + cap_mask * (0.28 + 0.38 * cap_arch);
            let h = profile_h * (0.82 + 0.18 * lip_step) + lip_step * 0.14 + ceramic_grit * 0.06;
            Sample {
                albedo: tile_col,
                alpha: 1.0,
                height: h,
                roughness: (0.72 + 0.14 * (1.0 - cap_mask) + 0.08 * ceramic_grit + 0.06 * lichen)
                    .clamp(0.60, 0.95),
                metallic: 0.0,
                cavity_ao: (0.50 + 0.34 * cap_mask * cap_arch + 0.16 * lip_step).clamp(0.42, 1.0),
            }
        }
        PbrKind::Slate => {
            // Scandole d'ardesia spaccata a scaglia fine (8 corsi sfalsati) con sfaldature foliate e riflesso micaceo.
            let rows = 8.0f32;
            let rv_f = v * rows;
            let row_i = rv_f.floor() as i32;
            let rv = rv_f.fract();
            let stagger = if row_i.rem_euclid(2) == 0 { 0.0 } else { 0.5 };
            let cols = 6.0f32;
            let cu_f = (u + stagger / cols).fract() * cols;
            let col_i = cu_f.floor() as i32;
            let cu = cu_f.fract();

            let sid = cell_f32(col_i, row_i, 6, 8, 8009);
            let jagged = (fbm(u, v, 48, 48, 3, 8039) - 0.5) * 0.055;
            let overlap = smoothstep(0.010, 0.058, (rv + jagged).max(0.0));
            let side_gap = smoothstep(0.005, 0.022, cu.min(1.0 - cu));
            let foliation = fbm(u * 0.5, v * 2.0 + sid, 32, 64, 4, 8069);
            let micro_mica = grad_noise(u, v, 256, 256, 8087);

            let deep_slate = Vec3::new(0.23, 0.25, 0.28);
            let weathered_slate = Vec3::new(0.34, 0.36, 0.39);
            let mut col = deep_slate.lerp(
                weathered_slate,
                (sid * 0.50 + foliation * 0.50).clamp(0.0, 1.0),
            ) * (0.93 + 0.14 * micro_mica);
            let mask = overlap * side_gap;
            col *= 0.62 + 0.38 * mask;

            let h = mask * (0.42 + 0.26 * (1.0 - rv) + 0.24 * foliation + 0.08 * micro_mica);
            Sample {
                albedo: col,
                alpha: 1.0,
                height: h,
                roughness: (0.46 + 0.22 * foliation + 0.22 * (1.0 - mask)).clamp(0.38, 0.92),
                metallic: 0.03,
                cavity_ao: (0.50 + 0.50 * mask).clamp(0.42, 1.0),
            }
        }
        PbrKind::Thatch => {
            // Canna palustre e paglia di segale battuta a strati fitti ad altissima densità di steli.
            let warp = (fbm(u, v * 0.4, 14, 6, 3, 9001) - 0.5) * 0.032;
            let stalks_fine = ridged_fbm(u + warp, v * 0.20, 192, 12, 3, 9029);
            let stalks_med = ridged_fbm(u - warp * 0.6 + 0.17, v * 0.25, 96, 10, 3, 9059);
            let course_step = 0.76 + 0.24 * smoothstep(0.0, 0.22, (v * 5.0).fract());
            let weather_patch = fbm(u, v, 8, 6, 4, 9091);
            let straw = (stalks_fine * 0.58 + stalks_med * 0.42).clamp(0.0, 1.0);

            let fresh_straw = Vec3::new(0.58, 0.48, 0.30);
            let silver_reed = Vec3::new(0.43, 0.38, 0.28);
            let stalk_cavity = Vec3::new(0.21, 0.17, 0.11);

            let base_reed = silver_reed.lerp(fresh_straw, weather_patch);
            let col = stalk_cavity.lerp(base_reed, (0.26 + 0.74 * straw) * course_step);

            let h = straw * 0.60 + weather_patch * 0.22 + course_step * 0.18;
            Sample {
                albedo: col,
                alpha: 1.0,
                height: h,
                roughness: 0.84 + 0.11 * (1.0 - straw),
                metallic: 0.0,
                cavity_ao: (0.48 + 0.52 * straw * course_step).clamp(0.38, 1.0),
            }
        }
        PbrKind::Cloth => {
            // Tela storica in lino/canapa filata a mano: armatura fine ad alta densità (160 fili),
            // fiammature irregolari del filato e morbide pieghe naturali.
            let threads = 160.0f32;
            let wu = (u * threads * TAU).cos() * 0.5 + 0.5;
            let wv = (v * threads * TAU).cos() * 0.5 + 0.5;
            let checker =
                ((u * threads).floor() as i32 + (v * threads).floor() as i32).rem_euclid(2);
            let weave = if checker == 0 {
                wu * 0.68 + wv * 0.32
            } else {
                wv * 0.68 + wu * 0.32
            };
            let slub_u = fbm(u * 0.2, v, 8, 96, 3, 10007);
            let slub_v = fbm(u, v * 0.2, 96, 8, 3, 10037);
            let soft_drape = fbm(u, v, 5, 5, 3, 10061);

            let raw_linen = Vec3::new(0.83, 0.79, 0.72);
            let warm_flax = Vec3::new(0.75, 0.70, 0.62);
            let yarn = (slub_u + slub_v) * 0.5;
            let col = warm_flax.lerp(raw_linen, yarn)
                * (0.86 + 0.18 * weave)
                * (0.95 + 0.09 * soft_drape);

            let h = weave * 0.50 + yarn * 0.28 + soft_drape * 0.22;
            Sample {
                albedo: col,
                alpha: 1.0,
                height: h,
                roughness: 0.87 + 0.09 * (1.0 - weave),
                metallic: 0.0,
                cavity_ao: (0.76 + 0.24 * weave).clamp(0.62, 1.0),
            }
        }
        PbrKind::Iron => {
            // Ferro battuto e acciaio forgiato a caldo con calamina brunita, micro-righe di lima e patina d'ossido.
            let hammer_facets = fbm(u, v, 16, 16, 3, 11003);
            let file_marks = fbm(u, v * 0.15, 128, 16, 3, 11027);
            let micro_grain = grad_noise(u, v, 256, 256, 11047);
            let scale_pits = smoothstep(0.72, 0.94, grad_noise(u, v, 160, 160, 11057));
            let oxide_patina = smoothstep(0.64, 0.86, fbm(u, v, 10, 10, 4, 11087));

            // `pbr.rs` moltiplica `Mat::Iron` per `[0.32, 0.31, 0.32]`: teniamo la riflettanza base calibrata per l'acciaio forgiato.
            let wrought_steel =
                Vec3::new(0.80, 0.82, 0.85) * (0.88 + 0.16 * file_marks + 0.06 * micro_grain);
            let dark_oxide = Vec3::new(0.58, 0.40, 0.28);
            let col =
                wrought_steel.lerp(dark_oxide, oxide_patina * 0.42) * (1.0 - scale_pits * 0.22);

            let h = hammer_facets * 0.44 + file_marks * 0.26 + micro_grain * 0.12
                - scale_pits * 0.28
                + oxide_patina * 0.10;
            Sample {
                albedo: col,
                alpha: 1.0,
                height: h,
                roughness: (0.36
                    + 0.18 * (1.0 - file_marks)
                    + 0.34 * oxide_patina
                    + 0.16 * scale_pits)
                    .clamp(0.26, 0.90),
                metallic: (0.91 - 0.58 * oxide_patina - 0.20 * scale_pits).clamp(0.20, 0.95),
                cavity_ao: (0.93 - scale_pits * 0.32).clamp(0.58, 1.0),
            }
        }
        PbrKind::Pebbles => {
            // Greto fluviale fotorealistico con ciottoli levigati a tre pezzature, inclinazione 3D e sabbia umida.
            let big = voronoi(u, v, 14, 14, 0.84, 12007);
            let med = voronoi(u + 0.19, v + 0.33, 26, 26, 0.86, 12041);
            let fine_gravel = grad_noise(u, v, 192, 192, 12073);
            let mineral_speck = grad_noise(u, v, 320, 320, 12097);

            let big_h = smoothstep(0.03, 0.32, big.border).powf(0.52)
                * if big.id2 > 0.24 { 1.0 } else { 0.0 };
            let med_h = smoothstep(0.025, 0.30, med.border).powf(0.52) * 0.66;

            let wet_silt =
                Vec3::new(0.28, 0.25, 0.21) * (0.80 + 0.28 * fine_gravel + 0.10 * mineral_speck);
            let pick_pebble = |k: f32, k2: f32| -> Vec3 {
                let a = if k < 0.28 {
                    Vec3::new(0.56, 0.53, 0.48)
                } else if k < 0.58 {
                    Vec3::new(0.38, 0.40, 0.42)
                } else if k < 0.82 {
                    Vec3::new(0.52, 0.44, 0.35)
                } else {
                    Vec3::new(0.67, 0.65, 0.61)
                };
                a * (0.88 + 0.22 * k2)
            };

            let (h_stone, tilt, stone_col) = if big_h >= med_h {
                let t = big.local.x * (big.id1 - 0.5) * 0.18 + big.local.y * (big.id3 - 0.5) * 0.18;
                (
                    big_h,
                    t,
                    pick_pebble(big.id1, big.id3) * (0.90 + 0.18 * mineral_speck),
                )
            } else {
                let t = med.local.x * (med.id1 - 0.5) * 0.18 + med.local.y * (med.id3 - 0.5) * 0.18;
                (
                    med_h,
                    t,
                    pick_pebble(med.id1, med.id2) * (0.88 + 0.18 * mineral_speck),
                )
            };
            let mask = smoothstep(0.05, 0.20, h_stone);
            let col = wet_silt.lerp(stone_col, mask);
            Sample {
                albedo: col,
                alpha: 1.0,
                height: mask * (h_stone * 0.76 + tilt) + fine_gravel * 0.16 + mineral_speck * 0.08,
                roughness: (1.0 - mask) * 0.86 + mask * (0.44 + 0.24 * (1.0 - h_stone)),
                metallic: 0.0,
                cavity_ao: (0.46 + 0.54 * mask * (0.74 + 0.26 * h_stone)).clamp(0.38, 1.0),
            }
        }
        PbrKind::FirBark => {
            // Corteccia naturale di abete rosso / conifera matura a placche squamose longitudinali,
            // fibre legnose sfogliate e fessure profonde (niente poligoni geometrici piatti!).
            let warp_u = (fbm(u, v, 8, 8, 3, 13001) - 0.5) * 0.042;
            let hit = voronoi(u + warp_u, v, 16, 6, 0.74, 13033);
            let rag = (fbm(u, v, 48, 24, 3, 13049) - 0.5) * 0.06;
            let plate = smoothstep(0.025, 0.16, (hit.border + rag).max(0.0));
            let fibers = ridged_fbm(u, v, 96, 16, 3, 13063);
            let flake = fbm(u, v, 32, 32, 4, 13081);
            let lichen = smoothstep(0.72, 0.90, fbm(u, v, 20, 20, 3, 13099));

            let fissure = Vec3::new(0.15, 0.10, 0.08) * (0.85 + 0.30 * fibers);
            let bark_warm = Vec3::new(0.36, 0.25, 0.19);
            let bark_ash = Vec3::new(0.41, 0.36, 0.32);
            let plate_col = bark_warm
                .lerp(bark_ash, hit.id1 * 0.55 + flake * 0.45)
                .lerp(Vec3::new(0.42, 0.46, 0.34), lichen * 0.38)
                * (0.84 + 0.22 * flake + 0.10 * fibers);

            let col = fissure.lerp(plate_col, plate);
            let h = plate * (0.42 + 0.28 * flake + 0.16 * fibers + 0.14 * hit.id2)
                + (1.0 - plate) * 0.08 * fibers;
            Sample {
                albedo: col,
                alpha: 1.0,
                height: h,
                roughness: 0.86 + 0.10 * (1.0 - plate),
                metallic: 0.0,
                cavity_ao: (0.38 + 0.62 * plate).clamp(0.32, 1.0),
            }
        }
        PbrKind::FirTwig => sample_fir_twig_atlas(u, v),
    }
}

/// Atlante botanico 1024×1024 a 4 quadranti (`2×2`) di fronde di conifera con rametti legnosi
/// squamati e aghi lievemente incurvati a spirale naturale (senza interferenze a griglia).
fn sample_fir_twig_atlas(gu: f32, gv: f32) -> Sample {
    let qx = usize::from(gu >= 0.5);
    let qy = usize::from(gv >= 0.5);
    let variant = (qy * 2 + qx) as f32;
    let lu = ((gu - qx as f32 * 0.5) * 2.0) * 2.0 - 1.0; // -1..+1
    let lv = (gv - qy as f32 * 0.5) * 2.0;
    let t_main = 1.0 - lv;

    let mut best_a = 0.0f32;
    let mut best_col = Vec3::new(0.10, 0.21, 0.09);
    let mut best_h = 0.0f32;
    let mut best_rough = 0.64f32;

    let mut eval_shoot =
        |p0: Vec2, dir: Vec2, len: f32, needle_len: f32, density: f32, seed: f32| {
            let rel = Vec2::new(lu, t_main) - p0;
            let perp = Vec2::new(-dir.y, dir.x);
            let along = rel.dot(dir);
            let across = rel.dot(perp);
            if along < -0.02 || along > len + needle_len * 0.90 {
                return;
            }
            let s = (along / len).clamp(0.0, 1.0);
            let stem_r = 0.012 * (1.0 - s * 0.58) * (len / 0.85).clamp(0.45, 1.0);
            if along >= 0.0 && along <= len && across.abs() < stem_r {
                let prof = (1.0 - (across / stem_r).powi(2)).sqrt();
                let bark_scale = ((along * 95.0 + seed).sin() * 0.5 + 0.5) * 0.16;
                let c = Vec3::new(0.30, 0.21, 0.14) * (0.76 + 0.28 * prof + bark_scale);
                if 0.68 + 0.24 * prof > best_h {
                    best_a = 1.0;
                    best_col = c;
                    best_h = 0.68 + 0.24 * prof;
                    best_rough = 0.85;
                }
            }

            let aw = across.abs();
            let taper = (1.0 - s * 0.36) * (1.0 - ((s - 0.90).max(0.0) / 0.10).powi(2)).max(0.20);
            let max_w = needle_len * taper;
            if aw > max_w * 1.15 {
                return;
            }
            // Leggera curvatura botanica in avanti dell'ago verso la punta del germoglio.
            let curve = 0.74 * aw + 0.95 * aw * aw;
            let base_along = along - curve;
            if base_along < -0.012 || base_along > len * 1.01 {
                return;
            }
            let pitch = 0.019 / density;
            let side_off = if across > 0.0 { 0.37 } else { 0.0 };
            let idx_f = base_along / pitch + seed * 0.41 + side_off;
            let cell = idx_f.round();
            let j1 = ((cell * 12.9898 + seed * 78.233).sin() * 43_758.547).fract();
            let j2 = ((cell * 39.3467 + seed * 19.173).cos() * 29_143.312)
                .fract()
                .abs();
            let this_len = max_w * (0.78 + 0.34 * j1);
            if aw > this_len {
                return;
            }
            let tip_t = (aw / this_len).clamp(0.0, 1.0);
            let dist_to_needle = ((idx_f - cell + (j2 - 0.5) * 0.18 * tip_t).abs() * pitch) * 0.76;
            let needle_half_w = 0.0064 * (1.0 - tip_t.powi(2) * 0.62);
            if dist_to_needle <= needle_half_w {
                let edge = ((needle_half_w - dist_to_needle) / 0.0024).clamp(0.0, 1.0);
                let ridge = 1.0 - (dist_to_needle / needle_half_w).powi(2);
                let deep = Vec3::new(0.08, 0.17, 0.07);
                let mid = Vec3::new(0.14, 0.28, 0.11);
                let bud = Vec3::new(0.22, 0.39, 0.15);
                let mut c = deep.lerp(mid, (s * 0.55 + tip_t * 0.45).clamp(0.0, 1.0));
                c = c.lerp(bud, smoothstep(0.72, 1.0, s) * 0.45 + tip_t * 0.14);
                let wax = (-((dist_to_needle / needle_half_w - 0.32).abs() * 5.5)).exp() * 0.08;
                c += Vec3::splat(wax);
                c *= 0.78 + 0.28 * ridge + 0.12 * j1;
                let h = 0.30 + 0.36 * ridge + 0.08 * j2 - 0.06 * tip_t;
                // Il ramo anteriore sovrascrive nettamente quello sottostante invece di fondersi a griglia!
                if h > best_h + 0.015 || best_a < 0.15 {
                    best_a = best_a.max(edge);
                    best_h = h;
                    best_col = c;
                    best_rough = 0.54 + 0.16 * (1.0 - ridge);
                }
            }
        };

    let sway = (variant - 1.5) * 0.028;
    let main_dir = Vec2::new(sway, 1.0).normalize();
    eval_shoot(
        Vec2::new(0.0, 0.02),
        main_dir,
        0.89,
        0.155,
        1.18,
        variant + 1.0,
    );

    for pair in 0..6 {
        let pf = pair as f32;
        let attach = 0.11 + pf * 0.126;
        let span = (0.50 - pf * 0.065) * (0.92 + 0.14 * ((pf * 2.1 + variant).cos() * 0.5 + 0.5));
        for side in [-1.0f32, 1.0] {
            let ang = side * (0.84 - pf * 0.045) + sway * 0.5 + ((pf + variant) * 1.7).sin() * 0.05;
            let dir = Vec2::new(ang.sin(), ang.cos()).normalize();
            let p0 = Vec2::new(sway * attach, 0.02 + attach);
            eval_shoot(
                p0,
                dir,
                span,
                0.140 - pf * 0.008,
                1.10,
                variant * 7.0 + pf * 3.0 + side,
            );

            if pair < 3 {
                let sub_p0 = p0 + dir * (span * 0.45);
                let sub_ang = ang + side * 0.40;
                let sub_dir = Vec2::new(sub_ang.sin(), sub_ang.cos()).normalize();
                eval_shoot(
                    sub_p0,
                    sub_dir,
                    span * 0.48,
                    0.115,
                    1.02,
                    variant * 13.0 + pf * 5.0 - side,
                );
            }
        }
    }

    Sample {
        albedo: best_col,
        alpha: best_a,
        height: best_h,
        roughness: best_rough,
        metallic: 0.0,
        cavity_ao: (0.62 + 0.38 * best_h).clamp(0.50, 1.0),
    }
}

fn save_jpeg(path: &Path, img: &RgbaImage) -> Result<(), String> {
    let w = img.width();
    let h = img.height();
    let mut rgb = Vec::with_capacity((w * h * 3) as usize);
    for px in img.pixels() {
        rgb.extend_from_slice(&[px[0], px[1], px[2]]);
    }
    let file = File::create(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut writer = BufWriter::new(file);
    let mut enc = JpegEncoder::new_with_quality(&mut writer, 94);
    enc.encode(&rgb, w, h, image::ExtendedColorType::Rgb8)
        .map_err(|e| format!("{}: {e}", path.display()))
}

fn save_png(path: &Path, img: &RgbaImage) -> Result<(), String> {
    img.save(path)
        .map_err(|e| format!("{}: {e}", path.display()))
}

fn downsample_half(img: &RgbaImage, is_normal: bool) -> RgbaImage {
    let nw = img.width() / 2;
    let nh = img.height() / 2;
    ImageBuffer::from_fn(nw, nh, |x, y| {
        let p = [
            *img.get_pixel(x * 2, y * 2),
            *img.get_pixel(x * 2 + 1, y * 2),
            *img.get_pixel(x * 2, y * 2 + 1),
            *img.get_pixel(x * 2 + 1, y * 2 + 1),
        ];
        if is_normal {
            let mut n = Vec3::ZERO;
            for c in p {
                n += Vec3::new(
                    c[0] as f32 / 127.5 - 1.0,
                    c[1] as f32 / 127.5 - 1.0,
                    c[2] as f32 / 127.5 - 1.0,
                );
            }
            let n = n.normalize_or(Vec3::Z);
            Rgba([
                ((n.x * 0.5 + 0.5) * 255.0) as u8,
                ((n.y * 0.5 + 0.5) * 255.0) as u8,
                ((n.z * 0.5 + 0.5) * 255.0) as u8,
                255,
            ])
        } else {
            Rgba([0, 1, 2, 3].map(|k| {
                ((u16::from(p[0][k])
                    + u16::from(p[1][k])
                    + u16::from(p[2][k])
                    + u16::from(p[3][k])
                    + 2)
                    / 4) as u8
            }))
        }
    })
}

pub fn generate_all_pbr(root: &Path) -> Result<(), String> {
    let out_dir = root.join("assets/textures/pbr");
    let half_dir = out_dir.join("half");
    fs::create_dir_all(&half_dir).map_err(|e| e.to_string())?;
    let _ = HALF_SIZE;

    ALL_KINDS
        .par_iter()
        .try_for_each(|&(kind, name, png_albedo)| {
            let n = FULL_SIZE as usize;
            let samples: Vec<Sample> = (0..n)
                .into_par_iter()
                .flat_map_iter(|y| {
                    let v = (y as f32 + 0.5) / FULL_SIZE as f32;
                    (0..n).map(move |x| {
                        let u = (x as f32 + 0.5) / FULL_SIZE as f32;
                        sample_material(kind, u, v)
                    })
                })
                .collect();

            let mut diff_img = RgbaImage::new(FULL_SIZE, FULL_SIZE);
            for y in 0..n {
                for x in 0..n {
                    let s = &samples[y * n + x];
                    let mut col = s.albedo;
                    if png_albedo && s.alpha < 0.05 {
                        let mut acc = Vec3::ZERO;
                        let mut wsum = 0.0f32;
                        for dy in -3i32..=3 {
                            for dx in -3i32..=3 {
                                let nx = (x as i32 + dx).clamp(0, n as i32 - 1) as usize;
                                let ny = (y as i32 + dy).clamp(0, n as i32 - 1) as usize;
                                let ns = &samples[ny * n + nx];
                                if ns.alpha > 0.25 {
                                    acc += ns.albedo * ns.alpha;
                                    wsum += ns.alpha;
                                }
                            }
                        }
                        if wsum > 0.0 {
                            col = acc / wsum;
                        }
                    }
                    diff_img.put_pixel(
                        x as u32,
                        y as u32,
                        Rgba([
                            (col.x.clamp(0.0, 1.0) * 255.0) as u8,
                            (col.y.clamp(0.0, 1.0) * 255.0) as u8,
                            (col.z.clamp(0.0, 1.0) * 255.0) as u8,
                            (s.alpha.clamp(0.0, 1.0) * 255.0) as u8,
                        ]),
                    );
                }
            }

            let normal_strength = match kind {
                PbrKind::Cobble | PbrKind::Stone | PbrKind::Tiles => 7.6,
                PbrKind::FirBark | PbrKind::Pebbles => 6.4,
                PbrKind::Planks | PbrKind::Slate | PbrKind::Thatch => 5.2,
                PbrKind::Grass | PbrKind::FirTwig | PbrKind::Cloth => 4.2,
                PbrKind::Sand | PbrKind::Iron => 3.4,
                PbrKind::Plaster => 2.7,
            };

            let mut nor_img = RgbaImage::new(FULL_SIZE, FULL_SIZE);
            let mut arm_img = RgbaImage::new(FULL_SIZE, FULL_SIZE);

            for y in 0..n {
                let ym = (y + n - 1) % n;
                let yp = (y + 1) % n;
                for x in 0..n {
                    let xm = (x + n - 1) % n;
                    let xp = (x + 1) % n;

                    let h = |ix: usize, iy: usize| samples[iy * n + ix].height;
                    let gx = (h(xp, ym) + 2.0 * h(xp, y) + h(xp, yp))
                        - (h(xm, ym) + 2.0 * h(xm, y) + h(xm, yp));
                    let gy = (h(xm, yp) + 2.0 * h(x, yp) + h(xp, yp))
                        - (h(xm, ym) + 2.0 * h(x, ym) + h(xp, ym));
                    let nvec = Vec3::new(
                        -gx * normal_strength * 0.25,
                        gy * normal_strength * 0.25,
                        1.0,
                    )
                    .normalize();
                    nor_img.put_pixel(
                        x as u32,
                        y as u32,
                        Rgba([
                            ((nvec.x * 0.5 + 0.5) * 255.0) as u8,
                            ((nvec.y * 0.5 + 0.5) * 255.0) as u8,
                            ((nvec.z * 0.5 + 0.5) * 255.0) as u8,
                            255,
                        ]),
                    );

                    let s = &samples[y * n + x];
                    let lap = (h(xm, y) + h(xp, y) + h(x, ym) + h(x, yp)) * 0.25 - s.height;
                    let ao = (s.cavity_ao - lap * 1.8).clamp(0.24, 1.0);
                    arm_img.put_pixel(
                        x as u32,
                        y as u32,
                        Rgba([
                            (ao * 255.0) as u8,
                            (s.roughness.clamp(0.05, 1.0) * 255.0) as u8,
                            (s.metallic.clamp(0.0, 1.0) * 255.0) as u8,
                            255,
                        ]),
                    );
                }
            }

            if png_albedo {
                save_png(&out_dir.join(format!("{name}_diff.png")), &diff_img)?;
                save_png(
                    &half_dir.join(format!("{name}_diff.png")),
                    &downsample_half(&diff_img, false),
                )?;
            } else {
                save_jpeg(&out_dir.join(format!("{name}_diff.jpg")), &diff_img)?;
                save_jpeg(
                    &half_dir.join(format!("{name}_diff.jpg")),
                    &downsample_half(&diff_img, false),
                )?;
            }
            save_jpeg(&out_dir.join(format!("{name}_nor.jpg")), &nor_img)?;
            save_jpeg(&out_dir.join(format!("{name}_arm.jpg")), &arm_img)?;
            save_jpeg(
                &half_dir.join(format!("{name}_nor.jpg")),
                &downsample_half(&nor_img, true),
            )?;
            save_jpeg(
                &half_dir.join(format!("{name}_arm.jpg")),
                &downsample_half(&arm_img, false),
            )?;
            Ok::<(), String>(())
        })
}
