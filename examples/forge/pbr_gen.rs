//! Generatore procedurale deterministico dei 14 set di materiali PBR 1024×1024 (e copie `half/` 512×512)
//! in `assets/textures/pbr/`.
//!
//! 100% codice originale del progetto (GPLv3): nessun file o campione esterno.
//! Tutte le funzioni di rumore e campi cellulari Voronoi sono rigorosamente periodici su `[0, 1)²`
//! per garantire una piastrellatura priva di cuciture su edifici, strade, tetti, alberi e terreno.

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

/// Voronoi periodico su griglia `cx × cy`: restituisce `(dist1, border_dist, id_hash_01, id2_01)`.
fn voronoi(u: f32, v: f32, cx: i32, cy: i32, jitter: f32, seed: u32) -> (f32, f32, f32, f32) {
    let gx = u * cx as f32;
    let gy = v * cy as f32;
    let ix = gx.floor() as i32;
    let iy = gy.floor() as i32;

    let mut d1 = 1e9f32;
    let mut p1 = Vec2::ZERO;
    let mut h1 = 0.0f32;
    let mut h2 = 0.0f32;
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
            let dist = pt.distance(Vec2::new(gx, gy));
            if dist < d1 {
                d1 = dist;
                p1 = pt;
                h1 = cell_f32(nx, ny, cx, cy, seed + 47);
                h2 = cell_f32(nx, ny, cx, cy, seed + 83);
            }
        }
    }

    // Distanza euclidea esatta dal bordo della cella di Voronoi (fuga di malta costante).
    let pos = Vec2::new(gx, gy);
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
    (d1, border.max(0.0), h1, h2)
}

