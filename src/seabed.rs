//! Fondale del mare dell'isola (ADR 0067): scende dolce vicino a riva e poi fino a 30 m d'acqua a
//! circa 200 m dalla costa, con dune e gradoni di roccia. Fuori dalla griglia del terreno (300 m) un
//! anello a maglia larga continua lo stesso fondale fino al confine del mare, dove un muro invisibile
//! ferma chi nuota.
//!
//! Prima il fondale era piatto a 2,5 m sotto il pelo dell'acqua, la mappa finiva a pochi metri dalla
//! costa e oltre si nuotava all'infinito; davanti alle scogliere un muro invisibile chiudeva il mare
//! (segnalazioni 2026-11-28_20-23-58, 20-24-56).

use one_engine::mesh::{Indices, PrimitiveTopology};
use one_engine::physics::prelude::*;
use one_engine::prelude::*;

/// Fondale sotto la riva (m): fin qui arrivava il vecchio mare.
pub const SHELF: f32 = -3.5;
/// Quota del fondale al largo (m): 30 m d'acqua sotto il mare (-1 m).
pub const DEEP: f32 = -31.0;
/// Distanza dalla costa (m) a cui il fondale è al massimo e il mare finisce.
pub const SEA_LIMIT_D: f32 = 200.0;
/// Metà lato (m) dell'anello di fondale fuori dalla griglia, e suo passo.
const RING_HALF: f32 = 400.0;
const RING_STEP: f32 = 5.0;
/// Quota dei vertici dell'anello coperti dal terreno vero (sotto tutto, non si vede né si tocca).
const HIDDEN: f32 = -60.0;

fn smooth(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Distanza (m) dalla costa dell'isola, positiva in mare.
pub fn coast_distance(x: f32, z: f32) -> f32 {
    (x * x + z * z).sqrt() - crate::terrain::island_radius(z.atan2(x))
}

/// Quota del fondale senza dune e rocce, a `d` metri dalla costa: piatto sotto la riva, un pendio
/// dolce nei primi 30 m, poi la discesa verso il largo.
pub fn base_depth(d: f32) -> f32 {
    SHELF - 2.5 * smooth(0.0, 30.0, d) - (SHELF - 2.5 - DEEP) * smooth(25.0, SEA_LIMIT_D, d)
}

/// Quota (m) del fondale dell'isola in (x, z), per il mare fuori dalla costa.
pub fn island_seabed(x: f32, z: f32) -> f32 {
    let d = coast_distance(x, z);
    let noise = crate::terrain::noise2;
    // Dune larghe (onde lunghe 25 m): niente scalini fra la griglia fine e l'anello a 5 m.
    let dunes = (noise(x * 0.04 + 3.0, z * 0.04 - 7.0) - 0.5) * 1.6 * smooth(8.0, 40.0, d);
    // Gradoni di roccia al largo: il fondale scende a terrazze, non come un piano.
    let terrace = noise(x * 0.015 + 21.0, z * 0.015 + 4.0) * 4.0;
    let ledge = ((terrace.floor() + smooth(0.75, 1.0, terrace.fract())) / 4.0 - 0.5)
        * 2.4
        * smooth(40.0, 90.0, d);
    base_depth(d) + dunes + ledge
}

/// Il punto è oltre il confine del mare (il muro invisibile)?
pub fn beyond_limit(x: f32, z: f32) -> bool {
    coast_distance(x, z) > SEA_LIMIT_D
}

/// Vertici dell'anello (lato e coordinata del vertice `i`).
fn ring_n() -> usize {
    (2.0 * RING_HALF / RING_STEP) as usize + 1
}

fn ring_w(i: usize) -> f32 {
    -RING_HALF + i as f32 * RING_STEP
}

/// Il vertice cade dentro la griglia del terreno (bordo escluso)?
fn inside_grid(x: f32, z: f32) -> bool {
    let h = crate::terrain::size() / 2.0;
    x.abs() < h - 1e-3 && z.abs() < h - 1e-3
}

/// Quote dei vertici dell'anello: il fondale, sotto il terreno vero dove c'è la griglia.
fn ring_heights() -> Vec<f32> {
    let n = ring_n();
    crate::par::collect(n * n, |i| {
        let (x, z) = (ring_w(i % n), ring_w(i / n));
        if inside_grid(x, z) {
            HIDDEN
        } else {
            island_seabed(x, z)
        }
    })
}

/// Mesh dell'anello di fondale: solo i triangoli fuori dalla griglia del terreno.
pub fn ring_mesh() -> Mesh {
    let n = ring_n();
    let h = ring_heights();
    let pos: Vec<[f32; 3]> = (0..n * n)
        .map(|i| [ring_w(i % n), h[i], ring_w(i / n)])
        .collect();
    let uv: Vec<[f32; 2]> = (0..n * n)
        .map(|i| {
            [
                (i % n) as f32 / (n - 1) as f32,
                (i / n) as f32 / (n - 1) as f32,
            ]
        })
        .collect();
    let mut idx = Vec::new();
    for z in 0..n - 1 {
        for x in 0..n - 1 {
            let (cx, cz) = (ring_w(x) + RING_STEP / 2.0, ring_w(z) + RING_STEP / 2.0);
            if inside_grid(cx, cz) {
                continue;
            }
            let i = (z * n + x) as u32;
            let (r, d) = (i + 1, i + n as u32);
            idx.extend([i, d, r, r, d, d + 1]);
        }
    }
    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        one_engine::asset::RenderAssetUsages::default(),
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, pos);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uv);
    mesh.insert_indices(Indices::U32(idx));
    mesh.compute_smooth_normals();
    mesh.with_generated_tangents().unwrap_or_else(|_| {
        let mut m = Mesh::new(
            PrimitiveTopology::TriangleList,
            one_engine::asset::RenderAssetUsages::default(),
        );
        m.insert_attribute(Mesh::ATTRIBUTE_POSITION, Vec::<[f32; 3]>::new());
        m
    })
}

