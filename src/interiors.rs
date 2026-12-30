//! Interni degli edifici (ADR 0019): piani, scale e arredi costruiti con lo stesso `B` degli esterni.
//!
//! Le coordinate sono locali all'edificio. Ogni stanza è un rettangolo con la quota del pavimento; i mobili
//! grandi hanno un collider, i piccoli no. I letti sono registrati: gli abitanti ci dormono di notte.

use crate::buildings::{B, Col, Interior};
use crate::containers::{ContainerKind, ContainerSpot};
use one_engine::prelude::*;

const WOOD: Col = [0.42, 0.28, 0.16, 1.0];
const WOOD_DARK: Col = [0.28, 0.19, 0.11, 1.0];
const LINEN: Col = [0.82, 0.78, 0.68, 1.0];
const BLANKET: [Col; 4] = [
    [0.55, 0.16, 0.14, 1.0],
    [0.2, 0.32, 0.55, 1.0],
    [0.3, 0.45, 0.25, 1.0],
    [0.55, 0.42, 0.2, 1.0],
];
const STONE_FIRE: Col = [0.74, 0.72, 0.68, 1.0];
const IRON: Col = [0.24, 0.24, 0.26, 1.0];
const STRAW: Col = [0.85, 0.7, 0.3, 1.0];

/// Alzata massima dei gradini (m) e pedata.
pub const MAX_RISE: f32 = 0.28;
const RUN: f32 = 0.27;
/// Larghezza delle rampe.
const STAIR_WIDTH: f32 = 1.05;
/// Corsia libera (m) ai piedi di una rampa.
const LANE: f32 = 0.75;
/// Spessore dei solai.
const SLAB: f32 = 0.18;
/// Quanto il vano scala si allarga prima del primo gradino (m), per la testa di chi sale.
const STAIR_HEAD: f32 = 0.5;

/// Stanza: rettangolo libero e quota del pavimento.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Room {
    pub x0: f32,
    pub x1: f32,
    pub z0: f32,
    pub z1: f32,
    pub y: f32,
    /// Piano (0 = terra): i letti lo ricordano per il percorso degli abitanti.
    pub floor: usize,
    /// Parete di fondo e ascissa da cui la fascia lungo di essa è libera (a destra della rampa).
    pub back_z: f32,
    pub back_x: f32,
}

impl Room {
    fn x(&self, a: f32) -> f32 {
        self.x0 + (self.x1 - self.x0) * a
    }
    fn z(&self, a: f32) -> f32 {
        self.z0 + (self.z1 - self.z0) * a
    }
}

/// Dove sono finite le scale: serve a non metterci i mobili davanti.
#[derive(Clone, Debug)]
pub(crate) struct Layout {
    /// Fine della prima rampa: da qui la fascia di fondo del piano terra è libera.
    pub back_x: f32,
    /// Lato sinistro dell'ultima rampa, che sale al sottotetto lungo la parete destra.
    pub top_x0: f32,
    /// Per ogni piano, i punti da percorrere dal piano terra fino al pianerottolo.
    pub routes: Vec<Vec<Vec3>>,
}

/// Scatola con collider (mobile grande: ferma il giocatore, non la camera).
fn solid(b: &mut B, int: &mut Interior, c: Vec3, s: Vec3, col: Col) {
    b.cuboid_c(c, s, col);
    int.furniture.push((c, s));
}

/// Rettangolo di pavimento: visibile e calpestabile.
pub(crate) fn slab(b: &mut B, int: &mut Interior, x0: f32, x1: f32, z0: f32, z1: f32, top: f32) {
    if x1 - x0 < 0.02 || z1 - z0 < 0.02 {
        return;
    }
    let c = Vec3::new((x0 + x1) / 2.0, top - SLAB / 2.0, (z0 + z1) / 2.0);
    let s = Vec3::new(x1 - x0, SLAB, z1 - z0);
    b.cuboid_c(c, s, WOOD);
    int.ground.push((c, s));
}

/// Solaio con un foro rettangolare (vano scala).
pub(crate) fn slab_with_hole(
    b: &mut B,
    int: &mut Interior,
    (x0, x1, z0, z1): (f32, f32, f32, f32),
    (hx0, hx1, hz0, hz1): (f32, f32, f32, f32),
    top: f32,
) {
    slab(b, int, x0, hx0, z0, z1, top);
    slab(b, int, hx1, x1, z0, z1, top);
    slab(b, int, hx0, hx1, z0, hz0, top);
    slab(b, int, hx0, hx1, hz1, z1, top);
}

/// Gradino pieno da `lower` a `top`, calpestabile.
#[allow(clippy::too_many_arguments)]
fn step(b: &mut B, int: &mut Interior, xa: f32, xb: f32, za: f32, zb: f32, lower: f32, top: f32) {
    let c = Vec3::new((xa + xb) / 2.0, (lower + top) / 2.0, (za + zb) / 2.0);
    let s = Vec3::new(xb - xa + 0.005, top - lower, zb - za + 0.005);
    b.cuboid_c(c, s, WOOD_DARK);
    int.ground.push((c, s));
}

/// Gradino della scala: si vede e ci si cammina sopra. Prima era solo da vedere e si camminava su
/// una rampa liscia a metà altezza dei gradini, perché gli spigoli fermavano il giocatore: ora il
/// giocatore sale i gradini (`player::step_up`) e la scala si sente a scalini, non come una
/// rampa (segnalazioni 2026-11-28_19-48-31, 20-42-46).
#[allow(clippy::too_many_arguments)]
fn step_visual(
    b: &mut B,
    int: &mut Interior,
    xa: f32,
    xb: f32,
    za: f32,
    zb: f32,
    lower: f32,
    top: f32,
) {
    let c = Vec3::new((xa + xb) / 2.0, (lower + top) / 2.0, (za + zb) / 2.0);
    let s = Vec3::new(xb - xa + 0.005, top - lower, zb - za + 0.005);
    b.cuboid_c(c, s, WOOD_DARK);
    int.steps.push((c, s));
}

/// Linea di una scala, da `a` a `b` (punti sulla mezzeria, a metà altezza dei gradini), larga
/// `width`: senza collisione, serve ai percorsi e alle prove.
pub(crate) fn ramp(int: &mut Interior, a: Vec3, b: Vec3, width: f32) {
    let shape = ramp_shape(a, b, width);
    int.flights.push(shape);
}

/// Rampa vera, liscia e calpestabile (la discesa della grotta).
pub(crate) fn solid_ramp(int: &mut Interior, a: Vec3, b: Vec3, width: f32) {
    let shape = ramp_shape(a, b, width);
    int.ramps.push(shape);
}

fn ramp_shape(a: Vec3, b: Vec3, width: f32) -> (Vec3, Quat, Vec3) {
    const THICK: f32 = 0.5;
    let line = b - a;
    let x = line.normalize();
    // Normale «verso l'alto» sul piano verticale della rampa.
    let side = x.cross(Vec3::Y).normalize_or(Vec3::X);
    let n = side.cross(x).normalize();
    let z = x.cross(n);
    let rot = Quat::from_mat3(&Mat3::from_cols(x, n, z));
    let center = (a + b) / 2.0 - n * (THICK / 2.0);
    (center, rot, Vec3::new(line.length(), THICK, width))
}

