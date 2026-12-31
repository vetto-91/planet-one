//! Generatore procedurale deterministico dei 15 set di materiali PBR fotorealistici 1024×1024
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
    Cliff,
    Tiles,
    Slate,
    Thatch,
    Cloth,
    Iron,
    Pebbles,
    FirBark,
    FirTwig,
}

const ALL_KINDS: [(PbrKind, &str, bool); 15] = [
    (PbrKind::Grass, "grass", false),
    (PbrKind::Sand, "sand", false),
    (PbrKind::Cobble, "cobble", false),
    (PbrKind::Plaster, "plaster", false),
    (PbrKind::Planks, "planks", false),
    (PbrKind::Stone, "stone", false),
    (PbrKind::Cliff, "cliff", false),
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
            // Prato fotografico stratificato: 3 strati incrociati di lamine erbose, micro-trifoglio
            // selvatico, muschio umido, humus scuro e steli secchi dorati con lucentezza rugiadosa.
            let macro_patch = fbm(u, v, 4, 4, 4, 1001);
            let moss_patch = fbm(u + 0.23, v + 0.41, 12, 12, 3, 1033);
            let warp = (fbm(u, v, 16, 16, 2, 1049) - 0.5) * 0.035;
            let blades_a = ridged_fbm(u + v * 0.24 + warp, v, 72, 32, 3, 1061);
            let blades_b = ridged_fbm(u - warp, v - u * 0.28, 32, 72, 3, 1097);
            let blades_c = ridged_fbm(u * 0.7 + v * 0.7, v * 0.7 - u * 0.7, 96, 48, 2, 1109);
            let clover = smoothstep(0.74, 0.90, grad_noise(u + warp, v - warp, 96, 96, 1117))
                * smoothstep(0.45, 0.72, moss_patch);
            let micro_tuft = grad_noise(u, v, 256, 256, 1123);
            let blades =
                (blades_a * 0.42 + blades_b * 0.34 + blades_c * 0.24) * 0.80 + micro_tuft * 0.20;
            let soil_peek = smoothstep(0.37, 0.18, blades * 0.68 + macro_patch * 0.32);

            let deep_turf = Vec3::new(0.10, 0.17, 0.06);
            let meadow_green = Vec3::new(0.19, 0.30, 0.10);
            let clover_green = Vec3::new(0.16, 0.27, 0.11);
            let dry_fescue = Vec3::new(0.35, 0.33, 0.17);
            let humus = Vec3::new(0.16, 0.12, 0.08);

            let mut col = deep_turf.lerp(
                meadow_green,
                (blades * 0.72 + moss_patch * 0.28).clamp(0.0, 1.0),
            );
            col = col.lerp(clover_green, clover * 0.48);
            col = col.lerp(dry_fescue, smoothstep(0.56, 0.88, macro_patch) * 0.36);
            col = col.lerp(humus, soil_peek * 0.62);
            col *= 0.90 + 0.19 * micro_tuft;

            let h = blades * 0.54
                + clover * 0.14
                + moss_patch * 0.18
                + micro_tuft * 0.14
                + macro_patch * 0.08
                - soil_peek * 0.22;
            Sample {
                albedo: col,
                alpha: 1.0,
                height: h,
                roughness: (0.78 + 0.14 * soil_peek - 0.10 * blades - 0.06 * clover)
                    .clamp(0.58, 0.95),
                metallic: 0.0,
                cavity_ao: (0.70 + 0.30 * blades - 0.18 * soil_peek).clamp(0.42, 1.0),
            }
        }
        PbrKind::Sand => {
            // Sabbia marina quarzosa fotografica: increspature eoliche/marine asimmetriche, micro-terrazze
            // di risacca, cristalli scintillanti di quarzo/mica, granuli scuri di biotite e frammenti di conchiglia.
            let warp = (fbm(u, v, 5, 5, 3, 2003) - 0.5) * 0.065;
            let phase = (v * 11.0 + warp * 12.0 + (u * TAU * 2.0).sin() * 0.24).fract();
            let ripple = if phase < 0.74 {
                smoothstep(0.0, 0.74, phase)
            } else {
                1.0 - smoothstep(0.74, 1.0, phase)
            };
            let sub_ripple = ((v * 33.0 + warp * 24.0) * TAU).sin() * 0.5 + 0.5;
            let quartz_fine = grad_noise(u, v, 384, 384, 2029);
            let mica_sparkle = smoothstep(0.90, 0.985, grad_noise(u, v, 512, 512, 2039));
            let mineral_dark = smoothstep(0.74, 0.96, grad_noise(u, v, 320, 320, 2053));
            let shells = (grad_noise(u, v, 176, 176, 2063) - 0.83).max(0.0) * 5.4;
            let macro_dune = fbm(u, v, 6, 6, 4, 2089);

            let dry_sand = Vec3::new(0.75, 0.67, 0.53);
            let damp_trough = Vec3::new(0.59, 0.52, 0.40);
            let shell_grain = Vec3::new(0.89, 0.86, 0.80);

            let mut col = damp_trough.lerp(dry_sand, ripple * 0.54 + macro_dune * 0.46);
            col *= 0.91 + 0.17 * quartz_fine - 0.09 * mineral_dark + 0.08 * mica_sparkle;
            col = col.lerp(shell_grain, shells.clamp(0.0, 0.58));

            let h = ripple * 0.38
                + sub_ripple * 0.06
                + macro_dune * 0.28
                + quartz_fine * 0.18
                + shells * 0.10;
            Sample {
                albedo: col,
                alpha: 1.0,
                height: h,
                roughness: (0.76 + 0.12 * (1.0 - quartz_fine)
                    - 0.14 * shells.min(1.0)
                    - 0.36 * mica_sparkle)
                    .clamp(0.32, 0.92),
                metallic: 0.0,
                cavity_ao: (0.85 + 0.15 * ripple - 0.04 * mineral_dark).clamp(0.65, 1.0),
            }
        }
        PbrKind::Cliff => {
            // Roccia viva geologica fotografica in calcare/dolomia/granito GRIGIO naturale per
            // versanti, scogliere, massi erratici e grotte: riflettanza sRGB calibrata alla vera
            // roccia grigia soleggiata (0.50..0.78 sRGB -> ~22..56% albedo lineare, mai nera!),
            // sfaldature angolari 3D inclinate (zero reticoli neri cellulari e zero conci/malta),
            // cenge stratificate, micro-cristalli di quarzo/feldspato/biotite e licheni sassosi.
            let wu = (fbm(u, v, 3, 3, 4, 15001) - 0.5) * 0.16
                + (ridged_fbm(u, v, 7, 7, 3, 15017) - 0.5) * 0.07;
            let wv = (fbm(u, v, 3, 3, 4, 15031) - 0.5) * 0.16
                + (ridged_fbm(u, v, 7, 7, 3, 15053) - 0.5) * 0.07;

            // Piani di clivaggio angolari 3D (usati per inclinare le facce nella normal map senza
            // alcun bordo Voronoi scuro nell'albedo!).
            let cleave_macro = voronoi(
                (u + wu * 1.15).rem_euclid(1.0),
                (v + wv * 1.15).rem_euclid(1.0),
                6,
                5,
                0.86,
                15043,
            );
            let cleave_tilt = cleave_macro.local.x * (cleave_macro.id1 - 0.5) * 0.36
                + cleave_macro.local.y * (cleave_macro.id2 - 0.5) * 0.36;
            let cleave_step =
                (cleave_macro.id3 - 0.5) * 0.18 * smoothstep(0.015, 0.09, cleave_macro.border);

            // Cenge e strati rocciosi naturali spezzati longitudinalmente (periodici `(1, 5)` su `[0,1)²`).
            let bed_mod = fbm(u + wu * 0.5, v + wv * 0.5, 4, 4, 3, 15061);
            let bed_raw = (v * 5.0 + u * 1.0 + wv * 2.8 + (bed_mod - 0.5) * 0.85).rem_euclid(1.0);
            let ledge = if bed_raw < 0.78 {
                smoothstep(0.0, 0.78, bed_raw)
            } else {
                1.0 - smoothstep(0.78, 1.0, bed_raw) * 0.92
            };
            let ledge_mask = smoothstep(0.24, 0.78, fbm(u, v, 5, 5, 3, 15073));

            // Creste spigolose di frattura multi-scala e giunti rettilinei naturali di clivaggio
            // (senza linee vermiformi di contorno `|fbm - 0.5|`!).
            let crag_macro = ridged_fbm(u + wu, v + wv, 4, 4, 4, 15077);
            let crag_mid = ridged_fbm(u - wv * 0.55, v + wu * 0.55, 9, 8, 4, 15101);
            let crag_sharp = ridged_fbm(u + wu * 0.28, v + wv * 0.28, 22, 20, 3, 15131);
            let crag_fine = ridged_fbm(u, v, 48, 44, 2, 15139);

            // Diaclasi geologiche angolari lungo i piani di clivaggio (discontinue e sfumate in grigio ardesia).
            let joint_gate = smoothstep(0.60, 0.86, fbm(u + 0.37, v + 0.19, 4, 4, 3, 15161));
            let joint_cleave =
                (1.0 - smoothstep(0.0, 0.022, cleave_macro.border)) * joint_gate * 0.68;
            let scarp_shadow = crag_mid.powf(4.2) * smoothstep(0.54, 0.84, crag_macro) * 0.42;
            let undercut = (1.0 - smoothstep(0.76, 0.96, bed_raw))
                * smoothstep(0.72, 0.84, bed_raw)
                * ledge_mask
                * 0.52;
            let fissure = joint_cleave.max(undercut).max(scarp_shadow).clamp(0.0, 1.0);

            // Grana minerale cristallina ad alta frequenza (quarzo, feldspato, biotite) + alveoli d'erosione.
            let coarse_grain = fbm(u, v, 64, 64, 3, 15227);
            let crystal_speck = grad_noise(u, v, 256, 256, 15241);
            let biotite_speck = smoothstep(0.76, 0.95, grad_noise(u, v, 320, 320, 15253));
            let feldspar_light = smoothstep(0.78, 0.96, grad_noise(u, v, 384, 384, 15263));
            let pit = smoothstep(
                0.83,
                0.97,
                grad_noise(u + wu * 0.1, v + wv * 0.1, 112, 112, 15211),
            ) * 0.26;

            let vein_d = (fbm(u + v, v * 2.0 - u, 6, 6, 4, 15269) - 0.508).abs();
            let quartz_vein = (1.0 - smoothstep(0.0, 0.0065, vein_d))
                * smoothstep(0.54, 0.82, fbm(u, v, 4, 4, 2, 15287))
                * (1.0 - fissure);
            let mineral_warmth = smoothstep(0.52, 0.88, fbm(u + 0.31, v + 0.17, 5, 5, 4, 15307));
            let lichen_patch = smoothstep(0.70, 0.92, fbm(u + 0.63, v + 0.49, 14, 14, 3, 15329))
                * smoothstep(0.45, 0.85, ledge)
                * (1.0 - fissure);

            // Tavolozza autentica di roccia calcarea e granitica grigia chiara/media alla luce del sole.
            let ash_grey = Vec3::new(0.62, 0.63, 0.65);
            let silver_limestone = Vec3::new(0.74, 0.74, 0.73);
            let slate_grey = Vec3::new(0.50, 0.51, 0.54);
            let weathered_buff = Vec3::new(0.67, 0.65, 0.61);
            let quartz_col = Vec3::new(0.87, 0.87, 0.85);
            let lichen_col = Vec3::new(0.61, 0.64, 0.56);
            let crevice_col = Vec3::new(0.39, 0.40, 0.42);

            let rock_body = (crag_macro * 0.55 + ledge * ledge_mask * 0.45).clamp(0.0, 1.0);
            let mut col = ash_grey.lerp(silver_limestone, bed_mod * 0.65 + crag_sharp * 0.35);
            col = col.lerp(slate_grey, smoothstep(0.56, 0.16, rock_body) * 0.46);
            col = col.lerp(weathered_buff, mineral_warmth * 0.22);
            col *= 0.90
                + 0.19 * (crag_mid * 0.42 + crag_sharp * 0.32 + coarse_grain * 0.26)
                + 0.07 * (cleave_macro.id1 - 0.5)
                + 0.08 * crystal_speck
                + 0.09 * feldspar_light
                - 0.08 * biotite_speck
                - 0.09 * pit;
            col = col.lerp(quartz_col, quartz_vein * 0.68);
            col = col.lerp(lichen_col, lichen_patch * 0.24);
            col = col.lerp(crevice_col, fissure * 0.64);

            let h = (0.38
                + crag_macro * 0.34
                + ledge * ledge_mask * 0.26
                + cleave_tilt
                + cleave_step
                + crag_mid * 0.24
                + crag_sharp * 0.16
                + crag_fine * 0.09
                + coarse_grain * 0.10
                + crystal_speck * 0.05
                - pit * 0.16
                - fissure * 0.46
                + quartz_vein * 0.03)
                .clamp(0.0, 1.55);

            Sample {
                albedo: col,
                alpha: 1.0,
                height: h,
                roughness: (0.76 + 0.12 * fissure + 0.07 * pit + 0.06 * lichen_patch
                    - 0.14 * crag_sharp
                    - 0.20 * feldspar_light
                    - 0.18 * quartz_vein)
                    .clamp(0.38, 0.94),
                metallic: 0.0,
                cavity_ao: (0.96 - fissure * 0.38 - pit * 0.20 - (1.0 - crag_mid) * 0.08)
                    .clamp(0.52, 1.0),
            }
        }
        PbrKind::Cobble => {
            // Selciato storico europeo fotografico in porfido, granito e gneiss: facce superiori
            // levigate dal calpestio, spigoli scalpellati, micro-inclusioni di quarzo, fughe profonde
            // con graniglia sabbiosa e ciuffi di muschio negli interstizi umidi.
            let row_warp = (u * TAU * 2.0).sin() * 0.019;
            let wu = u + (fbm(u, v, 10, 10, 3, 3001) - 0.5) * 0.026;
            let wv = v + row_warp + (fbm(u, v, 10, 10, 3, 3019) - 0.5) * 0.024;
            let hit = voronoi(wu, wv, 16, 15, 0.64, 3041);

            let corner_round = (hit.local.length() * 0.15).powi(2);
            let chip = (fbm(u, v, 72, 72, 3, 3061) - 0.5) * 0.032;
            let b_chipped = (hit.border - corner_round + chip).max(0.0);
            let stone_mask = smoothstep(0.012, 0.056, b_chipped);
            // Faccia superiore bombata ma spianata dall'usura secolare dei carri (`table_crown`).
            let crown = smoothstep(0.014, 0.24, b_chipped).powf(0.46);
            let chisel_facets = fbm(u + hit.id1, v + hit.id2, 48, 48, 2, 3067);

            let tilt = hit.local.x * (hit.id1 - 0.5) * 0.24 + hit.local.y * (hit.id2 - 0.5) * 0.24;

            let macro_rock = fbm(u, v, 36, 36, 4, 3079);
            let crystal_speck = grad_noise(u, v, 320, 320, 3109);
            let dark_mica = smoothstep(0.76, 0.94, grad_noise(u, v, 288, 288, 3119));
            let vein = smoothstep(
                0.84,
                0.96,
                ridged_fbm(u + hit.id1, v + hit.id2, 24, 24, 3, 3137),
            );
            let pitting = smoothstep(0.84, 0.97, grad_noise(u, v, 192, 192, 3149)) * 0.18;
            let edge_dust = smoothstep(0.13, 0.016, b_chipped) * stone_mask;

            let porphyry = Vec3::new(0.44, 0.38, 0.36);
            let grey_granite = Vec3::new(0.47, 0.47, 0.46);
            let warm_gneiss = Vec3::new(0.51, 0.47, 0.42);
            let dark_basalt = Vec3::new(0.35, 0.36, 0.38);

            let stone_base = if hit.id1 < 0.28 {
                porphyry.lerp(grey_granite, hit.id2)
            } else if hit.id1 < 0.62 {
                grey_granite.lerp(warm_gneiss, hit.id2)
            } else {
                warm_gneiss.lerp(dark_basalt, hit.id2 * 0.76)
            };

            let mut stone_col = stone_base
                * (0.86 + 0.20 * macro_rock + 0.06 * (chisel_facets - 0.5))
                * (0.90 + 0.18 * crystal_speck - 0.10 * dark_mica);
            stone_col = stone_col.lerp(Vec3::new(0.64, 0.62, 0.58), vein * 0.24);
            stone_col = stone_col.lerp(Vec3::new(0.45, 0.42, 0.38), edge_dust * 0.36);
            stone_col *= 1.0 - pitting * 0.35;

            let moss_hint = smoothstep(0.64, 0.88, fbm(u, v, 10, 10, 3, 3163));
            let joint_gravel = smoothstep(0.70, 0.92, grad_noise(u, v, 160, 160, 3181));
            let grit_sand =
                Vec3::new(0.34, 0.31, 0.27) * (0.82 + 0.26 * crystal_speck + 0.18 * joint_gravel);
            let joint_col = grit_sand.lerp(Vec3::new(0.27, 0.33, 0.20), moss_hint * 0.38);

            let col = joint_col.lerp(stone_col, stone_mask);
            let h = stone_mask
                * (0.32
                    + 0.42 * crown
                    + tilt
                    + 0.12 * macro_rock
                    + 0.07 * chisel_facets
                    + 0.05 * crystal_speck
                    - pitting)
                + (1.0 - stone_mask) * (0.10 * crystal_speck + 0.08 * joint_gravel);
            let worn_top = crown * (0.60 + 0.40 * hit.id3);
            Sample {
                albedo: col,
                alpha: 1.0,
                height: h,
                roughness: ((1.0 - stone_mask) * 0.94
                    + stone_mask
                        * (0.76 - 0.30 * worn_top + 0.10 * crystal_speck + 0.12 * pitting))
                    .clamp(0.36, 0.96),
                metallic: 0.0,
                cavity_ao: (0.48 + 0.52 * stone_mask * (0.76 + 0.24 * crown) - pitting * 0.25)
                    .clamp(0.38, 1.0),
            }
        }
        PbrKind::Plaster => {
            // Intonaco storico a calce spenta e sabbia fluviale: archi incrociati di spatola/cazzuola,
            // velature minerali di latte di calce, micro-granuli sabbiosi affioranti dove lo scialbo
            // è consumato dal sole e sottilissime cavillature di stagionatura.
            let arc_u = u + (v * TAU).sin() * 0.04;
            let arc_v = v - (u * TAU).cos() * 0.04;
            let trowel_a = fbm(arc_u + arc_v * 0.25, arc_v - arc_u * 0.20, 5, 5, 4, 4007);
            let trowel_b = fbm(u, v, 14, 14, 3, 4027);
            let wash_cloud = fbm(u + 0.37, v + 0.19, 3, 3, 4, 4049);
            let rain_patina = fbm(u, v * 0.35, 18, 4, 3, 4057);
            let fine_stucco = fbm(u, v, 48, 48, 3, 4073);
            let worn_lime = smoothstep(0.62, 0.86, fbm(u + 0.11, v + 0.29, 9, 9, 3, 4079));
            let quartz_sand = grad_noise(u, v, 288, 288, 4091);
            let micro_grit = grad_noise(u, v, 448, 448, 4111);

            let hairline_a = ridged_fbm(u, v, 8, 8, 4, 4129);
            let hairline = smoothstep(0.962, 0.995, hairline_a) * 0.22;

            let fresh_lime = Vec3::new(0.84, 0.81, 0.75);
            let warm_travertine = Vec3::new(0.77, 0.73, 0.66);
            let sandy_undercoat = Vec3::new(0.74, 0.69, 0.61);

            let mut col = warm_travertine.lerp(fresh_lime, wash_cloud * 0.58 + trowel_a * 0.42);
            col = col.lerp(sandy_undercoat, worn_lime * 0.32);
            col *= 0.955
                + 0.050 * quartz_sand * (0.6 + 0.8 * worn_lime)
                + 0.028 * (fine_stucco - 0.5)
                + 0.024 * (rain_patina - 0.5);
            col *= 1.0 - hairline * 0.32;

            let h = trowel_a * 0.32
                + trowel_b * 0.20
                + fine_stucco * 0.18
                + (quartz_sand * (0.12 + 0.12 * worn_lime))
                + micro_grit * 0.09
                - worn_lime * 0.08
                - hairline * 0.34;
            Sample {
                albedo: col,
                alpha: 1.0,
                height: h,
                roughness: (0.81 + 0.10 * (1.0 - trowel_a) + 0.06 * worn_lime + 0.04 * quartz_sand)
                    .clamp(0.72, 0.96),
                metallic: 0.0,
                cavity_ao: (0.96 - hairline * 0.30 - (1.0 - fine_stucco) * 0.05).clamp(0.68, 1.0),
            }
        }
        PbrKind::Planks => {
            // Tavolato fotografico di rovere e castagno piallato a mano a 8 corsi: biselli capillari,
            // pori vascolari aperti del legno primaticcio, specchiature midollari sericee, chiodi
            // ribattuti in ferro battuto alle teste delle tavole con alone tannico naturale.
            let courses = 8.0f32;
            let row_f = v * courses;
            let row = row_f.floor() as i32;
            let rv = row_f.fract();

            let stagger = cell_f32(row, 0, 8, 1, 5003);
            let u_shifted = (u + stagger).fract() * 2.0;
            let plank_col = u_shifted.floor() as i32;
            let bu = u_shifted.fract();

            let seam_y = smoothstep(0.002, 0.015, rv.min(1.0 - rv));
            let seam_x = smoothstep(0.001, 0.007, bu.min(1.0 - bu));
            let board_mask = seam_y * seam_x;
            let edge_wear = smoothstep(0.050, 0.004, rv.min(1.0 - rv));

            let board_id = cell_f32(row, plank_col, 8, 2, 5021);
            let hue_id = cell_f32(row + 3, plank_col + 1, 8, 2, 5039);

            let has_knot = if cell_f32(row, plank_col, 8, 2, 5077) > 0.76 {
                1.0
            } else {
                0.0
            };
            let knot_u = 0.22 + 0.56 * cell_f32(row + 1, plank_col, 8, 2, 5051);
            let knot_v = 0.28 + 0.44 * cell_f32(row + 2, plank_col, 8, 2, 5059);
            let dk = Vec2::new((bu - knot_u) * 5.4, (rv - knot_v) * 1.4).length();
            let knot_deflect = has_knot * (-dk * 8.0).exp() * 0.26;

            // Coppia di chiodi forgiati incassati vicino alle teste della tavola (`bu ~ 0.024 / 0.976`).
            let d_nail_a = Vec2::new((bu.min(1.0 - bu) - 0.024) * 32.0, (rv - 0.26) * 4.0).length();
            let d_nail_b = Vec2::new((bu.min(1.0 - bu) - 0.024) * 32.0, (rv - 0.74) * 4.0).length();
            let d_nail = d_nail_a.min(d_nail_b);
            let nail_head = smoothstep(0.18, 0.09, d_nail) * board_mask;
            let tannin_stain = (-d_nail * 3.2).exp() * 0.22 * board_mask;

            let adze_wave = fbm(bu * 0.5, rv + board_id, 4, 10, 2, 5087);
            let long_wave = fbm(bu, rv * 0.18 + board_id, 6, 32, 3, 5099);
            let fine_fibers = fbm(bu, rv + board_id, 16, 320, 3, 5107);
            let vessel_pores = grad_noise(u, v, 32, 480, 5119);
            let medullary_rays = smoothstep(0.77, 0.95, grad_noise(u, v, 112, 36, 5147));

            let heart_u = 0.15 + 0.70 * hue_id;
            let heart_v = (hue_id - 0.5) * 1.2 + 0.5;
            let radial =
                (((bu - heart_u) * 0.95).powi(2) * 0.16 + ((rv - heart_v) * 1.55).powi(2)).sqrt();
            let ring_phase =
                radial * (4.4 + board_id * 3.0) + knot_deflect + (long_wave - 0.5) * 0.55;
            let latewood = smoothstep(0.60, 0.95, (ring_phase * TAU).cos() * 0.5 + 0.5);

            let honey_oak = Vec3::new(0.48, 0.36, 0.23);
            let aged_chestnut = Vec3::new(0.41, 0.29, 0.18);
            let late_umber = Vec3::new(0.33, 0.22, 0.14);

            let base_plank =
                honey_oak.lerp(aged_chestnut, hue_id * 0.74) * (0.92 + 0.15 * board_id);
            let mut wood = base_plank.lerp(late_umber, latewood * 0.28);
            wood *= 0.90 + 0.15 * fine_fibers + 0.06 * medullary_rays + 0.04 * (adze_wave - 0.5);
            let pore_pit = smoothstep(0.27, 0.05, vessel_pores) * (0.42 + 0.58 * latewood);
            wood *= 1.0 - pore_pit * 0.16 - tannin_stain;
            wood = wood.lerp(base_plank * 1.07, edge_wear * 0.20);
            let knot_core = has_knot * smoothstep(0.085, 0.015, dk);
            wood = wood.lerp(Vec3::new(0.22, 0.14, 0.09), knot_core * 0.66);
            wood = wood.lerp(Vec3::new(0.24, 0.23, 0.23), nail_head * 0.88);

            let crevice_col = Vec3::new(0.22, 0.15, 0.09);
            let col = crevice_col.lerp(wood, board_mask);
            let h = 0.22
                + board_mask
                    * (0.42 + 0.16 * fine_fibers + 0.10 * (1.0 - latewood) + 0.07 * adze_wave
                        - 0.14 * pore_pit
                        + 0.05 * long_wave
                        - 0.08 * nail_head);
            Sample {
                albedo: col,
                alpha: 1.0,
                height: h,
                roughness: ((1.0 - board_mask) * 0.92
                    + board_mask
                        * (0.56 + 0.18 * latewood + 0.12 * pore_pit
                            - 0.08 * medullary_rays
                            - 0.16 * nail_head))
                    .clamp(0.36, 0.94),
                metallic: nail_head * 0.72,
                cavity_ao: (0.54 + 0.46 * board_mask - pore_pit * 0.12 - nail_head * 0.18)
                    .clamp(0.42, 1.0),
            }
        }
        PbrKind::Stone => {
            // Muratura storica fotografica in pietra calcarea e arenaria spaccata a corsi irregolari:
            // bugnato rustico centrale con bordi rifiniti a scalpello, stratificazioni sedimentarie,
            // patine ferrose, micro-licheni crostosi e malta sabbiosa profonda con inerte visibile.
            const COURSE_EDGES: [f32; 9] = [0.0, 0.11, 0.26, 0.38, 0.55, 0.67, 0.81, 0.90, 1.0];
            let wy = (v + (fbm(u, v, 10, 10, 2, 6007) - 0.5) * 0.011).fract();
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
            let wx = (u + stagger + (fbm(u, v, 14, 14, 2, 6043) - 0.5) * 0.015).fract();
            let bx_f = wx * blocks_in_row as f32;
            let col_idx = bx_f.floor() as i32;
            let bu = bx_f.fract();

            let edge_chip = (fbm(u, v, 72, 72, 3, 6053) - 0.5) * 0.045;
            let dist_y = (rv.min(1.0 - rv) * h_course * 7.5 + edge_chip * 0.45).max(0.0);
            let dist_x =
                (bu.min(1.0 - bu) * (5.0 / blocks_in_row as f32) + edge_chip * 0.45).max(0.0);
            let joint_h = smoothstep(0.010, 0.040, dist_y);
            let joint_v = smoothstep(0.008, 0.036, dist_x);
            let block_mask = joint_h * joint_v;
            let arris = smoothstep(0.016, 0.21, dist_y.min(dist_x)).powf(0.46);

            let bid = cell_f32(col_idx, row as i32, blocks_in_row, 8, 6067);
            let bid2 = cell_f32(col_idx + 5, row as i32 + 2, blocks_in_row, 8, 6079);
            let tilt = (bu - 0.5) * (bid - 0.5) * 0.17 + (rv - 0.5) * (bid2 - 0.5) * 0.17;

            let cleavage = ridged_fbm(u + bid * 0.3, v + bid2 * 0.3, 20, 20, 4, 6089);
            let strata = fbm(u * 0.5, v + bid, 8, 56, 3, 6101);
            let mineral_grain = grad_noise(u, v, 320, 320, 6113);
            let weather_streak = fbm(u, v * 0.4, 24, 6, 3, 6131);
            let lichen_sage = smoothstep(0.76, 0.93, fbm(u, v, 32, 32, 3, 6143));

            let pale_limestone = Vec3::new(0.58, 0.55, 0.49);
            let warm_sandstone = Vec3::new(0.56, 0.49, 0.39);
            let cool_dolomite = Vec3::new(0.46, 0.47, 0.46);

            let base = if bid < 0.42 {
                pale_limestone.lerp(warm_sandstone, bid2)
            } else {
                warm_sandstone.lerp(cool_dolomite, bid2 * 0.86)
            } * (0.89 + 0.20 * bid);

            let mut block_col = base
                * (0.84 + 0.20 * cleavage + 0.09 * strata)
                * (0.91 + 0.17 * mineral_grain)
                * (0.93 + 0.12 * weather_streak);
            let chipped_edge = smoothstep(0.11, 0.02, dist_y.min(dist_x)) * block_mask;
            block_col = block_col.lerp(base * 1.11, chipped_edge * 0.26);
            block_col = block_col.lerp(Vec3::new(0.50, 0.52, 0.42), lichen_sage * 0.30);

            let mortar_agg = smoothstep(0.72, 0.94, grad_noise(u, v, 192, 192, 6151));
            let mortar =
                Vec3::new(0.38, 0.36, 0.32) * (0.80 + 0.28 * mineral_grain + 0.16 * mortar_agg);

            let col = mortar.lerp(block_col, block_mask);
            let h = block_mask
                * (0.33
                    + 0.36 * arris
                    + tilt
                    + 0.19 * cleavage
                    + 0.08 * strata
                    + 0.06 * mineral_grain)
                + (1.0 - block_mask) * (0.09 * mineral_grain + 0.06 * mortar_agg);
            Sample {
                albedo: col,
                alpha: 1.0,
                height: h,
                roughness: ((1.0 - block_mask) * 0.94
                    + block_mask * (0.72 + 0.15 * (1.0 - cleavage) + 0.06 * mineral_grain))
                    .clamp(0.56, 0.96),
                metallic: 0.0,
                cavity_ao: (0.44 + 0.56 * block_mask * (0.80 + 0.20 * arris)).clamp(0.36, 1.0),
            }
        }
        PbrKind::Tiles => {
            // Coppi storici in cotto fatto a mano (10 file × 6 corsi): chamotte sabbiosa nell'argilla,
            // sfumature di cottura a legna, muschio/lichene sul labbro inferiore d'imbocco e ombre profonde.
            let cols = 10.0f32;
            let rows = 6.0f32;
            let cu_f = u * cols;
            let col_i = cu_f.floor() as i32;
            let cu = cu_f.fract();
            let rv_f = v * rows + (fbm(u, v, 16, 16, 2, 7001) - 0.5) * 0.042;
            let row_i = rv_f.floor() as i32;
            let rv = rv_f.fract();

            let cap_mask = smoothstep(0.11, 0.21, cu) * smoothstep(0.89, 0.79, cu);
            let cap_u = ((cu - 0.16) / 0.68).clamp(0.0, 1.0);
            let cap_arch = (cap_u * PI).sin().powf(0.66);
            let pan_trough = 1.0 - (((cu + 0.5).fract() - 0.5).abs() * 2.0).powf(1.4) * 0.36;
            let lip_step = smoothstep(0.015, 0.098, rv);

            let tid = cell_f32(col_i, row_i, 10, 6, 7013);
            let tid_pan = cell_f32(col_i + 3, row_i, 10, 6, 7019);
            let clay_body = fbm(u, v, 24, 24, 4, 7027);
            let hand_striation = fbm(u * 2.0, v * 0.35 + tid, 48, 12, 2, 7039);
            let ceramic_grit = grad_noise(u, v, 320, 320, 7043);
            let soot_wash = fbm(u, v * 0.5, 12, 8, 3, 7057);
            let lichen = smoothstep(0.72, 0.91, fbm(u, v, 32, 32, 3, 7079))
                * (0.55 + 0.45 * (1.0 - lip_step));

            let sienna_fired = Vec3::new(0.58, 0.31, 0.19);
            let weathered_ochre = Vec3::new(0.64, 0.40, 0.24);
            let dark_kiln = Vec3::new(0.44, 0.23, 0.15);

            let pick_clay = |k: f32| -> Vec3 {
                if k < 0.45 {
                    dark_kiln.lerp(sienna_fired, k / 0.45)
                } else {
                    sienna_fired.lerp(weathered_ochre, (k - 0.45) / 0.55)
                }
            };
            let mut tile_col = pick_clay(tid_pan).lerp(pick_clay(tid), cap_mask);
            tile_col *=
                0.86 + 0.20 * clay_body + 0.06 * hand_striation + 0.09 * (ceramic_grit - 0.5);
            let valley_shade = 0.70 + 0.30 * (cap_mask * cap_arch);
            tile_col *= valley_shade * (0.78 + 0.22 * lip_step) * (0.90 + 0.16 * soot_wash);
            tile_col = tile_col.lerp(Vec3::new(0.46, 0.49, 0.32), lichen * 0.42);

            let profile_h = pan_trough * 0.22 + cap_mask * (0.28 + 0.40 * cap_arch);
            let h = profile_h * (0.80 + 0.20 * lip_step)
                + lip_step * 0.15
                + hand_striation * 0.04
                + ceramic_grit * 0.06;
            Sample {
                albedo: tile_col,
                alpha: 1.0,
                height: h,
                roughness: (0.68 + 0.15 * (1.0 - cap_mask) + 0.09 * ceramic_grit + 0.08 * lichen)
                    .clamp(0.56, 0.95),
                metallic: 0.0,
                cavity_ao: (0.46 + 0.36 * cap_mask * cap_arch + 0.18 * lip_step).clamp(0.38, 1.0),
            }
        }
        PbrKind::Slate => {
            // Scandole d'ardesia metamorfica spaccata a mano: gradini laminari di sfaldatura su ogni
            // lastra, bordi inferiori scheggiati, riflesso sericeo micaceo e lieve viraggio ferroso.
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
            let sid2 = cell_f32(col_i + 2, row_i + 3, 6, 8, 8017);
            let jagged = (fbm(u, v, 56, 56, 3, 8039) - 0.5) * 0.062;
            let overlap = smoothstep(0.010, 0.060, (rv + jagged).max(0.0));
            let side_gap = smoothstep(0.005, 0.024, cu.min(1.0 - cu));
            let foliation_raw = fbm(u * 0.5, v * 2.0 + sid, 32, 64, 4, 8069);
            // Terrazze laminari discrete tipiche della sfaldatura dell'ardesia naturale!
            let laminar_steps = (foliation_raw * 4.5).floor() / 4.5 * 0.45 + foliation_raw * 0.55;
            let micro_mica = grad_noise(u, v, 320, 320, 8087);

            let deep_slate = Vec3::new(0.22, 0.24, 0.27);
            let plum_slate = Vec3::new(0.28, 0.27, 0.29);
            let weathered_slate = Vec3::new(0.35, 0.37, 0.40);
            let base_s = deep_slate.lerp(plum_slate, sid2 * 0.45).lerp(
                weathered_slate,
                (sid * 0.48 + laminar_steps * 0.52).clamp(0.0, 1.0),
            );
            let mut col = base_s * (0.91 + 0.16 * micro_mica);
            let chipped_lip = smoothstep(0.09, 0.015, (rv + jagged).max(0.0)) * overlap;
            col = col.lerp(weathered_slate * 1.14, chipped_lip * 0.28);
            let mask = overlap * side_gap;
            col *= 0.58 + 0.42 * mask;

            let h = mask * (0.40 + 0.26 * (1.0 - rv) + 0.26 * laminar_steps + 0.08 * micro_mica);
            Sample {
                albedo: col,
                alpha: 1.0,
                height: h,
                roughness: (0.42 + 0.24 * laminar_steps + 0.26 * (1.0 - mask)).clamp(0.34, 0.92),
                metallic: 0.04,
                cavity_ao: (0.46 + 0.54 * mask).clamp(0.38, 1.0),
            }
        }
        PbrKind::Thatch => {
            // Paglia di segale e canna palustre battuta a fasci: steli tubolari cavi con nodi,
            // ombre profonde tra i fasci sovrapposti e ossidazione argentea dello strato esterno.
            let warp = (fbm(u, v * 0.4, 14, 6, 3, 9001) - 0.5) * 0.036;
            let stalks_fine = ridged_fbm(u + warp, v * 0.18, 224, 12, 3, 9029);
            let stalks_med = ridged_fbm(u - warp * 0.6 + 0.17, v * 0.24, 112, 10, 3, 9059);
            let culm_nodes = smoothstep(0.88, 0.97, grad_noise(u + warp, v, 96, 48, 9067));
            let course_step = 0.72 + 0.28 * smoothstep(0.0, 0.24, (v * 5.0).fract());
            let weather_patch = fbm(u, v, 8, 6, 4, 9091);
            let straw = (stalks_fine * 0.60 + stalks_med * 0.40).clamp(0.0, 1.0);

            let fresh_straw = Vec3::new(0.59, 0.48, 0.29);
            let silver_reed = Vec3::new(0.42, 0.38, 0.28);
            let stalk_cavity = Vec3::new(0.18, 0.14, 0.09);

            let base_reed = silver_reed
                .lerp(fresh_straw, weather_patch)
                .lerp(Vec3::new(0.34, 0.26, 0.16), culm_nodes * 0.45);
            let col = stalk_cavity.lerp(base_reed, (0.24 + 0.76 * straw) * course_step);

            let h = straw * 0.62 + culm_nodes * 0.08 + weather_patch * 0.16 + course_step * 0.18;
            Sample {
                albedo: col,
                alpha: 1.0,
                height: h,
                roughness: (0.80 + 0.14 * (1.0 - straw)).clamp(0.68, 0.96),
                metallic: 0.0,
                cavity_ao: (0.42 + 0.58 * straw * course_step).clamp(0.34, 1.0),
            }
        }
        PbrKind::Cloth => {
            // Tela storica fitta in lino/canapa per tende, bancarelle e vele: tramatura fine ad
            // alta densità (~340 fili/tile, senza quadrettatura grossolana a canestro), morbide
            // fiammature organiche dei filati e pieghe naturali da tensione del telo.
            let threads = 340.0f32;
            let wu = (u * threads * TAU).cos() * 0.5 + 0.5;
            let wv = (v * threads * TAU).cos() * 0.5 + 0.5;
            let checker =
                ((u * threads).floor() as i32 + (v * threads).floor() as i32).rem_euclid(2);
            let weave = if checker == 0 {
                wu * 0.68 + wv * 0.32
            } else {
                wv * 0.68 + wu * 0.32
            };
            let slub_u = fbm(u * 0.25, v, 10, 144, 3, 10007);
            let slub_v = fbm(u, v * 0.25, 144, 10, 3, 10037);
            let soft_drape = fbm(u, v, 5, 5, 4, 10061);
            let tension_fold = (u * TAU * 2.0 + (soft_drape - 0.5) * 0.8).sin() * 0.5 + 0.5;

            let raw_linen = Vec3::new(0.86, 0.83, 0.77);
            let warm_flax = Vec3::new(0.77, 0.73, 0.66);
            let yarn = (slub_u + slub_v) * 0.5;
            let col = warm_flax.lerp(raw_linen, yarn * 0.75 + tension_fold * 0.25)
                * (0.91 + 0.10 * weave)
                * (0.93 + 0.11 * soft_drape);

            let h = weave * 0.26 + yarn * 0.24 + soft_drape * 0.32 + tension_fold * 0.18;
            Sample {
                albedo: col,
                alpha: 1.0,
                height: h,
                roughness: (0.86 + 0.08 * (1.0 - weave)).clamp(0.78, 0.96),
                metallic: 0.0,
                cavity_ao: (0.84 + 0.16 * weave).clamp(0.72, 1.0),
            }
        }
        PbrKind::Iron => {
            // Ferro battuto e acciaio forgiato a caldo: sfaccettature di martellatura sull'incudine,
            // micro-graffi incrociati di limatura, scaglie di calamina e patina d'ossido oleato.
            let hammer_facets = fbm(u, v, 14, 14, 3, 11003);
            let file_marks_a = fbm(u, v * 0.12, 160, 16, 3, 11027);
            let file_marks_b = fbm(u * 0.25 + v * 0.15, v * 0.25 - u * 0.15, 192, 24, 2, 11039);
            let file_marks = file_marks_a * 0.68 + file_marks_b * 0.32;
            let micro_grain = grad_noise(u, v, 320, 320, 11047);
            let scale_pits = smoothstep(0.73, 0.94, grad_noise(u, v, 176, 176, 11057));
            let oxide_patina = smoothstep(0.62, 0.86, fbm(u, v, 10, 10, 4, 11087));

            let wrought_steel =
                Vec3::new(0.81, 0.83, 0.86) * (0.86 + 0.18 * file_marks + 0.07 * micro_grain);
            let dark_oxide = Vec3::new(0.56, 0.38, 0.26);
            let col =
                wrought_steel.lerp(dark_oxide, oxide_patina * 0.44) * (1.0 - scale_pits * 0.24);

            let h = hammer_facets * 0.44 + file_marks * 0.26 + micro_grain * 0.12
                - scale_pits * 0.30
                + oxide_patina * 0.08;
            Sample {
                albedo: col,
                alpha: 1.0,
                height: h,
                roughness: (0.32
                    + 0.20 * (1.0 - file_marks)
                    + 0.36 * oxide_patina
                    + 0.18 * scale_pits)
                    .clamp(0.24, 0.90),
                metallic: (0.92 - 0.58 * oxide_patina - 0.22 * scale_pits).clamp(0.20, 0.96),
                cavity_ao: (0.92 - scale_pits * 0.36).clamp(0.54, 1.0),
            }
        }
        PbrKind::Pebbles => {
            // Greto fluviale fotografico: ciottoli levigati dall'acqua con venature di quarzo,
            // graniglia intermedia e limo umido lucido negli interstizi.
            let wu = u + (fbm(u, v, 12, 12, 2, 12001) - 0.5) * 0.018;
            let wv = v + (fbm(u, v, 12, 12, 2, 12003) - 0.5) * 0.018;
            let big = voronoi(wu, wv, 14, 14, 0.84, 12007);
            let med = voronoi(wu + 0.19, wv + 0.33, 26, 26, 0.86, 12041);
            let fine_gravel = grad_noise(u, v, 224, 224, 12073);
            let mineral_speck = grad_noise(u, v, 384, 384, 12097);

            let big_h = smoothstep(0.03, 0.32, big.border).powf(0.50)
                * if big.id2 > 0.22 { 1.0 } else { 0.0 };
            let med_h = smoothstep(0.025, 0.30, med.border).powf(0.50) * 0.68;

            let wet_silt =
                Vec3::new(0.26, 0.23, 0.19) * (0.78 + 0.30 * fine_gravel + 0.12 * mineral_speck);
            let pick_pebble = |k: f32, k2: f32, loc: Vec2| -> Vec3 {
                let a = if k < 0.28 {
                    Vec3::new(0.57, 0.53, 0.48)
                } else if k < 0.56 {
                    Vec3::new(0.36, 0.39, 0.42)
                } else if k < 0.82 {
                    Vec3::new(0.53, 0.44, 0.34)
                } else {
                    Vec3::new(0.69, 0.66, 0.62)
                };
                // Venatura minerale naturale che attraversa alcuni ciottoli di fiume.
                let band_pos = (loc.x * (k - 0.5) * 9.0 + loc.y * (k2 - 0.5) * 9.0).abs();
                let quartz_band = if k2 > 0.62 {
                    (-((band_pos - 0.35) * 10.0).powi(2)).exp()
                } else {
                    0.0
                };
                (a * (0.86 + 0.24 * k2)).lerp(Vec3::new(0.78, 0.76, 0.72), quartz_band * 0.45)
            };

            let (h_stone, tilt, stone_col) = if big_h >= med_h {
                let t = big.local.x * (big.id1 - 0.5) * 0.18 + big.local.y * (big.id3 - 0.5) * 0.18;
                (
                    big_h,
                    t,
                    pick_pebble(big.id1, big.id3, big.local) * (0.89 + 0.19 * mineral_speck),
                )
            } else {
                let t = med.local.x * (med.id1 - 0.5) * 0.18 + med.local.y * (med.id3 - 0.5) * 0.18;
                (
                    med_h,
                    t,
                    pick_pebble(med.id1, med.id2, med.local) * (0.87 + 0.19 * mineral_speck),
                )
            };
            let mask = smoothstep(0.05, 0.20, h_stone);
            let col = wet_silt.lerp(stone_col, mask);
            Sample {
                albedo: col,
                alpha: 1.0,
                height: mask * (h_stone * 0.78 + tilt) + fine_gravel * 0.15 + mineral_speck * 0.07,
                roughness: ((1.0 - mask) * 0.58 + mask * (0.38 + 0.28 * (1.0 - h_stone)))
                    .clamp(0.32, 0.88),
                metallic: 0.0,
                cavity_ao: (0.42 + 0.58 * mask * (0.72 + 0.28 * h_stone)).clamp(0.34, 1.0),
            }
        }
        PbrKind::FirBark => {
            // Corteccia fotografica di abete rosso maturo: placche suberose stratificate a scaglie
            // terrazzate, floema cannella-rossastro nelle fessure fresche e rosette di lichene.
            let warp_u = (fbm(u, v, 8, 8, 3, 13001) - 0.5) * 0.048;
            let hit = voronoi(u + warp_u, v, 16, 6, 0.76, 13033);
            let rag = (fbm(u, v, 56, 28, 3, 13049) - 0.5) * 0.068;
            let plate = smoothstep(0.022, 0.165, (hit.border + rag).max(0.0));
            let fibers = ridged_fbm(u, v, 112, 16, 3, 13063);
            let flake_raw = fbm(u, v, 32, 32, 4, 13081);
            // Terrazzamento a scaglie sfogliate tipico della corteccia delle conifere!
            let flake_steps = (flake_raw * 4.0).floor() / 4.0 * 0.50 + flake_raw * 0.50;
            let lichen = smoothstep(0.73, 0.90, fbm(u, v, 22, 22, 3, 13099)) * plate;

            let deep_fissure = Vec3::new(0.14, 0.08, 0.06);
            let cinnamon_phloem = Vec3::new(0.34, 0.18, 0.11);
            let fissure = deep_fissure
                .lerp(cinnamon_phloem, smoothstep(0.0, 0.04, hit.border + rag))
                * (0.82 + 0.34 * fibers);
            let bark_warm = Vec3::new(0.35, 0.24, 0.18);
            let bark_ash = Vec3::new(0.42, 0.37, 0.33);
            let plate_col = bark_warm
                .lerp(bark_ash, hit.id1 * 0.52 + flake_steps * 0.48)
                .lerp(Vec3::new(0.45, 0.50, 0.37), lichen * 0.44)
                * (0.82 + 0.24 * flake_steps + 0.10 * fibers);

            let col = fissure.lerp(plate_col, plate);
            let h = plate * (0.42 + 0.30 * flake_steps + 0.14 * fibers + 0.14 * hit.id2)
                + (1.0 - plate) * 0.08 * fibers;
            Sample {
                albedo: col,
                alpha: 1.0,
                height: h,
                roughness: (0.84 + 0.11 * (1.0 - plate)).clamp(0.74, 0.96),
                metallic: 0.0,
                cavity_ao: (0.34 + 0.66 * plate).clamp(0.28, 1.0),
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
            // Doppio verticillo botanico di aghi fini di abete/peccio:
            // 0 = pettine laterale disteso, 1 = fila dorsale a V sopra il rametto legnoso!
            let pitch = 0.0125 / density;
            for rank in 0..2 {
                let rank_scale = if rank == 0 { 1.0 } else { 0.56 };
                let cur_max_w = max_w * rank_scale;
                if aw > cur_max_w * 1.08 {
                    continue;
                }
                let curve = (if rank == 0 { 0.78 } else { 1.15 }) * aw + 0.95 * aw * aw;
                let base_along = along - curve;
                if base_along < -0.010 || base_along > len * 1.01 {
                    continue;
                }
                let cur_pitch = pitch * if rank == 0 { 1.0 } else { 1.38 };
                let side_off = if across > 0.0 { 0.37 } else { 0.0 } + rank as f32 * 0.53;
                let idx_f = base_along / cur_pitch + seed * 0.41 + side_off;
                let cell = idx_f.round();
                let j1 = ((cell * 12.9898 + seed * 78.233 + rank as f32 * 17.1).sin() * 43_758.547)
                    .fract()
                    .abs();
                let j2 = ((cell * 39.3467 + seed * 19.173 + rank as f32 * 31.7).cos() * 29_143.312)
                    .fract()
                    .abs();
                let this_len = cur_max_w * (0.76 + 0.36 * j1);
                if aw > this_len {
                    continue;
                }
                let tip_t = (aw / this_len).clamp(0.0, 1.0);
                let dist_to_needle =
                    ((idx_f - cell + (j2 - 0.5) * 0.22 * tip_t).abs() * cur_pitch) * 0.78;
                let needle_half_w = 0.0044 * (1.0 - tip_t.powi(2) * 0.65);
                if dist_to_needle <= needle_half_w {
                    let edge = ((needle_half_w - dist_to_needle) / 0.0018).clamp(0.0, 1.0);
                    let ridge = 1.0 - (dist_to_needle / needle_half_w).powi(2);
                    let deep = Vec3::new(0.065, 0.145, 0.055);
                    let mid = Vec3::new(0.115, 0.235, 0.088);
                    let bud = Vec3::new(0.185, 0.330, 0.125);
                    let mut c = deep.lerp(mid, (s * 0.55 + tip_t * 0.45).clamp(0.0, 1.0));
                    c = c.lerp(bud, smoothstep(0.74, 1.0, s) * 0.42 + tip_t * 0.12);
                    // Sottile striscia cerosa stomatica tipica degli aghi d'abete bianco/rosso.
                    let wax =
                        (-((dist_to_needle / needle_half_w - 0.30).abs() * 5.8)).exp() * 0.055;
                    c += Vec3::new(wax * 0.85, wax * 0.95, wax);
                    c *= 0.76 + 0.28 * ridge + 0.12 * j1 + rank as f32 * 0.06;
                    let base_h = if rank == 0 { 0.30 } else { 0.62 };
                    let h = base_h + 0.34 * ridge + 0.08 * j2 - 0.05 * tip_t;
                    if h > best_h + 0.012 || best_a < 0.15 {
                        best_a = best_a.max(edge);
                        best_h = h;
                        best_col = c;
                        best_rough = 0.56 + 0.16 * (1.0 - ridge);
                    }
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
    let mut enc = JpegEncoder::new_with_quality(&mut writer, 97);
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
                PbrKind::Cliff => 10.4,
                PbrKind::Cobble | PbrKind::Stone | PbrKind::Tiles => 8.4,
                PbrKind::FirBark | PbrKind::Pebbles => 7.2,
                PbrKind::Planks | PbrKind::Slate | PbrKind::Thatch => 5.8,
                PbrKind::Grass | PbrKind::FirTwig => 5.4,
                PbrKind::Sand | PbrKind::Iron => 3.8,
                PbrKind::Plaster => 3.1,
                PbrKind::Cloth => 2.2,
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

                    // Occlusione ambientale d'orizzonte multi-raggio (`r = 1, 5, 14 px`) per fughe e
                    // cavità realmente tridimensionali + lucidatura speculare delle micro-creste!
                    let s = &samples[y * n + x];
                    let hc = s.height;
                    let lap1 = (h(xm, y) + h(xp, y) + h(x, ym) + h(x, yp)) * 0.25 - hc;
                    let mut occ_mid = 0.0f32;
                    let mut occ_wide = 0.0f32;
                    for &(dx, dy) in &[
                        (1i32, 0i32),
                        (-1, 0),
                        (0, 1),
                        (0, -1),
                        (1, 1),
                        (-1, 1),
                        (1, -1),
                        (-1, -1),
                    ] {
                        let x5 = (x as i32 + dx * 5).rem_euclid(n as i32) as usize;
                        let y5 = (y as i32 + dy * 5).rem_euclid(n as i32) as usize;
                        let x14 = (x as i32 + dx * 14).rem_euclid(n as i32) as usize;
                        let y14 = (y as i32 + dy * 14).rem_euclid(n as i32) as usize;
                        occ_mid += (h(x5, y5) - hc).max(0.0);
                        occ_wide += (h(x14, y14) - hc).max(0.0);
                    }
                    let horizon_ao = (occ_mid * 0.14 + occ_wide * 0.08).min(0.42);
                    let ao = (s.cavity_ao - lap1 * 1.6 - horizon_ao).clamp(0.20, 1.0);
                    let ridge_polish = (-lap1).max(0.0) * 0.22;
                    let rough = (s.roughness - ridge_polish + horizon_ao * 0.10).clamp(0.05, 1.0);
                    arm_img.put_pixel(
                        x as u32,
                        y as u32,
                        Rgba([
                            (ao * 255.0) as u8,
                            (rough * 255.0) as u8,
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