/// Lato (m) dell'anello e quante piastrelle di sabbia ci stanno.
pub fn ring_uv_repeat(tile: f32) -> Vec2 {
    Vec2::splat(2.0 * RING_HALF / tile)
}

/// Collisione dell'anello: lo stesso fondale (dentro la griglia sta sotto il terreno vero).
pub fn ring_collider() -> Collider {
    let n = ring_n();
    let h = ring_heights();
    let heights: Vec<Vec<f32>> = (0..n)
        .map(|x| (0..n).map(|z| h[z * n + x]).collect())
        .collect();
    Collider::heightfield(heights, Vec3::new(2.0 * RING_HALF, 1.0, 2.0 * RING_HALF))
}

/// Muro invisibile al confine del mare: un heightfield alto sopra il pelo dell'acqua oltre il
/// confine, molto sotto il fondale altrove.
pub fn limit_wall() -> Collider {
    let n = ring_n();
    let heights: Vec<Vec<f32>> = (0..n)
        .map(|x| {
            (0..n)
                .map(|z| {
                    if beyond_limit(ring_w(x), ring_w(z)) {
                        12.0
                    } else {
                        -90.0
                    }
                })
                .collect()
        })
        .collect();
    Collider::heightfield(heights, Vec3::new(2.0 * RING_HALF, 1.0, 2.0 * RING_HALF))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_seabed_goes_down_gently_then_to_thirty_metres() {
        // Sotto la riva come prima, poi sempre più giù, fino a 30 m d'acqua al confine.
        assert!((base_depth(0.0) - SHELF).abs() < 1e-4);
        let mut last = base_depth(0.0);
        for d in 1..=220 {
            let y = base_depth(d as f32);
            assert!(y <= last + 1e-5, "risale a {d} m: {y} > {last}");
            last = y;
        }
        assert!((base_depth(SEA_LIMIT_D) - DEEP).abs() < 1e-3);
        // I primi 30 m sono un pendio dolce: al massimo 4 m più giù della riva.
        assert!(base_depth(30.0) > SHELF - 4.0);
        // A metà strada si nuota già sopra 10 m d'acqua.
        assert!(base_depth(100.0) < -11.0);
    }

    #[test]
    fn dunes_and_ledges_stay_close_to_the_slope() {
        crate::region::set(crate::region::Region::Isola);
        for k in 0..400 {
            let a = k as f32 * 0.37;
            let r = 150.0 + (k % 40) as f32 * 5.0;
            let (x, z) = (a.cos() * r, a.sin() * r);
            let d = coast_distance(x, z);
            let y = island_seabed(x, z);
            assert!(
                (y - base_depth(d)).abs() <= 2.6,
                "{x},{z}: {y} vs {}",
                base_depth(d)
            );
            assert!(y < crate::terrain::SEA_LEVEL - 2.0 || d < 5.0);
        }
    }

    #[test]
    fn the_wall_stands_only_past_the_limit() {
        assert!(!beyond_limit(0.0, 0.0));
        assert!(beyond_limit(399.0, 399.0));
        // Ogni spiaggia ha almeno 100 m di mare libero davanti (segnalazione 2026-11-28_20-23-58).
        for k in 0..360 {
            let a = (k as f32).to_radians();
            let r = crate::terrain::island_radius(a) + 100.0;
            assert!(!beyond_limit(a.cos() * r, a.sin() * r));
        }
    }
}