/// Solai e scale: `ys` sono le quote dei pavimenti dal basso verso l'alto, l'ultima è il sottotetto.
/// Le rampe tra i piani stanno lungo la parete di fondo, alternando il verso; l'ultima corre lungo la
/// parete destra e arriva nella zona alta del sottotetto (`knee` = semi-larghezza dove ci si sta in piedi).
pub(crate) fn floors_and_stairs(
    b: &mut B,
    int: &mut Interior,
    rect: (f32, f32, f32, f32),
    ys: &[f32],
    knee: f32,
) -> Layout {
    let (x0, x1, z0, z1) = rect;
    slab(b, int, x0, x1, z0, z1, ys[0]);
    let flights = ys.len() - 1;
    let mut layout = Layout {
        back_x: x0,
        top_x0: x1,
        routes: vec![Vec::new()],
    };
    let mut walk: Vec<Vec3> = Vec::new();
    for i in 0..flights {
        let (lower, upper) = (ys[i], ys[i + 1]);
        let n = ((upper - lower) / MAX_RISE).ceil() as usize;
        let rise = (upper - lower) / n as f32;
        let len = n as f32 * RUN;
        let hole = if i + 1 == flights {
            let (tx0, tx1) = (x1 - STAIR_WIDTH - 0.05, x1 - 0.05);
            // La rampa finisce 0,6 m prima del muretto del sottotetto: in cima ci si deve
            // poter fermare e scendere di lato (prima il muretto la chiudeva: in soffitta non si saliva).
            // Nelle case piccole non c'è spazio: si arretra solo quanto la rampa permette.
            let top = (knee - 0.65).max(z0 + len + 0.1).min(knee - 0.05);
            let start = top - len;
            for k in 0..n {
                let mut za = start + k as f32 * RUN;
                // Senza spazio ai piedi, il primo gradino diventa un pianerottolo fino al muro.
                if k == 0 && start - z0 < LANE {
                    za = z0;
                }
                let zb = start + (k + 1) as f32 * RUN;
                let t = lower + (k + 1) as f32 * rise;
                if k == 0 && za == z0 {
                    // Pianerottolo pieno fino al muro: serve davvero da pavimento.
                    step(b, int, tx0, tx1, za, zb, lower, t);
                } else {
                    step_visual(b, int, tx0, tx1, za, zb, lower, t);
                }
            }
            let cx = (tx0 + tx1) / 2.0;
            ramp(
                int,
                Vec3::new(cx, lower + rise / 2.0, start),
                Vec3::new(cx, upper, start + len),
                STAIR_WIDTH,
            );
            layout.top_x0 = tx0;
            // Percorso fino al sottotetto (vi dormono le ronde della caserma): ai piedi della
            // rampa, su per la rampa e fuori dal vano verso il centro.
            walk.extend([
                Vec3::new(cx, lower, (start - 0.45).max(z0 + 0.3)),
                Vec3::new(cx, lower, start.max(z0 + 0.3)),
                Vec3::new(cx, upper, start + len),
                Vec3::new(tx0 - 0.6, upper, start + len),
            ]);
            layout.routes.push(walk.clone());
            // Il vano comincia mezzo metro prima della scala: sopra i primi gradini serve spazio
            // per la testa di chi sale un gradino alla volta (prima c'era 1,74 m sopra il secondo).
            (tx0, tx1, (start - STAIR_HEAD).max(z0), top)
        } else {
            let forward = i % 2 == 0;
            let origin = if forward { x0 + LANE } else { x1 - LANE };
            let dir = if forward { 1.0 } else { -1.0 };
            for k in 0..n {
                let (p, q) = (
                    origin + dir * k as f32 * RUN,
                    origin + dir * (k + 1) as f32 * RUN,
                );
                let t = lower + (k + 1) as f32 * rise;
                step_visual(b, int, p.min(q), p.max(q), z0, z0 + STAIR_WIDTH, lower, t);
            }
            let end = origin + dir * len;
            let cz = z0 + STAIR_WIDTH / 2.0;
            ramp(
                int,
                Vec3::new(origin, lower + rise / 2.0, cz),
                Vec3::new(end, upper, cz),
                STAIR_WIDTH,
            );
            if i == 0 {
                layout.back_x = end;
            }
            // Percorso degli abitanti: davanti alla corsia, ai piedi della rampa, in cima, fuori dal vano.
            let lane_x = origin - dir * LANE / 2.0;
            let mid = z0 + STAIR_WIDTH / 2.0;
            let front = z0 + STAIR_WIDTH + 0.35;
            walk.extend([
                Vec3::new(lane_x, lower, front),
                Vec3::new(lane_x, lower, mid),
                Vec3::new(origin, lower, mid),
                Vec3::new(end, upper, mid),
                Vec3::new(end, upper, front),
            ]);
            layout.routes.push(walk.clone());
            let foot = (origin - dir * STAIR_HEAD).clamp(x0, x1);
            (foot.min(end), foot.max(end), z0, z0 + STAIR_WIDTH)
        };
        slab_with_hole(b, int, rect, hole, upper);
    }
    layout
}

/// Altezza libera (m) sopra i gradini: capsula del giocatore, solaio e un po' di margine.
const HEADROOM: f32 = 2.8;

/// Solaio con più fori rettangolari (vano della chiocciola).
pub(crate) fn slab_with_holes(
    b: &mut B,
    int: &mut Interior,
    (x0, x1, z0, z1): (f32, f32, f32, f32),
    holes: &[(f32, f32, f32, f32)],
    top: f32,
) {
    // Strisce sottili fra il foro e il muro non servono a nulla e fanno sbattere la testa.
    let snap = |v: f32, edge: f32| if (v - edge).abs() < 0.06 { edge } else { v };
    let holes: Vec<(f32, f32, f32, f32)> = holes
        .iter()
        .map(|h| (snap(h.0, x0), snap(h.1, x1), snap(h.2, z0), snap(h.3, z1)))
        .collect();
    let mut xs = vec![x0, x1];
    let mut zs = vec![z0, z1];
    for h in &holes {
        xs.extend([h.0.clamp(x0, x1), h.1.clamp(x0, x1)]);
        zs.extend([h.2.clamp(z0, z1), h.3.clamp(z0, z1)]);
    }
    xs.sort_by(f32::total_cmp);
    xs.dedup_by(|a, b| (*a - *b).abs() < 1e-3);
    zs.sort_by(f32::total_cmp);
    zs.dedup_by(|a, b| (*a - *b).abs() < 1e-3);
    for wx in xs.windows(2) {
        for wz in zs.windows(2) {
            let (cx, cz) = ((wx[0] + wx[1]) / 2.0, (wz[0] + wz[1]) / 2.0);
            let inside = holes
                .iter()
                .any(|h| cx > h.0 && cx < h.1 && cz > h.2 && cz < h.3);
            if !inside {
                slab(b, int, wx[0], wx[1], wz[0], wz[1], top);
            }
        }
    }
}

/// Scala a chiocciola quadrata lungo le pareti del rettangolo (campanile), da `y0` a `y1`.
/// Parte dall'angolo fronte-destra, verso il fondo; restituisce i fori da lasciare nel solaio d'arrivo.
pub(crate) fn square_helix(
    b: &mut B,
    int: &mut Interior,
    rect: (f32, f32, f32, f32),
    y0: f32,
    y1: f32,
    lane: f32,
) -> Vec<(f32, f32, f32, f32)> {
    square_helix_ending(b, int, rect, y0, y1, lane, None, None)
}

/// Come `square_helix`, ma con l'ultimo gradino nella cella `last` del giro (0 = angolo
/// fronte-destra, poi verso il fondo, a sinistra e di nuovo verso il fronte): la scala arriva
/// dove serve (l'uscita della lanterna del faro) e parte da dove cade.
/// Celle di un giro della chiocciola quadrata (xa, xb, za, zb): angolo fronte-destra, poi verso il
/// fondo, a sinistra e di nuovo verso il fronte.
fn helix_lap((x0, x1, z0, z1): (f32, f32, f32, f32), lane: f32) -> Vec<(f32, f32, f32, f32)> {
    // Celle di un giro: (xa, xb, za, zb).
    let mut lap: Vec<(f32, f32, f32, f32)> = Vec::new();
    let straight = |lap: &mut Vec<(f32, f32, f32, f32)>,
                    from: f32,
                    to: f32,
                    other: (f32, f32),
                    along_z: bool| {
        let cells = (((to - from).abs() / RUN).round() as usize).max(1);
        let d = (to - from) / cells as f32;
        for k in 0..cells {
            let (p, q) = (from + d * k as f32, from + d * (k + 1) as f32);
            let (a, c) = (p.min(q), p.max(q));
            lap.push(if along_z {
                (other.0, other.1, a, c)
            } else {
                (a, c, other.0, other.1)
            });
        }
    };
    let right = (x1 - lane, x1);
    let left = (x0, x0 + lane);
    let back = (z0, z0 + lane);
    let front = (z1 - lane, z1);
    lap.push((right.0, right.1, front.0, front.1));
    straight(&mut lap, front.0, back.1, right, true);
    lap.push((right.0, right.1, back.0, back.1));
    straight(&mut lap, right.0, left.1, back, false);
    lap.push((left.0, left.1, back.0, back.1));
    straight(&mut lap, back.1, front.0, left, true);
    lap.push((left.0, left.1, front.0, front.1));
    straight(&mut lap, left.1, right.0, front, false);
    lap
}