#[inline]
fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn sample_material(kind: PbrKind, u: f32, v: f32) -> Sample {
    match kind {
        PbrKind::Grass => {
            let macro_patch = fbm(u, v, 4, 4, 4, 1001);
            let clover = fbm(u + 0.17, v + 0.31, 10, 10, 3, 1033);
            // Fasci incrociati di steli d'erba a micro-scala.
            let blades_a = ridged_fbm(u * 1.0 + v * 0.25, v * 3.0, 36, 18, 3, 1061);
            let blades_b = ridged_fbm(u * 2.5, u * 0.35 + v * 1.0, 20, 40, 3, 1097);
            let blades = blades_a.max(blades_b * 0.92);
            let soil_peek = smoothstep(0.36, 0.16, blades * 0.65 + macro_patch * 0.35);

            let deep_green = Vec3::new(0.14, 0.27, 0.09);
            let lush_green = Vec3::new(0.27, 0.44, 0.14);
            let sun_straw = Vec3::new(0.42, 0.46, 0.19);
            let damp_soil = Vec3::new(0.23, 0.17, 0.11);

            let mut col =
                deep_green.lerp(lush_green, (blades * 0.72 + clover * 0.28).clamp(0.0, 1.0));
            col = col.lerp(sun_straw, smoothstep(0.62, 0.88, macro_patch) * 0.38);
            col = col.lerp(damp_soil, soil_peek * 0.55);

            let h = blades * 0.58 + clover * 0.24 + macro_patch * 0.18 - soil_peek * 0.22;
            Sample {
                albedo: col,
                alpha: 1.0,
                height: h,
                roughness: 0.78 + 0.14 * soil_peek - 0.08 * blades,
                metallic: 0.0,
                cavity_ao: (0.76 + 0.24 * blades - 0.16 * soil_peek).clamp(0.45, 1.0),
            }
        }
        PbrKind::Sand => {
            let warp = (fbm(u, v, 6, 6, 3, 2003) - 0.5) * 0.08;
            // Increspature del vento e dell'onda sulla sabbia costiera.
            let ripple_phase = (v * 14.0 + warp * 14.0 + (u * TAU * 2.0).sin() * 0.35) * TAU;
            let ripple = (ripple_phase.sin() * 0.5 + 0.5).powf(0.75);
            let grains = grad_noise(u, v, 192, 192, 2029);
            let shells = (grad_noise(u, v, 128, 128, 2063) - 0.82).max(0.0) * 5.0;
            let dune_tone = fbm(u, v, 8, 8, 4, 2089);

            let dry_sand = Vec3::new(0.78, 0.70, 0.55);
            let trough_sand = Vec3::new(0.63, 0.55, 0.42);
            let shell_speck = Vec3::new(0.90, 0.87, 0.80);

            let mut col = trough_sand.lerp(dry_sand, ripple * 0.65 + dune_tone * 0.35);
            col *= 0.91 + 0.18 * grains;
            col = col.lerp(shell_speck, shells.clamp(0.0, 0.65));

            let h = ripple * 0.48 + dune_tone * 0.30 + grains * 0.14 + shells * 0.08;
            Sample {
                albedo: col,
                alpha: 1.0,
                height: h,
                roughness: 0.76 + 0.12 * (1.0 - ripple) - 0.10 * shells.min(1.0),
                metallic: 0.0,
                cavity_ao: (0.86 + 0.14 * ripple).clamp(0.65, 1.0),
            }
        }
        PbrKind::Cobble => {
            let wu = u + (fbm(u, v, 8, 8, 2, 3001) - 0.5) * 0.025;
            let wv = v + (fbm(u, v, 8, 8, 2, 3019) - 0.5) * 0.025;
            let (_, border, id1, id2) = voronoi(wu, wv, 10, 10, 0.76, 3041);
            let stone_mask = smoothstep(0.035, 0.135, border);
            let dome = smoothstep(0.03, 0.36, border).powf(0.58);
            let grain = fbm(u, v, 32, 32, 4, 3079);
            let pitting = grad_noise(u, v, 128, 128, 3109);

            let warm_granite = Vec3::new(0.52, 0.48, 0.43);
            let cool_basalt = Vec3::new(0.36, 0.37, 0.39);
            let ochre_limestone = Vec3::new(0.58, 0.52, 0.42);
            let stone_base = if id1 < 0.38 {
                warm_granite.lerp(cool_basalt, id2)
            } else if id1 < 0.74 {
                cool_basalt.lerp(ochre_limestone, id2)
            } else {
                ochre_limestone.lerp(warm_granite, id2)
            };
            let stone_col = stone_base * (0.82 + 0.28 * grain) * (0.92 + 0.14 * pitting);
            let mortar_col = Vec3::new(0.24, 0.22, 0.19) * (0.80 + 0.35 * grain);

            let col = mortar_col.lerp(stone_col, stone_mask);
            let h = stone_mask * (0.35 + 0.52 * dome + 0.13 * grain)
                + (1.0 - stone_mask) * 0.08 * pitting;
            Sample {
                albedo: col,
                alpha: 1.0,
                height: h,
                roughness: (1.0 - stone_mask) * 0.94 + stone_mask * (0.58 + 0.22 * (1.0 - dome)),
                metallic: 0.0,
                cavity_ao: (0.42 + 0.58 * stone_mask * (0.75 + 0.25 * dome)).clamp(0.35, 1.0),
            }
        }
        PbrKind::Plaster => {
            // Intonaco a calce spatolato a mano con velature minerali calde e micro-crepe d'età.
            let sweep = fbm(u * 1.2 + v * 0.3, v * 0.9 - u * 0.2, 6, 6, 4, 4007);
            let fine = fbm(u, v, 32, 32, 4, 4049);
            let sand_grit = grad_noise(u, v, 160, 160, 4073);
            let crack_raw = ridged_fbm(u, v, 10, 10, 3, 4099);
            let crack = smoothstep(0.90, 0.985, crack_raw) * 0.45;

            let warm_lime = Vec3::new(0.87, 0.83, 0.76);
            let aged_patina = Vec3::new(0.76, 0.71, 0.63);
            let mut col = aged_patina.lerp(warm_lime, (sweep * 0.65 + fine * 0.35).clamp(0.0, 1.0));
            col *= 0.95 + 0.09 * sand_grit;
            col *= 1.0 - crack * 0.38;

            let h = sweep * 0.45 + fine * 0.32 + sand_grit * 0.13 - crack * 0.55;
            Sample {
                albedo: col,
                alpha: 1.0,
                height: h,
                roughness: 0.82 + 0.12 * fine + 0.05 * crack,
                metallic: 0.0,
                cavity_ao: (0.94 - crack * 0.45).clamp(0.55, 1.0),
            }
        }
        PbrKind::Planks => {
            // Tavolato di quercia/castagno a 6 corsi sfalsati con venature ad anelli, nodi e biselli.
            let courses = 6.0f32;
            let row_f = v * courses;
            let row = row_f.floor() as i32;
            let rv = row_f.fract();
            let stagger = cell_f32(row, 0, 6, 1, 5003);
            let bu = (u + stagger).fract();
            // Giunto di testa ogni asse.
            let butt_dist = bu.min(1.0 - bu) * 3.2;
            let seam_y = smoothstep(0.018, 0.065, rv.min(1.0 - rv));
            let seam_x = smoothstep(0.008, 0.032, butt_dist);
            let board_mask = seam_y * seam_x;

            let board_id = cell_f32(row, 1, 6, 2, 5021);
            // Nodo occasionale nel legno.
            let knot_u = 0.22 + 0.56 * cell_f32(row, 2, 6, 3, 5039);
            let knot_v = 0.30 + 0.40 * cell_f32(row, 3, 6, 4, 5051);
            let has_knot = if cell_f32(row, 4, 6, 5, 5077) > 0.35 {
                1.0
            } else {
                0.0
            };
            let dk = Vec2::new((bu - knot_u) * 3.4, rv - knot_v).length();
            let knot_swirl = has_knot * (-dk * 7.5).exp() * 0.42;

            let fiber = fbm(bu, rv * 0.25 + board_id, 16, 48, 4, 5099);
            let fine_streak = fbm(bu * 0.5, rv + board_id, 8, 160, 3, 5107);
            let ring_coord =
                (rv - 0.5 + knot_swirl + (fiber - 0.5) * 0.14) * (14.0 + board_id * 8.0);
            let rings = (ring_coord * PI).sin().abs().powf(0.75);
            let pores = grad_noise(u, v, 32, 256, 5119);

            let light_oak = Vec3::new(0.50, 0.35, 0.21);
            let dark_grain = Vec3::new(0.39, 0.26, 0.15);
            let board_tint = 0.88 + 0.22 * board_id;
            let mut wood = dark_grain
                .lerp(light_oak, rings * 0.45 + fine_streak * 0.35 + fiber * 0.20)
                * board_tint;
            wood *= 0.93 + 0.13 * pores;
            wood = wood.lerp(
                Vec3::new(0.22, 0.14, 0.08),
                (has_knot * smoothstep(0.14, 0.02, dk)) * 0.72,
            );

            let gap_col = Vec3::new(0.13, 0.08, 0.05);
            let col = gap_col.lerp(wood, board_mask);
            let h = board_mask * (0.42 + 0.22 * rings + 0.22 * fine_streak + 0.14 * pores);
            Sample {
                albedo: col,
                alpha: 1.0,
                height: h,
                roughness: (1.0 - board_mask) * 0.96 + board_mask * (0.64 + 0.20 * (1.0 - rings)),
                metallic: 0.0,
                cavity_ao: (0.35 + 0.65 * board_mask).clamp(0.30, 1.0),
            }
        }
        PbrKind::Stone => {
            // Muratura medievale a conci sbozzati in corsi sfalsati con letti di malta di calce.
            let courses = 6.0f32;
            let wy = v + (fbm(u, v, 8, 8, 2, 6007) - 0.5) * 0.018;
            let row_f = wy * courses;
            let row = row_f.floor() as i32;
            let rv = row_f.fract();
            let blocks_in_row = if row.rem_euclid(2) == 0 { 4 } else { 5 };
            let stagger = cell_f32(row, 0, 6, 1, 6029);
            let bx_f = (u + stagger).fract() * blocks_in_row as f32
                + (fbm(u, v, 12, 12, 2, 6043) - 0.5) * 0.12;
            let col_idx = bx_f.floor() as i32;
            let bu = bx_f.fract();

            let joint_h = smoothstep(0.035, 0.12, rv.min(1.0 - rv));
            let joint_v = smoothstep(0.025, 0.085, bu.min(1.0 - bu));
            let block_mask = joint_h * joint_v;
            let pillow = smoothstep(0.03, 0.30, rv.min(1.0 - rv).min(bu.min(1.0 - bu))).powf(0.5);

            let bid = cell_f32(col_idx, row, blocks_in_row, 6, 6067);
            let chisel = ridged_fbm(u, v, 16, 16, 4, 6089);
            let micro = fbm(u, v, 48, 48, 3, 6113);

            let limestone = Vec3::new(0.56, 0.53, 0.48);
            let warm_sandstone = Vec3::new(0.58, 0.51, 0.42);
            let grey_ashlar = Vec3::new(0.45, 0.45, 0.46);
            let base = if bid < 0.4 {
                limestone.lerp(warm_sandstone, bid * 2.5)
            } else {
                warm_sandstone.lerp(grey_ashlar, (bid - 0.4) * 1.66)
            };
            let block_col = base * (0.82 + 0.24 * chisel) * (0.90 + 0.18 * micro);
            let mortar = Vec3::new(0.62, 0.59, 0.53) * (0.78 + 0.30 * micro);

            let col = mortar.lerp(block_col, block_mask);
            let h = block_mask * (0.36 + 0.38 * pillow + 0.26 * chisel)
                + (1.0 - block_mask) * 0.12 * micro;
            Sample {
                albedo: col,
                alpha: 1.0,
                height: h,
                roughness: (1.0 - block_mask) * 0.93 + block_mask * (0.72 + 0.16 * (1.0 - chisel)),
                metallic: 0.0,
                cavity_ao: (0.44 + 0.56 * block_mask * (0.80 + 0.20 * pillow)).clamp(0.38, 1.0),
            }
        }
        PbrKind::Tiles => {
            // Coppi curvi in terracotta mediterranea (8 colonne × 5 file sovrapposte).
            let cols = 8.0f32;
            let rows = 5.0f32;
            let cu_f = u * cols;
            let col_i = cu_f.floor() as i32;
            let cu = cu_f.fract();
            let rv_f = v * rows;
            let row_i = rv_f.floor() as i32;
            let rv = rv_f.fract();

            // Profilo ad arco del coppo convesso con leggero restringimento verso l'alto.
            let arch = (cu * PI).sin().powf(0.75);
            let overlap = smoothstep(0.0, 0.14, rv);
            let tid = cell_f32(col_i, row_i, 8, 5, 7001);
            let clay_var = fbm(u, v, 16, 16, 4, 7027);
            let lichen = (fbm(u, v, 20, 20, 3, 7057) - 0.68).max(0.0) * 3.0;

            let terra_warm = Vec3::new(0.68, 0.34, 0.20);
            let terra_aged = Vec3::new(0.52, 0.26, 0.16);
            let terra_pale = Vec3::new(0.74, 0.44, 0.27);
            let mut tile_col = if tid < 0.5 {
                terra_aged.lerp(terra_warm, tid * 2.0)
            } else {
                terra_warm.lerp(terra_pale, (tid - 0.5) * 2.0)
            };
            tile_col *= 0.85 + 0.26 * clay_var;
            tile_col *= 0.72 + 0.34 * arch;
            tile_col *= 0.68 + 0.32 * overlap;
            tile_col = tile_col.lerp(Vec3::new(0.46, 0.48, 0.30), (lichen * 0.42).clamp(0.0, 0.5));

            let h = arch * 0.62 + overlap * 0.26 + clay_var * 0.12;
            Sample {
                albedo: tile_col,
                alpha: 1.0,
                height: h,
                roughness: 0.66 + 0.18 * clay_var + 0.10 * lichen.min(1.0),
                metallic: 0.0,
                cavity_ao: (0.48 + 0.34 * arch + 0.18 * overlap).clamp(0.40, 1.0),
            }
        }
        PbrKind::Slate => {
            // Lastre d'ardesia alpina spaccate a scaglie sovrapposte (6 corsi sfalsati).
            let rows = 6.0f32;
            let rv_f = v * rows;
            let row_i = rv_f.floor() as i32;
            let rv = rv_f.fract();
            let stagger = if row_i.rem_euclid(2) == 0 { 0.0 } else { 0.5 };
            let cols = 5.0f32;
            let cu_f = (u + stagger / cols).fract() * cols;
            let col_i = cu_f.floor() as i32;
            let cu = cu_f.fract();

            let sid = cell_f32(col_i, row_i, 5, 6, 8009);
            let jagged = (fbm(u, v, 32, 32, 3, 8039) - 0.5) * 0.07;
            let overlap = smoothstep(0.02, 0.11, rv + jagged);
            let side_gap = smoothstep(0.012, 0.045, cu.min(1.0 - cu));
            let cleavage = fbm(u * 0.6, v * 1.8 + sid, 24, 24, 4, 8069);

            let blue_slate = Vec3::new(0.24, 0.27, 0.31);
            let silver_slate = Vec3::new(0.35, 0.38, 0.42);
            let mut col =
                blue_slate.lerp(silver_slate, (sid * 0.55 + cleavage * 0.45).clamp(0.0, 1.0));
            let mask = overlap * side_gap;
            col *= 0.55 + 0.45 * mask;

            let h = mask * (0.45 + 0.30 * (1.0 - rv) + 0.25 * cleavage);
            Sample {
                albedo: col,
                alpha: 1.0,
                height: h,
                roughness: 0.48 + 0.22 * cleavage + 0.20 * (1.0 - mask),
                metallic: 0.04,
                cavity_ao: (0.46 + 0.54 * mask).clamp(0.40, 1.0),
            }
        }
        PbrKind::Thatch => {
            // Paglia e canne palustri intrecciate a fasci densi per tetti rustici.
            let warp = (fbm(u, v * 0.4, 12, 6, 3, 9001) - 0.5) * 0.045;
            let stalks_a = ridged_fbm(u + warp, v * 0.22, 96, 8, 3, 9029);
            let stalks_b = ridged_fbm(u - warp * 0.7 + 0.13, v * 0.28, 128, 12, 2, 9059);
            let tiers = ((v * 4.0).fract() * 0.35 + 0.65).clamp(0.0, 1.0);
            let bundle = fbm(u, v, 10, 6, 3, 9091);
            let straw = (stalks_a * 0.62 + stalks_b * 0.38).clamp(0.0, 1.0);

            let golden_reed = Vec3::new(0.64, 0.52, 0.30);
            let weathered_straw = Vec3::new(0.42, 0.35, 0.22);
            let deep_shadow = Vec3::new(0.22, 0.17, 0.10);

            let mut col = weathered_straw.lerp(golden_reed, bundle);
            col = deep_shadow.lerp(col, (straw * 0.78 + 0.22) * tiers);

            let h = straw * 0.64 + bundle * 0.22 + tiers * 0.14;
            Sample {
                albedo: col,
                alpha: 1.0,
                height: h,
                roughness: 0.84 + 0.12 * (1.0 - straw),
                metallic: 0.0,
                cavity_ao: (0.46 + 0.54 * straw * tiers).clamp(0.38, 1.0),
            }
        }
        PbrKind::Cloth => {
            // Tela di lino/canapa naturale a trama incrociata (ordito e trama ben leggibili).
            let threads = 96.0f32;
            let wu = (u * threads * TAU).sin();
            let wv = (v * threads * TAU).sin();
            let checker =
                ((u * threads).floor() as i32 + (v * threads).floor() as i32).rem_euclid(2);
            let thread_h = if checker == 0 {
                (wu.abs() * 0.75 + 0.25) * (0.65 + 0.35 * wv.abs())
            } else {
                (wv.abs() * 0.75 + 0.25) * (0.65 + 0.35 * wu.abs())
            };
            let slub_x = fbm(u, v * 0.15, 64, 8, 2, 10007);
            let slub_y = fbm(u * 0.15, v, 8, 64, 2, 10037);
            let macro_fold = fbm(u, v, 6, 6, 3, 10061);

            let ecru_light = Vec3::new(0.88, 0.84, 0.76);
            let ecru_warm = Vec3::new(0.76, 0.71, 0.62);
            let yarn = (slub_x + slub_y) * 0.5;
            let col = ecru_warm.lerp(ecru_light, yarn)
                * (0.78 + 0.26 * thread_h)
                * (0.93 + 0.12 * macro_fold);

            let h = thread_h * 0.62 + yarn * 0.22 + macro_fold * 0.16;
            Sample {
                albedo: col,
                alpha: 1.0,
                height: h,
                roughness: 0.86 + 0.10 * (1.0 - thread_h),
                metallic: 0.0,
                cavity_ao: (0.68 + 0.32 * thread_h).clamp(0.55, 1.0),
            }
        }
        PbrKind::Iron => {
            // Ferro battuto forgiato con martellature morbide, striature di spazzolatura e lieve patina.
            let hammer = fbm(u, v, 14, 14, 3, 11003);
            let brush = fbm(u * 1.0, v * 0.2, 64, 12, 3, 11027);
            let pits = (grad_noise(u, v, 128, 128, 11057) - 0.74).max(0.0) * 3.0;
            let rust_mask = smoothstep(0.62, 0.84, fbm(u, v, 8, 8, 4, 11087));

            // Nota: `pbr.rs` moltiplica `Mat::Iron` per `rgb = [0.32, 0.31, 0.32]`, quindi teniamo
            // l'albedo metallica chiara così il prodotto finale ha la riflettanza reale dell'acciaio brunito.
            let forged_steel = Vec3::new(0.82, 0.84, 0.87) * (0.86 + 0.22 * brush);
            let warm_oxide = Vec3::new(0.68, 0.44, 0.28);
            let col = forged_steel.lerp(warm_oxide, rust_mask * 0.55) * (1.0 - pits * 0.25);

            let h = hammer * 0.50 + brush * 0.28 - pits * 0.32 + rust_mask * 0.14;
            Sample {
                albedo: col,
                alpha: 1.0,
                height: h,
                roughness: (0.34 + 0.20 * (1.0 - brush) + 0.38 * rust_mask + 0.15 * pits)
                    .clamp(0.24, 0.92),
                metallic: (0.90 - 0.65 * rust_mask).clamp(0.15, 0.95),
                cavity_ao: (0.92 - pits * 0.35).clamp(0.55, 1.0),
            }
        }
        PbrKind::Pebbles => {
            // Ciottoli levigati di torrente di varie pezzature immersi in ghiaia umida.
            let (_, b_big, id1, id2) = voronoi(u, v, 12, 12, 0.85, 12007);
            let (_, b_med, mid1, _) = voronoi(u + 0.21, v + 0.37, 24, 24, 0.85, 12041);
            let big_h =
                smoothstep(0.04, 0.34, b_big).powf(0.55) * if id2 > 0.22 { 1.0 } else { 0.0 };
            let med_h = smoothstep(0.03, 0.32, b_med).powf(0.55) * 0.68;
            let grit = fbm(u, v, 64, 64, 3, 12073);

            let silt = Vec3::new(0.26, 0.23, 0.19) * (0.82 + 0.32 * grit);
            let pick_stone = |k: f32| -> Vec3 {
                if k < 0.25 {
                    Vec3::new(0.62, 0.58, 0.52)
                } else if k < 0.55 {
                    Vec3::new(0.40, 0.42, 0.44)
                } else if k < 0.80 {
                    Vec3::new(0.54, 0.45, 0.34)
                } else {
                    Vec3::new(0.72, 0.70, 0.66)
                }
            };

            let (h_stone, stone_col) = if big_h >= med_h {
                (big_h, pick_stone(id1) * (0.86 + 0.24 * grit))
            } else {
                (med_h, pick_stone(mid1) * (0.84 + 0.24 * grit))
            };
            let mask = smoothstep(0.05, 0.22, h_stone);
            let col = silt.lerp(stone_col, mask);
            Sample {
                albedo: col,
                alpha: 1.0,
                height: h_stone * 0.82 + grit * 0.18,
                roughness: (1.0 - mask) * 0.88 + mask * (0.42 + 0.24 * (1.0 - h_stone)),
                metallic: 0.0,
                cavity_ao: (0.44 + 0.56 * mask * (0.72 + 0.28 * h_stone)).clamp(0.36, 1.0),
            }
        }
        PbrKind::FirBark => {
            // Corteccia squamosa bruno-rossastra di abete/conifera alpina con fessure resinose.
            let warp = (fbm(u, v * 0.5, 8, 8, 3, 13001) - 0.5) * 0.05;
            let (_, border, pid, _) = voronoi(u + warp, v * 0.45, 10, 8, 0.80, 13033);
            let plate = smoothstep(0.03, 0.18, border);
            let flake = fbm(u, v * 0.6, 32, 24, 4, 13063);
            let lichen = (fbm(u, v, 16, 16, 3, 13099) - 0.68).max(0.0) * 2.6;

            let fissure = Vec3::new(0.14, 0.09, 0.07);
            let bark_red = Vec3::new(0.38, 0.24, 0.17);
            let bark_grey = Vec3::new(0.42, 0.35, 0.29);
            let plate_col = bark_red
                .lerp(bark_grey, pid * 0.6 + flake * 0.4)
                .lerp(Vec3::new(0.38, 0.44, 0.28), (lichen * 0.4).clamp(0.0, 0.45))
                * (0.82 + 0.30 * flake);

            let col = fissure.lerp(plate_col, plate);
            let h = plate * (0.45 + 0.35 * flake + 0.20 * pid) + (1.0 - plate) * 0.08 * flake;
            Sample {
                albedo: col,
                alpha: 1.0,
                height: h,
                roughness: 0.86 + 0.10 * (1.0 - plate),
                metallic: 0.0,
                cavity_ao: (0.36 + 0.64 * plate).clamp(0.32, 1.0),
            }
        }
        PbrKind::FirTwig => sample_fir_twig_atlas(u, v),
    }
}