/// Quanti gradini, quanto alti e da che cella del giro parte una chiocciola da `y0` a `y1` che finisce
/// nella cella `last`. Con `first` parte anche da quella cella: i gradini diventano tanti da fare
/// giri interi in più, appena più bassi (il faro più alto, beta 067, parte dallo stesso angolo).
fn helix_plan(
    y0: f32,
    y1: f32,
    len: usize,
    last: Option<usize>,
    first: Option<usize>,
) -> (usize, f32, usize) {
    let mut n = ((y1 - y0) / MAX_RISE).ceil() as usize;
    if let (Some(l), Some(f)) = (last, first) {
        // Da `f` a `l` compresi: n ≡ l − f + 1 (mod len).
        let want = (l % len + len - f % len + 1) % len;
        while n % len != want {
            n += 1;
        }
    }
    let rise = (y1 - y0) / n as f32;
    let start = last.map_or(0, |l| (l % len + len * n - (n - 1)) % len);
    (n, rise, start)
}

/// I gradini di una chiocciola: cella (xa, xb, za, zb) e quota di calpestio, dal basso in alto.
/// Stessi gradini di [`square_helix_ending`], per chi deve sapere dove passa la scala (le finestre
/// del faro).
pub(crate) fn helix_steps(
    rect: (f32, f32, f32, f32),
    y0: f32,
    y1: f32,
    lane: f32,
    last: Option<usize>,
    first: Option<usize>,
) -> Vec<((f32, f32, f32, f32), f32)> {
    let lap = helix_lap(rect, lane);
    let len = lap.len();
    let (n, rise, start) = helix_plan(y0, y1, len, last, first);
    (0..n)
        .map(|k| (lap[(k + start) % len], y0 + (k + 1) as f32 * rise))
        .collect()
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn square_helix_ending(
    b: &mut B,
    int: &mut Interior,
    (x0, x1, z0, z1): (f32, f32, f32, f32),
    y0: f32,
    y1: f32,
    lane: f32,
    last: Option<usize>,
    first: Option<usize>,
) -> Vec<(f32, f32, f32, f32)> {
    const THICK: f32 = 0.34;
    let lap = helix_lap((x0, x1, z0, z1), lane);
    let len = lap.len();
    let (n, rise, start) = helix_plan(y0, y1, len, last, first);
    let mut holes: Vec<(f32, f32, f32, f32)> = Vec::new();
    let mut path_end = Vec3::ZERO;
    for k in 0..n {
        let cell = lap[(k + start) % len];
        let top = y0 + (k + 1) as f32 * rise;
        let lower = (top - THICK).max(y0);
        step_visual(b, int, cell.0, cell.1, cell.2, cell.3, lower, top);
        let width = 0.5_f32.min((cell.1 - cell.0).max(cell.3 - cell.2));
        let at = Vec3::new((cell.0 + cell.1) / 2.0, top, (cell.2 + cell.3) / 2.0);
        if k == 0 {
            // Entrata: dalla cella precedente del giro, a quota del pavimento, alla prima.
            let before = lap[(start + len - 1) % len];
            let from = Vec3::new((before.0 + before.1) / 2.0, y0, (before.2 + before.3) / 2.0);
            ramp(int, from, at, width);
        } else {
            ramp(int, path_end, at, width);
        }
        path_end = at;
        // Dove la testa arriverebbe nel solaio d'arrivo, il solaio ha il foro.
        if top > y1 - HEADROOM {
            // Un po' più largo del gradino, tranne gli ultimi: lì serve il pavimento accanto.
            let m = if top < y1 - 0.6 { 0.25 } else { 0.0 };
            holes.push((cell.0 - m, cell.1 + m, cell.2 - m, cell.3 + m));
        }
    }
    holes
}

fn table(b: &mut B, int: &mut Interior, x: f32, z: f32, y: f32, lx: f32, lz: f32) {
    let top = y + 0.76;
    solid(
        b,
        int,
        Vec3::new(x, top - 0.03, z),
        Vec3::new(lx, 0.06, lz),
        WOOD,
    );
    // Fascia perimetrale sotto il piano + gambe tornite collegate da traversa ad H.
    let ox = lx / 2.0 - 0.08;
    let oz = lz / 2.0 - 0.08;
    for sz in [-1.0f32, 1.0] {
        b.cuboid_c(
            Vec3::new(x, top - 0.09, z + sz * oz),
            Vec3::new((lx - 0.16).max(0.2), 0.07, 0.035),
            WOOD_DARK,
        );
    }
    for sx in [-1.0f32, 1.0] {
        b.cuboid_c(
            Vec3::new(x + sx * ox, top - 0.09, z),
            Vec3::new(0.035, 0.07, (lz - 0.16).max(0.2)),
            WOOD_DARK,
        );
        b.cuboid_c(
            Vec3::new(x + sx * ox, y + 0.16, z),
            Vec3::new(0.045, 0.045, (lz - 0.16).max(0.2)),
            WOOD_DARK,
        );
    }
    b.cuboid_c(
        Vec3::new(x, y + 0.16, z),
        Vec3::new((lx - 0.16).max(0.2), 0.045, 0.05),
        WOOD_DARK,
    );
    for (sx, sz) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        b.cuboid_c(
            Vec3::new(x + sx * ox, y + 0.365, z + sz * oz),
            Vec3::new(0.085, 0.73, 0.085),
            WOOD_DARK,
        );
    }
    // Stoviglie di peltro, boccale e pagnotta apparecchiati sul tavolo (solo mesh visiva).
    let hash = ((x * 13.7 + z * 29.3).sin() * 43758.5).fract().abs();
    b.cuboid_c(
        Vec3::new(x - lx * 0.22, top + 0.012, z + lz * 0.16),
        Vec3::new(0.22, 0.022, 0.22),
        IRON,
    );
    b.cuboid_c(
        Vec3::new(x - lx * 0.04, top + 0.065, z - lz * 0.14),
        Vec3::new(0.09, 0.13, 0.09),
        if hash > 0.5 { IRON } else { WOOD_DARK },
    );
    b.cuboid_c(
        Vec3::new(x + lx * 0.20, top + 0.042, z + 0.02),
        Vec3::new(0.20, 0.085, 0.14),
        STRAW,
    );
}

fn bench(b: &mut B, int: &mut Interior, x: f32, z: f32, y: f32, lx: f32) {
    solid(
        b,
        int,
        Vec3::new(x, y + 0.23, z),
        Vec3::new(lx, 0.46, 0.3),
        WOOD_DARK,
    );
}

fn stool(b: &mut B, x: f32, z: f32, y: f32) {
    b.cuboid_c(
        Vec3::new(x, y + 0.23, z),
        Vec3::new(0.32, 0.46, 0.32),
        WOOD_DARK,
    );
}

fn container(int: &mut Interior, pos: Vec3, kind: ContainerKind) {
    int.containers.push(ContainerSpot { pos, kind });
}

pub(crate) fn chest(b: &mut B, int: &mut Interior, x: f32, z: f32, y: f32) {
    solid(
        b,
        int,
        Vec3::new(x, y + 0.26, z),
        Vec3::new(0.85, 0.52, 0.5),
        WOOD,
    );
    // Coperchio bombato con fasce in ferro battuto, cantonali e bocchetta della serratura.
    b.cuboid_c(
        Vec3::new(x, y + 0.535, z),
        Vec3::new(0.87, 0.05, 0.52),
        WOOD_DARK,
    );
    for sx in [-0.31f32, 0.31] {
        b.cuboid_c(
            Vec3::new(x + sx, y + 0.28, z),
            Vec3::new(0.045, 0.56, 0.525),
            IRON,
        );
    }
    b.cuboid_c(
        Vec3::new(x, y + 0.42, z + 0.26),
        Vec3::new(0.13, 0.15, 0.035),
        IRON,
    );
    container(int, Vec3::new(x, y + 0.62, z), ContainerKind::Chest);
}

/// Armadio; `facing` (+1 o -1) è il verso Z verso cui guardano le ante.
fn wardrobe(b: &mut B, int: &mut Interior, x: f32, z: f32, y: f32, facing: f32) {
    solid(
        b,
        int,
        Vec3::new(x, y + 0.95, z),
        Vec3::new(1.0, 1.9, 0.5),
        WOOD_DARK,
    );
    // Cappello modanato superiore, bugne delle due ante e cerniere/pomelli in ferro.
    b.cuboid_c(
        Vec3::new(x, y + 1.93, z + facing * 0.015),
        Vec3::new(1.08, 0.07, 0.56),
        WOOD_DARK,
    );
    for sx in [-0.24f32, 0.24] {
        b.cuboid_c(
            Vec3::new(x + sx, y + 0.96, z + facing * 0.255),
            Vec3::new(0.38, 1.62, 0.025),
            WOOD,
        );
        for hy in [0.38f32, 1.54] {
            b.cuboid_c(
                Vec3::new(x + sx * 1.85, y + hy, z + facing * 0.265),
                Vec3::new(0.07, 0.04, 0.02),
                IRON,
            );
        }
    }
    b.cuboid_c(
        Vec3::new(x, y + 1.0, z + facing * 0.265),
        Vec3::new(0.025, 1.72, 0.025),
        IRON,
    );
    container(
        int,
        Vec3::new(x, y + 1.1, z + facing * 0.32),
        ContainerKind::Wardrobe,
    );
}

/// Scaffale; `facing` (+1 o -1) è il verso Z verso cui guardano i ripiani.
fn shelf(b: &mut B, int: &mut Interior, x: f32, z: f32, y: f32, lx: f32, facing: f32) {
    solid(
        b,
        int,
        Vec3::new(x, y + 0.9, z),
        Vec3::new(lx, 1.8, 0.34),
        WOOD,
    );
    for row in 0..4 {
        for k in 0..3 {
            let a = (row * 3 + k) as f32 * 1.7;
            b.cuboid_c(
                Vec3::new(
                    x - lx * 0.3 + lx * 0.3 * k as f32,
                    y + 0.34 + 0.42 * row as f32,
                    z + facing * 0.18,
                ),
                Vec3::new(0.2, 0.26, 0.06),
                BLANKET[(a as usize) % 4],
            );
        }
    }
    container(
        int,
        Vec3::new(x, y + 1.05, z + facing * 0.24),
        ContainerKind::Shelf,
    );
}

pub(crate) fn barrel(b: &mut B, int: &mut Interior, x: f32, z: f32, y: f32) {
    // Collisione invariata per percorsi e appoggi; mesh a doghe bombate a 12 facce e cerchi di ferro.
    int.furniture
        .push((Vec3::new(x, y + 0.42, z), Vec3::new(0.62, 0.84, 0.62)));
    let sides = 12usize;
    let rings = [
        (0.0f32, 0.255f32),
        (0.16, 0.295),
        (0.42, 0.322),
        (0.68, 0.295),
        (0.84, 0.255),
    ];
    for seg in 0..sides {
        let a0 = seg as f32 / sides as f32 * std::f32::consts::TAU;
        let a1 = (seg + 1) as f32 / sides as f32 * std::f32::consts::TAU;
        let (c0, s0) = (a0.cos(), a0.sin());
        let (c1, s1) = (a1.cos(), a1.sin());
        let stave_col = if seg % 2 == 0 {
            WOOD
        } else {
            [WOOD[0] * 0.91, WOOD[1] * 0.91, WOOD[2] * 0.91, 1.0]
        };
        let hint = Vec3::new((c0 + c1) * 0.5, 0.0, (s0 + s1) * 0.5);
        for w in rings.windows(2) {
            let (y0, r0) = (y + w[0].0, w[0].1);
            let (y1, r1) = (y + w[1].0, w[1].1);
            b.quad(
                Vec3::new(x + c0 * r0, y0, z + s0 * r0),
                Vec3::new(x + c1 * r0, y0, z + s1 * r0),
                Vec3::new(x + c1 * r1, y1, z + s1 * r1),
                Vec3::new(x + c0 * r1, y1, z + s0 * r1),
                hint,
                stave_col,
            );
        }
        // Fondi leggermente incassati entro il bordo delle doghe.
        let top_y = y + 0.815;
        let bot_y = y + 0.025;
        let rt = 0.245;
        b.tri(
            Vec3::new(x, top_y, z),
            Vec3::new(x + c0 * rt, top_y, z + s0 * rt),
            Vec3::new(x + c1 * rt, top_y, z + s1 * rt),
            Vec3::Y,
            WOOD_DARK,
        );
        b.tri(
            Vec3::new(x, bot_y, z),
            Vec3::new(x + c1 * rt, bot_y, z + s1 * rt),
            Vec3::new(x + c0 * rt, bot_y, z + s0 * rt),
            Vec3::NEG_Y,
            WOOD_DARK,
        );
        // Quattro cerchi di ferro battuto avvolti attorno alla pancia.
        for (hy, hr) in [
            (0.11f32, 0.285f32),
            (0.28, 0.316),
            (0.56, 0.316),
            (0.73, 0.285),
        ] {
            let yh0 = y + hy - 0.018;
            let yh1 = y + hy + 0.018;
            b.quad(
                Vec3::new(x + c0 * hr, yh0, z + s0 * hr),
                Vec3::new(x + c1 * hr, yh0, z + s1 * hr),
                Vec3::new(x + c1 * hr, yh1, z + s1 * hr),
                Vec3::new(x + c0 * hr, yh1, z + s0 * hr),
                hint,
                IRON,
            );
        }
    }
    container(int, Vec3::new(x, y + 0.94, z), ContainerKind::Barrel);
}

pub(crate) fn crate_box(b: &mut B, int: &mut Interior, x: f32, z: f32, y: f32, size: f32) {
    let center = Vec3::new(x, y + size / 2.0, z);
    // Corpo interno di assi + listelli angolari in rilievo e traverse diagonali da imballo.
    b.cuboid_c(center, Vec3::splat(size * 0.95), WOOD);
    int.furniture.push((center, Vec3::splat(size)));
    let rail = (size * 0.095).max(0.042);
    let half = size * 0.5 - rail * 0.38;
    // Quattro montanti verticali d'angolo.
    for sx in [-1.0f32, 1.0] {
        for sz in [-1.0f32, 1.0] {
            b.cuboid_c(
                Vec3::new(x + sx * half, center.y, z + sz * half),
                Vec3::new(rail, size, rail),
                WOOD_DARK,
            );
        }
    }
    // Cornici orizzontali superiore e inferiore + diagonali sulle facce laterali.
    for sy in [-1.0f32, 1.0] {
        let ry = center.y + sy * (size * 0.5 - rail * 0.5);
        for sz in [-1.0f32, 1.0] {
            b.cuboid_c(
                Vec3::new(x, ry, z + sz * half),
                Vec3::new(size, rail, rail),
                WOOD_DARK,
            );
        }
        for sx in [-1.0f32, 1.0] {
            b.cuboid_c(
                Vec3::new(x + sx * half, ry, z),
                Vec3::new(rail, rail, size - rail * 1.6),
                WOOD_DARK,
            );
        }
    }
    let diag = (size - rail * 1.8).max(0.1) * 1.28;
    let rot_z = Quat::from_rotation_z(std::f32::consts::FRAC_PI_4);
    let rot_x = Quat::from_rotation_x(std::f32::consts::FRAC_PI_4);
    for sz in [-1.0f32, 1.0] {
        b.cuboid_rot(
            Vec3::new(x, center.y, z + sz * (size * 0.485)),
            Vec3::new(diag, rail * 0.78, rail * 0.55),
            rot_z,
            WOOD_DARK,
        );
    }
    for sx in [-1.0f32, 1.0] {
        b.cuboid_rot(
            Vec3::new(x + sx * (size * 0.485), center.y, z),
            Vec3::new(rail * 0.55, rail * 0.78, diag),
            rot_x,
            WOOD_DARK,
        );
    }
    container(int, Vec3::new(x, y + size + 0.08, z), ContainerKind::Crate);
}