/// Atlante botanico 1024×1024 a 4 quadranti (`2×2`) di fronde d'abete con getto centrale legnoso,
/// 7 coppie di rametti secondari e fitta raggiera di aghi verde-argento con canale alfa nitido.
fn sample_fir_twig_atlas(gu: f32, gv: f32) -> Sample {
    let qx = usize::from(gu >= 0.5);
    let qy = usize::from(gv >= 0.5);
    let variant = (qy * 2 + qx) as f32;
    let lu = ((gu - qx as f32 * 0.5) * 2.0) * 2.0 - 1.0; // -1..+1
    let lv = (gv - qy as f32 * 0.5) * 2.0; // 0 = punta in alto, 1 = attacco in basso
    let t_main = 1.0 - lv; // 0 = base in basso, 1 = punta apicale in alto

    let mut best_a = 0.0f32;
    let mut best_col = Vec3::new(0.11, 0.24, 0.10);
    let mut best_h = 0.0f32;
    let mut best_rough = 0.66f32;

    let mut eval_shoot =
        |p0: Vec2, dir: Vec2, len: f32, needle_len: f32, density: f32, seed: f32| {
            let rel = Vec2::new(lu, t_main) - p0;
            let perp = Vec2::new(-dir.y, dir.x);
            let along = rel.dot(dir);
            let across = rel.dot(perp);
            if along < -0.02 || along > len + needle_len * 0.85 {
                return;
            }
            let s = (along / len).clamp(0.0, 1.0);
            // Rametto legnoso centrale.
            let stem_r = 0.013 * (1.0 - s * 0.58) * (len / 0.85).clamp(0.45, 1.0);
            if along >= 0.0 && along <= len && across.abs() < stem_r {
                let prof = (1.0 - (across / stem_r).powi(2)).sqrt();
                let c = Vec3::new(0.32, 0.21, 0.12) * (0.78 + 0.30 * prof);
                if 0.65 + 0.25 * prof > best_h {
                    best_a = 1.0;
                    best_col = c;
                    best_h = 0.65 + 0.25 * prof;
                    best_rough = 0.84;
                }
            }

            // Aghi d'abete disposti a pettine obliquo in avanti (~44°) su entrambi i lati del getto.
            let aw = across.abs();
            let taper = (1.0 - s * 0.38) * (1.0 - ((s - 0.92).max(0.0) / 0.08).powi(2)).max(0.18);
            let max_w = needle_len * taper;
            if aw > max_w * 1.12 {
                return;
            }
            // Coordinata indietro lungo l'ago inclinato verso l'apice (`angle ~ 48 deg`).
            let slant = 0.82f32;
            let base_along = along - aw * slant;
            if base_along < -0.015 || base_along > len * 1.01 {
                return;
            }
            let pitch = 0.021 / density;
            let idx_f = base_along / pitch + seed * 0.37 + if across > 0.0 { 0.5 } else { 0.0 };
            let cell = idx_f.round();
            let jitter = ((cell * 12.9898 + seed * 78.233).sin() * 43_758.547).fract();
            let this_len = max_w * (0.82 + 0.30 * jitter);
            if aw > this_len {
                return;
            }
            let dist_to_needle = ((idx_f - cell).abs() * pitch) * 0.78;
            let needle_half_w = 0.0072 * (1.0 - (aw / this_len).powi(2) * 0.55);
            if dist_to_needle <= needle_half_w {
                let edge = ((needle_half_w - dist_to_needle) / 0.0028).clamp(0.0, 1.0);
                let ridge = 1.0 - (dist_to_needle / needle_half_w).powi(2);
                let tip_t = (aw / this_len).clamp(0.0, 1.0);
                // Aghi maturi verde bosco alla base, germogli più freschi e luminosi verso le punte.
                let deep = Vec3::new(0.08, 0.20, 0.08);
                let mid = Vec3::new(0.15, 0.33, 0.12);
                let fresh = Vec3::new(0.26, 0.46, 0.17);
                let mut c = deep.lerp(mid, (s * 0.6 + tip_t * 0.4).clamp(0.0, 1.0));
                c = c.lerp(fresh, smoothstep(0.70, 1.0, s) * 0.55 + tip_t * 0.18);
                // Sottile riga cerosa argentea tipica dell'abete bianco.
                let wax = (-((dist_to_needle / needle_half_w - 0.35).abs() * 5.0)).exp() * 0.12;
                c += Vec3::splat(wax);
                c *= 0.76 + 0.30 * ridge + 0.12 * jitter;
                let h = 0.32 + 0.36 * ridge - 0.08 * tip_t;
                if edge > best_a || (edge > 0.5 && h > best_h) {
                    best_a = best_a.max(edge);
                    best_h = h;
                    best_col = c;
                    best_rough = 0.56 + 0.14 * (1.0 - ridge);
                }
            }
        };

    // Getto principale centrale (da `y = 0.02` a `0.93`).
    let sway = (variant - 1.5) * 0.03;
    let main_dir = Vec2::new(sway, 1.0).normalize();
    eval_shoot(
        Vec2::new(0.0, 0.02),
        main_dir,
        0.89,
        0.16,
        1.15,
        variant + 1.0,
    );

    // 6 coppie di rametti laterali a spina di pesce per riempire una fronda conifera densa e naturale.
    for pair in 0..6 {
        let pf = pair as f32;
        let attach = 0.11 + pf * 0.125;
        let span = (0.52 - pf * 0.068) * (0.92 + 0.14 * ((pf * 2.1 + variant).cos() * 0.5 + 0.5));
        for side in [-1.0f32, 1.0] {
            let ang = side * (0.86 - pf * 0.045) + sway * 0.5 + ((pf + variant) * 1.7).sin() * 0.04;
            let dir = Vec2::new(ang.sin(), ang.cos()).normalize();
            let p0 = Vec2::new(sway * attach, 0.02 + attach);
            eval_shoot(
                p0,
                dir,
                span,
                0.145 - pf * 0.008,
                1.08,
                variant * 7.0 + pf * 3.0 + side,
            );

            // Biforcazione terziaria sui primi 3 palchi inferiori per silhouette ricca e non geometrica.
            if pair < 3 {
                let sub_p0 = p0 + dir * (span * 0.44);
                let sub_ang = ang + side * 0.42;
                let sub_dir = Vec2::new(sub_ang.sin(), sub_ang.cos()).normalize();
                eval_shoot(
                    sub_p0,
                    sub_dir,
                    span * 0.50,
                    0.12,
                    1.0,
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
    let mut enc = JpegEncoder::new_with_quality(&mut writer, 92);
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

            // Dilatazione cromatica (color bleed) sui bordi trasparenti dei rametti d'abete così i mipmap
            // non producono aloni scuri.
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
                PbrKind::Cobble | PbrKind::Stone | PbrKind::Tiles => 8.4,
                PbrKind::Planks | PbrKind::FirBark | PbrKind::Pebbles => 6.8,
                PbrKind::Slate | PbrKind::Thatch | PbrKind::Cloth => 5.4,
                PbrKind::Grass | PbrKind::FirTwig => 4.6,
                PbrKind::Plaster | PbrKind::Sand | PbrKind::Iron => 3.9,
            };

            let mut nor_img = RgbaImage::new(FULL_SIZE, FULL_SIZE);
            let mut arm_img = RgbaImage::new(FULL_SIZE, FULL_SIZE);

            for y in 0..n {
                let ym = (y + n - 1) % n;
                let yp = (y + 1) % n;
                for x in 0..n {
                    let xm = (x + n - 1) % n;
                    let xp = (x + 1) % n;

                    // Gradiente Sobel 3×3 periodico (convenzione OpenGL `+Y` verso l'alto).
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
                    let ao = (s.cavity_ao - lap * 2.1).clamp(0.22, 1.0);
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