/// Letto con la testata verso `head` (±X o ±Z); registra il posto e il punto da cui ci si sdraia.
fn bed(b: &mut B, int: &mut Interior, r: &Room, x: f32, z: f32, head: Vec3, tint: usize) {
    let along_x = head.x.abs() > 0.5;
    let axis = |long: f32, short: f32| {
        if along_x {
            Vec3::new(long, 0.0, short)
        } else {
            Vec3::new(short, 0.0, long)
        }
    };
    let c = Vec3::new(x, r.y, z);
    solid(
        b,
        int,
        c + Vec3::Y * 0.2,
        axis(1.95, 0.95) + Vec3::Y * 0.4,
        WOOD_DARK,
    );
    // Testiera e pediera in legno intagliato con colonnine d'angolo (dentro l'ingombro del letto).
    let side_vec = Vec3::new(head.z.abs(), 0.0, head.x.abs());
    b.cuboid_c(
        c + head * 0.93 + Vec3::Y * 0.66,
        axis(0.07, 0.93) + Vec3::Y * 0.44,
        WOOD_DARK,
    );
    b.cuboid_c(
        c - head * 0.93 + Vec3::Y * 0.52,
        axis(0.07, 0.93) + Vec3::Y * 0.20,
        WOOD_DARK,
    );
    for (end_s, post_h) in [(1.0f32, 0.92f32), (-1.0, 0.66)] {
        for lat_s in [-1.0f32, 1.0] {
            b.cuboid_c(
                c + head * (end_s * 0.93) + side_vec * (lat_s * 0.44) + Vec3::Y * (post_h * 0.5),
                Vec3::new(0.085, post_h, 0.085),
                WOOD,
            );
        }
    }
    b.force = Some(crate::pbr::Mat::Cloth);
    b.cuboid_c(c + Vec3::Y * 0.46, axis(1.85, 0.87) + Vec3::Y * 0.14, LINEN);
    b.cuboid_c(
        c - head * 0.30 + Vec3::Y * 0.56,
        axis(1.18, 0.94) + Vec3::Y * 0.08,
        BLANKET[tint % 4],
    );
    // Risvolto del lenzuolo ripiegato sopra la coperta + cuscino imbottito.
    b.cuboid_c(
        c + head * 0.32 + Vec3::Y * 0.57,
        axis(0.16, 0.93) + Vec3::Y * 0.085,
        LINEN,
    );
    b.cuboid_c(
        c + head * 0.68 + Vec3::Y * 0.59,
        axis(0.36, 0.70) + Vec3::Y * 0.12,
        LINEN,
    );
    b.force = None;
    // Di fianco, dal lato della stanza, verso i piedi del letto.
    let side = Vec3::new(head.z.abs(), 0.0, head.x.abs());
    let to_room = Vec3::new(r.x(0.5) - x, 0.0, r.z(0.5) - z);
    let sign = if side.dot(to_room) >= 0.0 { 1.0 } else { -1.0 };
    int.beds.push(crate::buildings::Bed {
        pos: c + Vec3::Y * 0.53,
        head,
        floor: r.floor,
        stand: c + side * sign * 0.85 - head * 0.7,
    });
}

/// Vero se vicino a `x` sulla parete a `z` (a quota del piano `y`) non c'è nessuna finestra entro `half`.
fn window_free(int: &Interior, x: f32, z: f32, y: f32, half: f32) -> bool {
    !int.windows.iter().any(|w| {
        (w.center.x - x).abs() < half
            && (w.center.z - z).abs() < 0.6
            && w.center.y > y
            && w.center.y < y + 2.4
    })
}

/// Focolare contro la parete di fondo, nella parte libera a destra della scala.
fn hearth_back(b: &mut B, int: &mut Interior, r: &Room) {
    let width = (r.x1 - r.back_x - 0.05).min(1.5);
    if width < 0.9 {
        return;
    }
    let x = r.x1 - width / 2.0;
    let (y, z) = (r.y, r.back_z + 0.28);
    // Il blocco intero ferma il giocatore (non si entra nel fuoco), ma la bocca è un vano vero.
    int.furniture
        .push((Vec3::new(x, y + 0.9, z), Vec3::new(width, 1.8, 0.55)));
    int.hearths.push(Vec3::new(x, y + 1.8, z));
    let (zb, zf) = (z - 0.275, z + 0.275);
    let (xl, xr) = (x - width / 2.0, x + width / 2.0);
    let jamb = 0.25;
    let mouth_top = y + 0.95;
    // Piano del focolare, stipiti, fondo e cappa sopra la bocca.
    b.cuboid(
        Vec3::new(xl, y, zb),
        Vec3::new(xr, y + 0.1, zf + 0.06),
        STONE_FIRE,
    );
    b.cuboid(
        Vec3::new(xl, y + 0.1, zb),
        Vec3::new(xl + jamb, mouth_top, zf),
        STONE_FIRE,
    );
    b.cuboid(
        Vec3::new(xr - jamb, y + 0.1, zb),
        Vec3::new(xr, mouth_top, zf),
        STONE_FIRE,
    );
    b.cuboid(
        Vec3::new(xl + jamb, y + 0.1, zb),
        Vec3::new(xr - jamb, mouth_top, zb + 0.12),
        STONE_FIRE,
    );
    b.cuboid(
        Vec3::new(xl, mouth_top, zb),
        Vec3::new(xr, y + 1.8, zf),
        STONE_FIRE,
    );
    // Architrave di legno sulla bocca + mensola del camino su modiglioni in pietra e alari in ferro.
    b.cuboid(
        Vec3::new(xl - 0.04, mouth_top - 0.02, zf - 0.02),
        Vec3::new(xr + 0.04, mouth_top + 0.14, zf + 0.06),
        WOOD_DARK,
    );
    b.cuboid(
        Vec3::new(xl - 0.08, mouth_top + 0.14, zf - 0.04),
        Vec3::new(xr + 0.08, mouth_top + 0.22, zf + 0.14),
        STONE_FIRE,
    );
    for sx in [xl + 0.10, xr - 0.10] {
        b.cuboid_c(
            Vec3::new(sx, mouth_top + 0.08, zf + 0.09),
            Vec3::new(0.10, 0.12, 0.10),
            STONE_FIRE,
        );
    }
    for sx in [-0.22f32, 0.22] {
        b.cuboid_c(
            Vec3::new(x + sx, y + 0.17, z + 0.04),
            Vec3::new(0.04, 0.14, 0.28),
            IRON,
        );
    }
    // Dentro la bocca: fuliggine sul fondo e sul cielo del focolare, ceppi sul piano.
    b.force = Some(crate::pbr::Mat::Plain);
    b.quad(
        Vec3::new(xl + jamb, y + 0.1, zb + 0.125),
        Vec3::new(xr - jamb, y + 0.1, zb + 0.125),
        Vec3::new(xr - jamb, mouth_top, zb + 0.125),
        Vec3::new(xl + jamb, mouth_top, zb + 0.125),
        Vec3::Z,
        [0.02, 0.018, 0.018, 1.0],
    );
    b.quad(
        Vec3::new(xl + jamb, mouth_top - 0.005, zb + 0.12),
        Vec3::new(xr - jamb, mouth_top - 0.005, zb + 0.12),
        Vec3::new(xr - jamb, mouth_top - 0.005, zf),
        Vec3::new(xl + jamb, mouth_top - 0.005, zf),
        Vec3::NEG_Y,
        [0.05, 0.04, 0.04, 1.0],
    );
    b.force = None;
    for (dx, dz) in [(-0.12, 0.0), (0.12, 0.05)] {
        b.cuboid_c(
            Vec3::new(x + dx, y + 0.16, z + dz),
            Vec3::new(0.5, 0.11, 0.11),
            WOOD_DARK,
        );
    }
}

/// Piano di una casa: cucina a terra, camera ai piani. Il corridoio porta-scala resta libero.
fn home_floor(b: &mut B, int: &mut Interior, r: &Room, floor: usize, seed: u32) {
    let y = r.y;
    let tint = seed as usize;
    let mid = r.z(0.5);
    // Travi del soffitto a vista in quercia scura sotto il solaio superiore.
    let joist_y = y + 2.5 - SLAB - 0.045;
    let span_x = r.x1 - r.x0;
    if span_x > 1.8 {
        let count = ((span_x / 1.15).round() as usize).max(2);
        for ji in 1..count {
            let jx = r.x0 + span_x * (ji as f32 / count as f32);
            b.cuboid_c(
                Vec3::new(jx, joist_y, mid),
                Vec3::new(0.11, 0.09, (r.z1 - r.z0 - 0.12).max(0.4)),
                WOOD_DARK,
            );
        }
    }
    if floor == 0 {
        hearth_back(b, int, r);
        let x = r.x1 - 1.0;
        table(b, int, x, mid, y, 1.6, 0.85);
        bench(b, int, x, mid - 0.68, y, 1.4);
        bench(b, int, x, mid + 0.68, y, 1.4);
        shelf(b, int, r.x0 + 0.75, r.z1 - 0.2, y, 1.3, -1.0);
    } else {
        bed(b, int, r, r.x0 + 0.5, r.z1 - 1.0, Vec3::Z, tint);
        bed(b, int, r, r.x0 + 2.05, r.z1 - 0.5, Vec3::NEG_X, tint + 1);
        // L'armadio sta contro la parete di fronte, ma non davanti a una finestra.
        let mut x = r.x0 + 3.6;
        while x + 0.6 <= r.x1 && !window_free(int, x, r.z1, y, 0.5 + 0.45) {
            x += 0.25;
        }
        if x + 0.6 <= r.x1 && r.x1 - (r.x0 + 3.05) >= 1.1 {
            wardrobe(b, int, x, r.z1 - 0.28, y, -1.0);
        }
        if r.z1 - r.z0 >= 2.2 {
            chest(b, int, r.x0 + 2.0, r.z1 - 1.3, y);
        }
    }
}

/// Sottotetto: casse e botti in fondo, lontano dalla scala.
fn attic(b: &mut B, int: &mut Interior, r: &Room) {
    let y = r.y;
    crate_box(b, int, r.x0 + 0.4, r.z0 + 0.4, y, 0.7);
    barrel(b, int, r.x0 + 0.4, r.z1 - 0.4, y);
    if r.x1 - r.x0 > 1.5 {
        crate_box(b, int, r.x0 + 1.15, r.z1 - 0.32, y, 0.55);
    }
    if r.x1 - r.x0 > 3.0 {
        chest(b, int, r.x0 + 2.3, r.z0 + 0.3, y);
        barrel(b, int, r.x0 + 3.0, r.z1 - 0.4, y);
    }
}

/// Fila di brande contro la parete di fronte.
fn dormitory(b: &mut B, int: &mut Interior, r: &Room, seed: usize) {
    for (k, a) in [0.14, 0.42, 0.7, 0.92].into_iter().enumerate() {
        bed(b, int, r, r.x(a), r.z1 - 1.0, Vec3::Z, seed + k);
    }
}

/// Arreda un piano secondo il tipo di edificio.
pub(crate) fn furnish(
    b: &mut B,
    int: &mut Interior,
    kind: &str,
    r: &Room,
    floor: usize,
    seed: u32,
) {
    let y = r.y;
    match (kind, floor) {
        ("locanda", 0) => {
            // Bancone con sgabelli e tavoli ai lati del passaggio dalla porta.
            solid(
                b,
                int,
                Vec3::new(r.x(0.72), y + 0.55, r.z(0.22)),
                Vec3::new(3.2, 1.1, 0.6),
                WOOD_DARK,
            );
            for k in 0..3 {
                stool(b, r.x(0.58) + k as f32 * 0.7, r.z(0.22) + 0.6, y);
            }
            // Dietro il bancone solo botti: lo scaffale non è roba da locanda.
            barrel(b, int, r.x(0.66), r.z0 + 0.45, y);
            barrel(b, int, r.x(0.8), r.z0 + 0.45, y);
            barrel(b, int, r.x(0.95), r.z(0.5), y);
            for (a, c) in [(0.16, 0.4), (0.16, 0.82), (0.82, 0.78)] {
                table(b, int, r.x(a), r.z(c), y, 1.1, 0.85);
                stool(b, r.x(a) - 0.7, r.z(c), y);
                stool(b, r.x(a) + 0.7, r.z(c), y);
            }
        }
        ("locanda", _) => {
            dormitory(b, int, r, seed as usize);
            chest(b, int, r.x(0.55), r.z(0.2), y);
            wardrobe(b, int, r.x(0.8), r.z(0.2), y, 1.0);
        }
        ("caserma", 0) => {
            let x = r.x(0.72);
            table(b, int, x, r.z(0.6), y, 2.2, 0.9);
            bench(b, int, x, r.z(0.6) - 0.68, y, 2.0);
            bench(b, int, x, r.z(0.6) + 0.68, y, 2.0);
            for k in 0..4 {
                // Rastrelliera con lance.
                let x = r.x(0.85) + k as f32 * 0.2 - 0.3;
                b.cuboid_c(
                    Vec3::new(x, y + 1.0, r.z1 - 0.25),
                    Vec3::new(0.04, 2.0, 0.04),
                    WOOD,
                );
                b.cuboid_c(
                    Vec3::new(x, y + 2.04, r.z1 - 0.25),
                    Vec3::new(0.08, 0.18, 0.08),
                    IRON,
                );
            }
            hearth_back(b, int, r);
        }
        ("caserma", _) => {
            dormitory(b, int, r, 0);
            chest(b, int, r.x(0.5), r.z(0.3), y);
        }
        ("fabbro", 0) => {
            // La forgia (segnalazione 2026-11-28_19-46-48): un banco di pietra con il bacino della
            // brace in cima, bordato di pietra, e la cappa sopra. Metallo fuso, scintille e fumo
            // sono in `forge.rs`.
            let (fx, fz) = (r.x(0.82), r.z(0.28));
            let top = y + 0.9;
            solid(
                b,
                int,
                Vec3::new(fx, y + 0.45, fz),
                Vec3::new(1.4, 0.9, 1.0),
                STONE_FIRE,
            );
            let (bx, bz, rim) = (0.55, 0.35, 0.18);
            for (c, s) in [
                (
                    Vec3::new(fx, top + rim / 2.0, fz - bz - 0.07),
                    Vec3::new(2.0 * bx + 0.28, rim, 0.14),
                ),
                (
                    Vec3::new(fx, top + rim / 2.0, fz + bz + 0.07),
                    Vec3::new(2.0 * bx + 0.28, rim, 0.14),
                ),
                (
                    Vec3::new(fx - bx - 0.07, top + rim / 2.0, fz),
                    Vec3::new(0.14, rim, 2.0 * bz),
                ),
                (
                    Vec3::new(fx + bx + 0.07, top + rim / 2.0, fz),
                    Vec3::new(0.14, rim, 2.0 * bz),
                ),
            ] {
                b.cuboid_c(c, s, STONE_FIRE);
            }
            // Il letto di carbone, nero, sotto il metallo che brilla.
            b.force = Some(crate::pbr::Mat::Plain);
            b.cuboid_c(
                Vec3::new(fx, top + 0.02, fz),
                Vec3::new(2.0 * bx, 0.04, 2.0 * bz),
                [0.05, 0.04, 0.035, 1.0],
            );
            b.force = None;
            // La cappa: quattro montanti di ferro e un tronco di piramide di pietra sopra.
            b.force = Some(crate::pbr::Mat::Iron);
            for (dx, dz) in [(-1.0f32, -1.0f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                b.cuboid_c(
                    Vec3::new(fx + dx * 0.62, top + 0.55, fz + dz * 0.42),
                    Vec3::new(0.05, 1.1, 0.05),
                    IRON,
                );
            }
            b.force = None;
            b.cuboid_c(
                Vec3::new(fx, top + 1.2, fz),
                Vec3::new(1.4, 0.2, 1.0),
                STONE_FIRE,
            );
            b.cuboid_c(
                Vec3::new(fx, top + 1.5, fz),
                Vec3::new(0.9, 0.4, 0.6),
                STONE_FIRE,
            );
            int.forges.push(Vec3::new(fx, top + 0.05, fz));
            // Incudine scolpita in ferro battuto su ceppo cerchiato.
            let (ax, az) = (r.x(0.66), r.z(0.62));
            solid(
                b,
                int,
                Vec3::new(ax, y + 0.36, az),
                Vec3::new(0.50, 0.72, 0.50),
                WOOD_DARK,
            );
            b.force = Some(crate::pbr::Mat::Iron);
            // Cerchiature in ferro sul ceppo di quercia.
            b.cuboid_c(
                Vec3::new(ax, y + 0.16, az),
                Vec3::new(0.53, 0.04, 0.53),
                IRON,
            );
            b.cuboid_c(
                Vec3::new(ax, y + 0.62, az),
                Vec3::new(0.53, 0.04, 0.53),
                IRON,
            );
            // Piedi svasati, vita stretta, piano di battuta e corno conico dell'incudine.
            b.cuboid_c(
                Vec3::new(ax, y + 0.745, az),
                Vec3::new(0.42, 0.05, 0.30),
                IRON,
            );
            b.cuboid_c(
                Vec3::new(ax, y + 0.81, az),
                Vec3::new(0.28, 0.09, 0.20),
                IRON,
            );
            b.cuboid_c(
                Vec3::new(ax - 0.04, y + 0.89, az),
                Vec3::new(0.52, 0.08, 0.24),
                IRON,
            );
            // Tallone posteriore e corno anteriore affusolato a gradini.
            b.cuboid_c(
                Vec3::new(ax - 0.34, y + 0.895, az),
                Vec3::new(0.12, 0.06, 0.19),
                IRON,
            );
            b.cuboid_c(
                Vec3::new(ax + 0.28, y + 0.885, az),
                Vec3::new(0.15, 0.065, 0.17),
                IRON,
            );
            b.cuboid_c(
                Vec3::new(ax + 0.40, y + 0.885, az),
                Vec3::new(0.12, 0.048, 0.11),
                IRON,
            );
            b.cuboid_c(
                Vec3::new(ax + 0.49, y + 0.885, az),
                Vec3::new(0.09, 0.030, 0.06),
                IRON,
            );
            b.force = None;
            table(b, int, r.x(0.2), r.z(0.82), y, 1.5, 0.7);
            barrel(b, int, r.x(0.9), r.z(0.75), y);
        }
        ("forno", 0) => {
            solid(
                b,
                int,
                Vec3::new(r.x(0.8), y + 0.8, r.z(0.28)),
                Vec3::new(1.5, 1.6, 1.2),
                STONE_FIRE,
            );
            // La bocca del forno guarda il centro della stanza (verso -X), non il tavolo.
            let mouth = Vec3::new(r.x(0.8) - 0.76, y + 0.7, r.z(0.28));
            b.cuboid_c(mouth, Vec3::new(0.05, 0.45, 0.6), [0.9, 0.42, 0.12, 1.0]);
            b.cuboid_c(
                mouth + Vec3::new(-0.02, 0.29, 0.0),
                Vec3::new(0.08, 0.1, 0.8),
                STONE_FIRE,
            );
            b.cuboid_c(
                mouth + Vec3::new(-0.06, -0.3, 0.0),
                Vec3::new(0.16, 0.08, 0.8),
                STONE_FIRE,
            );
            table(b, int, r.x(0.8), r.z(0.83), y, 1.4, 0.7);
            shelf(b, int, r.x(0.12), r.z1 - 0.25, y, 1.1, -1.0);
            chest(b, int, r.x0 + 0.45, r.z(0.62), y);
        }
        ("arcere", 0) => {
            // Rastrelliera con archi contro la parete di sinistra (senza finestre), appoggiati
            // al pavimento e lontani dalla porta.
            let door = int.door_inside.unwrap_or(Vec3::new(0.0, y, r.z1 + 1.0));
            for k in 0..3 {
                let (x, z) = (r.x0 + 0.12, r.z0 + 0.6 + k as f32 * 0.6);
                if Vec2::new(x - door.x, z - door.z).length() < 1.2 {
                    continue;
                }
                b.cuboid_c(
                    Vec3::new(x, y + 0.8, z),
                    Vec3::new(0.06, 1.6, 0.06),
                    [0.55, 0.38, 0.2, 1.0],
                );
                b.cuboid_c(
                    Vec3::new(x + 0.14, y + 0.8, z),
                    Vec3::new(0.02, 1.5, 0.02),
                    LINEN,
                );
            }
            // Traversa che regge gli archi.
            b.cuboid_c(
                Vec3::new(r.x0 + 0.05, y + 1.3, r.z0 + 1.2),
                Vec3::new(0.08, 0.08, 1.5),
                WOOD,
            );
            table(b, int, r.x(0.78), r.z(0.5), y, 1.5, 0.8);
            barrel(b, int, r.x(0.93), r.z(0.12), y);
        }
        ("stalla", 0) => {
            for k in 0..3 {
                let x = r.x(0.3 + k as f32 * 0.25);
                solid(
                    b,
                    int,
                    Vec3::new(x, y + 0.65, r.z(0.55)),
                    Vec3::new(0.1, 1.3, 1.8),
                    WOOD_DARK,
                );
                b.force = Some(crate::pbr::Mat::Thatch);
                b.cuboid_c(
                    Vec3::new(x + 0.7, y + 0.06, r.z(0.55)),
                    Vec3::new(1.2, 0.12, 1.8),
                    STRAW,
                );
                b.force = None;
            }
        }
        _ => home_floor(b, int, r, floor, seed),
    }
}

/// Sottotetto arredato.
pub(crate) fn furnish_attic(b: &mut B, int: &mut Interior, r: &Room, kind: &str) {
    if kind == "caserma" {
        // Casa delle guardie: nel sottotetto dormono le ronde delle mura (due brande).
        bed(b, int, r, r.x0 + 1.1, r.z(0.27), Vec3::NEG_X, 2);
        bed(b, int, r, r.x0 + 1.1, r.z(0.73), Vec3::NEG_X, 3);
        chest(b, int, r.x0 + 2.4, r.z(0.5), r.y);
        return;
    }
    attic(b, int, r);
}

/// Faro: alloggio del guardiano al piano terra, rampa al primo piano, ripostiglio e chiocciola fino in cima.
///
/// La rampa sale lungo la parete destra dal fronte (accanto alla porta) verso il fondo; la
/// chiocciola parte dall'angolo opposto e passa sopra il vano della rampa solo quando è già alta,
/// e arriva nella lanterna in fronte-sinistra, diretta verso l'uscita sulla balconata.
pub(crate) fn lighthouse_interior(b: &mut B, int: &mut Interior, y0: f32, y1: f32, top: f32) {
    let rect = (-1.7, 1.7, -1.7, 1.7);
    slab(b, int, rect.0, rect.1, rect.2, rect.3, y0);
    // Rampa lungo la parete destra, verso il fondo: il primo gradino fa da pianerottolo fino al
    // muro di facciata.
    let (tx0, tx1) = (0.9, 1.7);
    let n = 11;
    let rise = (y1 - y0) / n as f32;
    let start = 1.45;
    let end = start - n as f32 * RUN;
    for k in 0..n {
        let zb = if k == 0 {
            rect.3
        } else {
            start - k as f32 * RUN
        };
        let za = start - (k + 1) as f32 * RUN;
        if k == 0 {
            step(b, int, tx0, tx1, za, zb, y0, y0 + rise);
        } else {
            step_visual(b, int, tx0, tx1, za, zb, y0, y0 + (k + 1) as f32 * rise);
        }
    }
    let cx = (tx0 + tx1) / 2.0;
    ramp(
        int,
        Vec3::new(cx, y0 + rise / 2.0, start),
        Vec3::new(cx, y1, end),
        tx1 - tx0,
    );
    slab_with_hole(b, int, rect, (tx0, tx1, end, start), y1);
    // Percorso: dal pianerottolo ai piedi della rampa, su fino al primo piano, lungo il fondo fino
    // all'ingresso della chiocciola (angolo di fondo a sinistra).
    int.routes.push(vec![
        Vec3::new(cx, y0, start),
        Vec3::new(cx, y1, end),
        Vec3::new(cx, y1, -1.42),
        Vec3::new(-0.73, y1, -1.42),
        Vec3::new(-0.73, y1, -0.73),
    ]);

    // Alloggio: i mobili lasciano libero il passaggio dalla porta alla rampa.
    let room = Room {
        x0: -1.6,
        x1: 0.85,
        z0: -1.6,
        z1: 1.6,
        y: y0,
        floor: 0,
        back_z: rect.2,
        back_x: 0.85,
    };
    bed(b, int, &room, -1.12, -0.6, Vec3::NEG_Z, 2);
    shelf(b, int, -1.1, 1.5, y0, 1.0, -1.0);
    table(b, int, 0.55, 0.4, y0, 0.6, 0.6);
    stool(b, 0.55, -0.25, y0);
    crate_box(b, int, 0.55, -1.3, y0, 0.5);
    barrel(b, int, -0.2, -1.3, y0);

    // Ripostiglio al primo piano, lungo il fronte (fuori dal giro basso della chiocciola).
    chest(b, int, 0.0, 1.42, y1);

    // Chiocciola nel pozzo centrale, fino alla stanza della lanterna: l'ultimo gradino è
    // nell'angolo fronte-sinistra (cella 9 del giro), davanti all'uscita.
    let shaft = (-1.13, 1.13, -1.13, 1.13);
    let holes = square_helix_ending(
        b,
        int,
        shaft,
        y1,
        top,
        0.8,
        Some(9),
        Some(crate::buildings::LIGHTHOUSE_HELIX_FIRST),
    );
    slab_with_holes(b, int, (-1.15, 1.15, -1.15, 1.15), &holes, top);
}

/// Navata della chiesa: panche e altare.
pub(crate) fn furnish_church(b: &mut B, int: &mut Interior, r: &Room) {
    let y = r.y;
    for row in 0..5 {
        let z = r.z(0.32) + row as f32 * 1.35;
        for side in [-1.0f32, 1.0] {
            solid(
                b,
                int,
                Vec3::new(side * 1.75, y + 0.23, z),
                Vec3::new(2.3, 0.46, 0.35),
                WOOD_DARK,
            );
            b.cuboid_c(
                Vec3::new(side * 1.75, y + 0.68, z + 0.16),
                Vec3::new(2.3, 0.5, 0.05),
                WOOD_DARK,
            );
        }
    }
    solid(
        b,
        int,
        Vec3::new(0.0, y + 0.5, r.z0 + 0.9),
        Vec3::new(2.0, 1.0, 0.9),
        STONE_FIRE,
    );
    b.cuboid_c(
        Vec3::new(0.0, y + 1.5, r.z0 + 0.5),
        Vec3::new(0.12, 1.1, 0.12),
        WOOD_DARK,
    );
    b.cuboid_c(
        Vec3::new(0.0, y + 1.72, r.z0 + 0.5),
        Vec3::new(0.7, 0.12, 0.12),
        WOOD_DARK,
    );
    // Il baule della sacrestia, accanto all'altare: dentro le pagine antiche (ADR 0045).
    chest(b, int, r.x1 - 0.7, r.z0 + 0.6, y);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn top_of(int: &Interior) -> f32 {
        int.ground
            .iter()
            .map(|(c, s)| c.y + s.y / 2.0)
            .fold(f32::MIN, f32::max)
    }

    #[test]
    fn stairs_stay_under_the_step_limit_and_reach_the_top() {
        let mut b = B::default();
        let mut int = Interior::default();
        let ys = [0.42, 2.92, 5.42, 7.94];
        floors_and_stairs(&mut b, &mut int, (-3.28, 3.28, -2.78, 2.78), &ys, 1.84);
        assert!((top_of(&int) - 7.94).abs() < 1e-3);
        // Ogni rampa sale di poco più dell'alzata di un gradino ogni pedata.
        assert_eq!(int.flights.len(), 3);
        for (_, rot, size) in &int.flights {
            let slope = (*rot * Vec3::X).y.abs();
            assert!(slope < 0.8, "pendenza {slope}");
            assert!(size.z >= STAIR_WIDTH - 0.01);
        }
    }

    #[test]
    fn flights_do_not_overlap_on_the_back_wall() {
        let mut b = B::default();
        let mut int = Interior::default();
        let ys = [0.42, 2.92, 5.42, 7.94];
        let layout = floors_and_stairs(&mut b, &mut int, (-3.28, 3.28, -2.78, 2.78), &ys, 1.84);
        // La prima rampa finisce prima che inizi la seconda, che scende dalla destra.
        assert!(
            layout.back_x <= 3.28 - LANE - 2.43 + 1e-3,
            "{}",
            layout.back_x
        );
        assert!(layout.top_x0 > layout.back_x);
    }

    #[test]
    fn home_floors_register_beds() {
        let mut b = B::default();
        let mut int = Interior::default();
        let room = Room {
            x0: -3.0,
            x1: 3.0,
            z0: -1.0,
            z1: 2.5,
            y: 2.9,
            floor: 1,
            back_z: -2.3,
            back_x: 0.0,
        };
        furnish(&mut b, &mut int, "casa-media", &room, 1, 3);
        assert_eq!(int.beds.len(), 2);
        furnish(&mut b, &mut int, "caserma", &room, 2, 3);
        assert_eq!(int.beds.len(), 6);
    }

    #[test]
    fn helix_reaches_the_top_with_headroom_between_laps() {
        let mut b = B::default();
        let mut int = Interior::default();
        let _ = square_helix(&mut b, &mut int, (-1.45, 1.45, 3.65, 6.75), 0.42, 8.0, 0.8);
        assert!((top_of(&int).max(ramp_top(&int)) - 8.0).abs() < 1e-3);
    }

    /// Quota più alta raggiunta dalle scale.
    fn ramp_top(int: &Interior) -> f32 {
        int.flights
            .iter()
            .map(|(c, rot, s)| {
                let x = *rot * Vec3::X;
                let n = *rot * Vec3::Y;
                (*c + n * (s.y / 2.0) + x * (s.x / 2.0))
                    .y
                    .max((*c + n * (s.y / 2.0) - x * (s.x / 2.0)).y)
            })
            .fold(f32::MIN, f32::max)
    }
}
