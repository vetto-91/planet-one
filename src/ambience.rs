//! Suoni d'ambiente, tutti sintetizzati in locale (nessun file audio), ADR 0028.
//!
//! - Anelli continui con volume secondo il luogo: onde, ruscello, grilli, brusio della piazza,
//!   vento in quota.
//! - Suoni sparsi a caso: uccelli di giorno, gabbiani vicino al mare.
//! - Passi del giocatore secondo la superficie, misurati dallo spazio percorso.
//!
//! Tutto segue il volume «Ambiente» e si abbassa al coperto e mentre parla un personaggio.

use crate::AppState;
use crate::audio::{AudioSettings, MusicDuck};
use crate::daynight::{GameClock, Season};
use crate::player::{GroundedState, Player};
use crate::shell::Cheats;
use crate::terrain::{SEA_LEVEL, Surface, TerrainField};
use crate::village::VillageInfo;
use crate::weather::{Noise, RATE, WeatherState, make_loop, to_wav};
use one_engine::audio::{AudioSink, AudioSource, Volume};
use one_engine::prelude::*;
use std::f32::consts::{PI, TAU};

/// Oltre questa distanza (m) la riva non si sente.
const WAVES_RANGE: f32 = 75.0;
const STREAM_RANGE: f32 = 18.0;
const MARKET_RANGE: f32 = 22.0;
/// Quota (m) da cui il vento d'altura comincia a farsi sentire (vette e cima del faro).
const WIND_ALTITUDE: f32 = 22.0;
const WALK_STRIDE: f32 = 1.5;
const RUN_STRIDE: f32 = 2.3;
/// Velocità (m/s) oltre la quale il passo è di corsa.
const RUN_SPEED: f32 = 4.2;
/// Secondi in cui i volumi raggiungono il nuovo livello.
const FADE_RATE: f32 = 1.5;
/// Metà altezza della capsula: il centro del giocatore sta così sopra i piedi.
const FEET_BELOW_CENTER: f32 = 0.85;

/// Anelli continui.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Bed {
    Waves,
    Stream,
    Crickets,
    Market,
    HighWind,
}

const BEDS: [(Bed, f32); 5] = [
    (Bed::Waves, 0.52),
    (Bed::Stream, 0.30),
    (Bed::Crickets, 0.26),
    // Registrazione vera (picchi a 0 dB, media −16 dB): brusio discreto confinato alla piazza.
    (Bed::Market, 0.18),
    (Bed::HighWind, 0.26),
];

#[derive(Component)]
struct AmbientLoop {
    bed: Bed,
    gain: f32,
    level: f32,
}

/// Oggetto o struttura fatta di pietra o roccia naturale (massi erratici, grotte, rovine, faro,
/// chiesa, pozzi): camminandoci o atterrandoci sopra suona sempre [`Surface::Stone`] invece del legno.
#[derive(Component, Clone, Copy, Default)]
pub struct StoneSurface;

/// Campioni pronti e dati del luogo.
#[derive(Resource)]
pub struct AmbienceSounds {
    birds: Vec<Handle<AudioSource>>,
    gulls: Vec<Handle<AudioSource>>,
    /// Tre varianti di passo per ogni superficie, nell'ordine di [`Surface::ALL`].
    steps: Vec<Vec<Handle<AudioSource>>>,
    /// Tre varianti di atterraggio dal salto per ogni superficie, nell'ordine di [`Surface::ALL`].
    lands: Vec<Vec<Handle<AudioSource>>>,
    splash: Handle<AudioSource>,
    fish: Handle<AudioSource>,
}

// --- Sintesi -----------------------------------------------------------------------------------

/// Onde: tre frangenti in 12 s, ognuno con salita, schianto e lunga schiuma che si ritira, su un
/// brontolio grave continuo. Ciclo di 12 s.
pub fn synth_waves() -> Vec<u8> {
    let n = RATE as usize * 12;
    let c = RATE as usize / 2;
    let mut rng = Noise(0x51A5_EA11);
    let (mut lo, mut mid, mut hi) = (0.0f32, 0.0f32, 0.0f32);
    let mut buf = Vec::with_capacity(n + c);
    // Istanti dei frangenti (s) e loro forza.
    let waves = [(1.2f32, 1.0f32), (5.3, 0.75), (8.9, 0.9)];
    for i in 0..(n + c) {
        let t = i as f32 / RATE as f32;
        let w = rng.next();
        lo += (w - lo) * 0.02;
        mid += (w - mid) * 0.12;
        hi += (w - hi) * 0.4;
        let mut foam = 0.0f32;
        for (t0, force) in waves {
            // Il ciclo si richiude: l'ultima onda finisce dentro l'inizio.
            for shift in [0.0f32, 12.0] {
                let d = t - t0 + shift;
                let env = if d < 0.0 {
                    0.0
                } else if d < 1.4 {
                    (d / 1.4).powi(2)
                } else {
                    (-(d - 1.4) * 0.75).exp()
                };
                foam += env * force;
            }
        }
        let rumble = lo * 3.0 * (0.45 + 0.25 * (t * TAU / 6.0).sin());
        buf.push(rumble + (mid * 1.3 + (hi - mid) * 0.5) * foam * 0.9);
    }
    to_wav(&make_loop(&buf, n), 0.65)
}

/// Schizzo di chi entra in acqua: scroscio breve con bolle.
pub fn synth_splash() -> Vec<u8> {
    let n = (RATE as f32 * 0.75) as usize;
    let mut rng = Noise(0x5B1A_5521);
    let (mut a, mut b) = (0.0f32, 0.0f32);
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let t = i as f32 / RATE as f32;
        let w = rng.next();
        a += (w - a) * 0.35;
        b += (w - b) * 0.06;
        let env = (t * 90.0).min(1.0) * (-t * 5.5).exp();
        let bubble = (TAU * (380.0 * t + 1400.0 * t * t)).sin() * (-t * 16.0).exp();
        out.push((a - b) * env + bubble * 0.35);
    }
    to_wav(&out, 0.8)
}

/// Pesce che guizza fuori e rientra: due «plop» ravvicinati.
pub fn synth_fish() -> Vec<u8> {
    let n = (RATE as f32 * 0.5) as usize;
    let mut rng = Noise(0xF15_C0DE);
    let mut out = vec![0.0f32; n];
    for (start, f0) in [(0.0f32, 520.0f32), (0.13, 330.0)] {
        let s0 = (start * RATE as f32) as usize;
        for k in 0..(RATE as f32 * 0.22) as usize {
            if s0 + k >= n {
                break;
            }
            let t = k as f32 / RATE as f32;
            let tone = (TAU * (f0 * t + 1700.0 * t * t)).sin() * (-t * 26.0).exp();
            out[s0 + k] += tone * 0.7 + rng.next() * (-t * 60.0).exp() * 0.25;
        }
    }
    to_wav(&out, 0.7)
}

/// Ruscello: fruscio medio con bollicine che salgono di tono. Ciclo di 8 s.
pub fn synth_stream() -> Vec<u8> {
    let n = RATE as usize * 8;
    let c = RATE as usize / 2;
    let mut rng = Noise(0x0B0B_1E55);
    let (mut a, mut b) = (0.0f32, 0.0f32);
    let mut buf = vec![0.0f32; n + c];
    for s in buf.iter_mut() {
        let w = rng.next();
        a += (w - a) * 0.28;
        b += (w - b) * 0.05;
        *s = (a - b) * 0.45;
    }
    let mut at = 0usize;
    while at < n + c {
        let f = 450.0 + (rng.next() + 1.0) * 550.0;
        let amp = 0.2 + (rng.next() + 1.0) * 0.2;
        let len = (RATE as f32 * 0.05) as usize;
        for k in 0..len.min(n + c - at) {
            let t = k as f32 / RATE as f32;
            buf[at + k] += (TAU * (f * t + 2600.0 * t * t)).sin() * amp * (-t * 70.0).exp();
        }
        at += (RATE as f32 * (0.012 + (rng.next() + 1.0) * 0.03)) as usize;
    }
    to_wav(&make_loop(&buf, n), 0.55)
}

/// Sorgente: acqua che gorgoglia fra le pietre, bolle grosse e basse che salgono di tono sopra un
/// fruscio cupo. Ciclo di 6 s.
pub fn synth_spring() -> Vec<u8> {
    let n = RATE as usize * 6;
    let c = RATE as usize / 2;
    let mut rng = Noise(0x5106_7E55);
    let (mut a, mut b) = (0.0f32, 0.0f32);
    let mut buf = vec![0.0f32; n + c];
    for s in buf.iter_mut() {
        let w = rng.next();
        a += (w - a) * 0.12;
        b += (w - b) * 0.02;
        *s = (a - b) * 0.35;
    }
    let mut at = 0usize;
    while at < n + c {
        // Bolle a grappoli: ogni tanto una pausa più lunga.
        let f = 160.0 + (rng.next() + 1.0) * 220.0;
        let amp = 0.25 + (rng.next() + 1.0) * 0.25;
        let len = (RATE as f32 * 0.09) as usize;
        for k in 0..len.min(n + c - at) {
            let t = k as f32 / RATE as f32;
            buf[at + k] += (TAU * (f * t + 1400.0 * t * t)).sin() * amp * (-t * 38.0).exp();
        }
        let gap = if rng.next() > 0.6 { 0.18 } else { 0.03 };
        at += (RATE as f32 * (gap + (rng.next() + 1.0) * 0.04)) as usize;
    }
    to_wav(&make_loop(&buf, n), 0.6)
}

/// Fuoco di legna: il rombo cupo della fiamma, un fruscio leggero e gli schiocchi del legno che
/// arde (piccoli e fitti, ogni tanto uno grosso). Ciclo di 7 s.
pub fn synth_fire() -> Vec<u8> {
    let n = RATE as usize * 7;
    let c = RATE as usize / 2;
    let mut rng = Noise(0x0F1E_C0A1);
    let (mut lo, mut mid, mut flick) = (0.0f32, 0.0f32, 0.0f32);
    let mut buf = vec![0.0f32; n + c];
    for (i, s) in buf.iter_mut().enumerate() {
        let w = rng.next();
        lo += (w - lo) * 0.015;
        mid += (w - mid) * 0.2;
        // La fiamma respira: il rombo sale e scende lento.
        flick += ((rng.next() * 0.5 + 0.5) - flick) * 0.0004;
        let t = i as f32 / RATE as f32;
        let breath = 0.75 + 0.25 * (TAU * 0.4 * t).sin() * flick.max(0.2);
        *s = lo * 1.6 * breath + (w - mid) * 0.05;
    }
    let mut at = 0usize;
    while at < n + c {
        let big = rng.next() > 0.82;
        let len = (RATE as f32 * if big { 0.03 } else { 0.008 }) as usize;
        let amp = if big {
            0.9
        } else {
            0.25 + (rng.next() + 1.0) * 0.15
        };
        let decay = if big { 140.0 } else { 600.0 };
        for k in 0..len.min(n + c - at) {
            let t = k as f32 / RATE as f32;
            buf[at + k] += rng.next() * amp * (-t * decay).exp();
        }
        // Schiocchi a grappoli: fitti, poi una pausa.
        let gap = if rng.next() > 0.7 { 0.25 } else { 0.02 };
        at += (RATE as f32 * (gap + (rng.next() + 1.0) * 0.05)) as usize;
    }
    to_wav(&make_loop(&buf, n), 0.6)
}

/// Grilli: tre insetti con ritmo diverso, sugli stessi 6 s così il ciclo non ha cuciture.
pub fn synth_crickets() -> Vec<u8> {
    let n = RATE as usize * 6;
    let mut buf = vec![0.0f32; n];
    let singers = [
        (4300.0f32, 15usize, 3usize, 1.0f32, 0.0f32),
        (4700.0, 12, 4, 0.7, 0.13),
        (3900.0, 18, 2, 0.6, 0.37),
    ];
    let pulse = (RATE as f32 * 0.024) as usize;
    for (freq, chirps, pulses, gain, phase) in singers {
        for k in 0..chirps {
            let start = (k as f32 + phase) / chirps as f32 * n as f32;
            for p in 0..pulses {
                let at = start as usize + p * (RATE as f32 * 0.04) as usize;
                for j in 0..pulse {
                    let t = j as f32 / RATE as f32;
                    let env = (j as f32 / pulse as f32 * PI).sin();
                    buf[(at + j) % n] += (TAU * freq * t).sin() * env * gain;
                }
            }
        }
    }
    to_wav(&buf, 0.5)
}

/// Canto di un uccello: qualche nota che sale o scende, a volte trillata.
pub fn synth_bird(seed: u32) -> Vec<u8> {
    let mut rng = Noise(seed | 1);
    let mut uniform = move || (rng.next() + 1.0) * 0.5;
    let base = 2300.0 + uniform() * 2600.0;
    let trill = uniform() > 0.5;
    let trill_hz = 28.0 + uniform() * 24.0;
    let mut out = Vec::new();
    for _ in 0..3 + (uniform() * 5.0) as usize {
        let f0 = base * (0.85 + uniform() * 0.4);
        let sweep = (uniform() - 0.5) * 0.7;
        let len = (RATE as f32 * (0.05 + uniform() * 0.1)) as usize;
        let mut phase = 0.0f32;
        for j in 0..len {
            let x = j as f32 / len as f32;
            phase = (phase + f0 * (1.0 + sweep * x) / RATE as f32).fract();
            let am = if trill {
                0.55 + 0.45 * (TAU * trill_hz * j as f32 / RATE as f32).sin()
            } else {
                1.0
            };
            out.push((TAU * phase).sin() * (x * PI).sin() * am);
        }
        out.extend(std::iter::repeat_n(
            0.0,
            (RATE as f32 * (0.03 + uniform() * 0.08)) as usize,
        ));
    }
    to_wav(&out, 0.7)
}

/// Grido di gabbiano: tre note nasali che scendono.
pub fn synth_gull(seed: u32) -> Vec<u8> {
    let mut rng = Noise(seed | 1);
    let mut uniform = move || (rng.next() + 1.0) * 0.5;
    let mut out = Vec::new();
    let base = 820.0 + uniform() * 260.0;
    let cries = 3 + (uniform() * 2.0) as usize;
    for c in 0..cries {
        let len = (RATE as f32 * (0.26 + uniform() * 0.14)) as usize;
        let drop = 1.0 - c as f32 * 0.07;
        let mut phase = 0.0f32;
        for j in 0..len {
            let x = j as f32 / len as f32;
            // Sale subito e poi cala, come un «kia».
            let f = base * drop * (1.0 + 0.55 * (x * PI).sin().powf(0.5) - 0.3 * x);
            phase = (phase + f / RATE as f32).fract();
            let tone = (TAU * phase).sin()
                + 0.6 * (2.0 * TAU * phase).sin()
                + 0.4 * (3.0 * TAU * phase).sin()
                + 0.2 * (5.0 * TAU * phase).sin();
            let rough = 0.8 + 0.2 * (TAU * 70.0 * j as f32 / RATE as f32).sin();
            out.push(tone * (x * PI).sin().powf(0.4) * rough);
        }
        out.extend(std::iter::repeat_n(0.0, (RATE as f32 * 0.09) as usize));
    }
    to_wav(&out, 0.7)
}

/// Un passo sulla superficie data; `seed` cambia la grana da una variante all'altra.
pub fn synth_step(surface: Surface, seed: u32) -> Vec<u8> {
    let mut rng = Noise(seed.wrapping_mul(2_654_435_761) | 1);
    let dur = match surface {
        Surface::Water => 0.45,
        Surface::Crops => 0.42,
        Surface::Sand | Surface::Snow => 0.26,
        _ => 0.2,
    };
    let n = (RATE as f32 * dur) as usize;
    let (mut lo, mut band, mut mid) = (0.0f32, 0.0f32, 0.0f32);
    let mut grain = 1.0f32;
    // Gocce che ricadono dopo il passo nell'acqua: istante e tono di ognuna.
    let mut drop_rng = Noise(seed.wrapping_mul(7_919).wrapping_add(13) | 1);
    let drops: Vec<(f32, f32)> = (0..4)
        .map(|_| {
            let at = 0.05 + (drop_rng.next() + 1.0) * 0.14;
            let pitch = 1300.0 + (drop_rng.next() + 1.0) * 1000.0;
            (at, pitch)
        })
        .collect();
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let t = i as f32 / RATE as f32;
        let w = rng.next();
        lo += (w - lo) * 0.08;
        band += (w - band) * 0.45;
        mid += (w - mid) * 0.17;
        let hi = band - lo;
        if i % 90 == 0 {
            grain = 0.25 + (rng.next() + 1.0) * 0.5;
        }
        let thud = |f: f32, d: f32| (TAU * f * t).sin() * (-t * d).exp();
        let attack = (t * 500.0).min(1.0);
        let s = match surface {
            // Erba: fili che si piegano sotto il piede, un fruscio breve e acuto (sopra i 2 kHz)
            // con la grana degli steli; del tonfo resta appena un accenno. Prima era rumore
            // medio-basso con un tonfo a 62 Hz: un «tump» sordo che con l'erba non c'entrava.
            Surface::Grass => {
                let swish = (t * 70.0).min(1.0) * (-t * 24.0).exp();
                hi * swish * (0.55 + 0.45 * grain) + thud(80.0, 40.0) * 0.04
            }
            // Steli di grano o ortaggi: fruscio lungo e secco che sfrega sulle gambe.
            Surface::Crops => {
                let swish = (t * 18.0).min(1.0) * (-t * 4.0).exp();
                (hi * 1.2 + mid * 0.8) * swish * (0.55 + 0.45 * grain)
            }
            Surface::Dirt => lo * 2.2 * (-t * 30.0).exp() + thud(95.0, 38.0) * 0.5,
            Surface::Sand => hi * grain * (-t * 14.0).exp() * 0.7 + lo * (-t * 26.0).exp(),
            Surface::Snow => hi * grain * grain * (-t * 11.0).exp() * 0.9,
            Surface::Stone => {
                hi * (-t * 85.0).exp() * 0.9 + thud(150.0, 60.0) * 0.45 + thud(1250.0, 130.0) * 0.2
            }
            Surface::Wood => {
                thud(210.0, 20.0) * 0.8
                    + thud(430.0, 34.0) * 0.5
                    + thud(95.0, 16.0) * 0.4
                    + hi * (-t * 140.0).exp() * 0.5
            }
            // Acqua bassa: lo sciabordio del piede che entra e di quello che esce (rumore grave),
            // un fruscio di schizzi e qualche goccia che ricade. Prima era un «bloop» che saliva di
            // tono e sembrava un incantesimo (segnalazioni 2026-11-18_23-14-37, 2026-11-19_21-46-59).
            Surface::Water => {
                let slosh = |t0: f32| {
                    let x = t - t0;
                    if x < 0.0 {
                        0.0
                    } else {
                        (x * 40.0).min(1.0) * (-x * 9.0).exp()
                    }
                };
                let body = (mid * 1.4 + lo * 1.6) * (slosh(0.0) + 0.6 * slosh(0.13));
                let fizz = hi * (t * 60.0).min(1.0) * (-t * 16.0).exp() * 0.35;
                let drip: f32 = drops
                    .iter()
                    .filter(|(at, _)| t > *at)
                    .map(|(at, f)| {
                        let x = t - at;
                        (TAU * f * x * (1.0 + 1.5 * x)).sin() * (-x * 70.0).exp() * 0.22
                    })
                    .sum();
                body + fizz + drip
            }
        };
        out.push(s * attack);
    }
    to_wav(&out, step_peak(surface))
}

/// Picco di un passo per superficie (`to_wav` porta ogni passo a questo picco): l'erba è
/// soffice e si sente meno della pietra o del legno.
fn step_peak(surface: Surface) -> f32 {
    match surface {
        Surface::Grass => 0.4,
        _ => 0.75,
    }
}

/// Picco di un atterraggio dal salto per superficie.
fn land_peak(surface: Surface) -> f32 {
    match surface {
        Surface::Grass => 0.58,
        Surface::Crops => 0.68,
        Surface::Sand | Surface::Snow => 0.76,
        Surface::Dirt => 0.82,
        Surface::Wood => 0.86,
        Surface::Stone | Surface::Water => 0.88,
    }
}

/// Impatto a due piedi all'atterraggio da un salto sulla superficie data: timbro fisico, durata e
/// coda granulare/risonante nettamente diversi per ciascuno degli otto materiali.
pub fn synth_land(surface: Surface, seed: u32) -> Vec<u8> {
    let mut rng = Noise(seed.wrapping_mul(1_597_334_677).wrapping_add(0xA77E) | 1);
    let dur = match surface {
        Surface::Water => 0.64,
        Surface::Crops => 0.52,
        Surface::Sand | Surface::Snow | Surface::Dirt => 0.36,
        Surface::Wood => 0.34,
        Surface::Grass | Surface::Stone => 0.28,
    };
    let n = (RATE as f32 * dur) as usize;
    // Il secondo piede poggia ~34–48 ms dopo il primo, come in un vero atterraggio umano.
    let mut timing_rng = Noise(seed.wrapping_mul(31_337) | 1);
    let t2 = 0.034 + (timing_rng.next() + 1.0) * 0.007;

    let mut scatter_rng = Noise(seed.wrapping_mul(9_973).wrapping_add(29) | 1);
    let pebbles: Vec<(f32, f32, f32)> = (0..7)
        .map(|k| {
            let at = 0.045 + k as f32 * 0.032 + (scatter_rng.next() + 1.0) * 0.014;
            let freq = 1350.0 + (scatter_rng.next() + 1.0) * 1450.0;
            let amp = 0.14 + (scatter_rng.next() + 1.0) * 0.10;
            (at, freq, amp)
        })
        .collect();

    let (mut lo, mut mid, mut band) = (0.0f32, 0.0f32, 0.0f32);
    let mut grain = 1.0f32;
    let mut out = Vec::with_capacity(n);

    for i in 0..n {
        let t = i as f32 / RATE as f32;
        let w = rng.next();
        lo += (w - lo) * 0.065;
        mid += (w - mid) * 0.18;
        band += (w - band) * 0.48;
        let hi = band - mid;
        if i % 72 == 0 {
            grain = 0.30 + (rng.next() + 1.0) * 0.55;
        }
        let hit = |dt: f32, f: f32, dec: f32| -> f32 {
            if dt < 0.0 {
                0.0
            } else {
                (TAU * f * dt).sin() * (-dt * dec).exp()
            }
        };
        let env2 = |dt: f32, atk: f32, dec: f32| -> f32 {
            if dt < 0.0 {
                0.0
            } else {
                (dt * atk).min(1.0) * (-dt * dec).exp()
            }
        };
        let d2 = t - t2;
        let attack = (t * 600.0).min(1.0);

        let s = match surface {
            // Erba: doppio fruscio erboso pieno di steli schiacciati e lieve cedimento elastico della zolla.
            Surface::Grass => {
                let burst = env2(t, 95.0, 18.0) + 0.82 * env2(d2, 85.0, 15.0);
                let turf = hit(t, 128.0, 34.0) * 0.10 + hit(d2, 118.0, 32.0) * 0.08;
                (hi * 1.15 + (mid - lo) * 0.45) * burst * (0.55 + 0.45 * grain) + turf
            }
            // Campi coltivati / grano: ampia cascata secca di steli e spighe smossi da entrambe le gambe.
            Surface::Crops => {
                let stalks = env2(t, 28.0, 4.8) + 0.75 * env2(d2, 22.0, 4.2);
                let snap = if i % 420 < 10 {
                    hi * (-t * 7.0).exp() * 0.75
                } else {
                    0.0
                };
                (hi * 1.25 + mid * 0.75) * stalks * (0.50 + 0.50 * grain)
                    + snap
                    + hit(t, 105.0, 32.0) * 0.14
            }
            // Terra battuta: doppio tonfo asciutto e compatto seguito da ghiaietto che rotola via.
            Surface::Dirt => {
                let earth = (lo * 2.1 + mid * 0.7)
                    * (env2(t, 160.0, 24.0) + 0.8 * env2(d2, 150.0, 22.0))
                    + hit(t, 88.0, 30.0) * 0.58
                    + hit(d2, 96.0, 32.0) * 0.48;
                let grit: f32 = pebbles
                    .iter()
                    .take(5)
                    .filter(|(at, _, _)| t >= *at)
                    .map(|(at, f, a)| {
                        let x = t - *at;
                        (hi * 0.8 + (TAU * *f * x).sin() * 0.5) * (-x * 110.0).exp() * *a
                    })
                    .sum();
                earth + grit
            }
            // Sabbia: compressione soffice e lungo spostamento granulare dei grani di quarzo (nessun clic duro).
            Surface::Sand => {
                let shift = env2(t, 65.0, 10.5) + 0.88 * env2(d2, 55.0, 9.2);
                let slide = env2(t - 0.06, 20.0, 8.5) * 0.55;
                let grains = (hi * 0.92 + (mid - lo) * 0.65) * (0.48 + 0.52 * grain);
                grains * (shift + slide) + lo * env2(t, 90.0, 24.0) * 0.55
            }
            // Neve: tipico scricchiolio cristallino compresso («crunch» modulato sui medio-alti) e tonfo ovattato.
            Surface::Snow => {
                let pack = env2(t, 80.0, 9.5) + 0.85 * env2(d2, 75.0, 9.0);
                let creak_mod = 0.55 + 0.45 * (TAU * (42.0 + 18.0 * grain) * t).sin();
                let crystal = (hi * 1.05 + (TAU * 980.0 * t + mid * 3.2).sin() * 0.24)
                    * grain
                    * creak_mod
                    * pack;
                crystal + lo * env2(t, 70.0, 28.0) * 0.35
            }
            // Pietra / roccia viva / selciato: schiaffo secco e minerale della suola sulla roccia + schegge che tintinnano.
            Surface::Stone => {
                let slap1 = hi * env2(t, 450.0, 75.0) * 1.25
                    + hit(t, 1680.0, 125.0) * 0.42
                    + hit(t, 620.0, 95.0) * 0.36
                    + hit(t, 175.0, 58.0) * 0.38;
                let slap2 = hi * env2(d2, 420.0, 70.0) * 1.05
                    + hit(d2, 1840.0, 130.0) * 0.35
                    + hit(d2, 690.0, 95.0) * 0.30
                    + hit(d2, 185.0, 60.0) * 0.30;
                let chips: f32 = pebbles
                    .iter()
                    .filter(|(at, _, _)| t >= *at)
                    .map(|(at, f, a)| {
                        let x = t - *at;
                        ((TAU * (*f * 1.35) * x).sin() * 0.7 + hi * 0.5) * (-x * 155.0).exp() * *a
                    })
                    .sum();
                slap1 + slap2 + chips
            }
            // Legno (moli, ponti, pavimenti): risonanza cava delle assi che flettono e scricchiolano!
            Surface::Wood => {
                let boom1 = hit(t, 82.0, 13.0) * 0.65
                    + hit(t, 192.0, 17.0) * 0.80
                    + hit(t, 388.0, 26.0) * 0.48
                    + mid * env2(t, 280.0, 48.0) * 0.55;
                let boom2 = hit(d2, 86.0, 14.0) * 0.55
                    + hit(d2, 204.0, 18.0) * 0.68
                    + hit(d2, 415.0, 28.0) * 0.40
                    + mid * env2(d2, 250.0, 45.0) * 0.45;
                let creak = if t > 0.05 {
                    let x = t - 0.05;
                    (TAU * (310.0 - 70.0 * x) * x).sin() * env2(x, 25.0, 14.0) * 0.20
                } else {
                    0.0
                };
                boom1 + boom2 + creak
            }
            // Acqua: grande tuffo e spruzzo a due piedi con bolle e gocce che ricadono.
            Surface::Water => {
                let plunge =
                    (lo * 1.8 + mid * 1.5) * (env2(t, 75.0, 7.5) + 0.75 * env2(d2, 65.0, 6.8));
                let spray = hi * (env2(t, 110.0, 9.5) + 0.6 * env2(d2, 90.0, 8.5)) * 0.68;
                let drips: f32 = pebbles
                    .iter()
                    .filter(|(at, _, _)| t >= *at + 0.05)
                    .map(|(at, f, a)| {
                        let x = t - (*at + 0.05);
                        (TAU * (*f * 0.85) * x * (1.0 + 1.8 * x)).sin()
                            * (-x * 65.0).exp()
                            * (*a * 1.3)
                    })
                    .sum();
                plunge + spray + drips
            }
        };
        out.push(s * attack);
    }
    to_wav(&out, land_peak(surface))
}

// --- Regole sui livelli ------------------------------------------------------------------------

/// Quanta luce c'è, 0 di notte e 1 di giorno, con tre quarti d'ora di passaggio.
pub fn daylight(hour: f32, sunrise: f32, sunset: f32) -> f32 {
    let up = ((hour - sunrise) / 0.75 + 0.5).clamp(0.0, 1.0);
    let down = ((sunset - hour) / 0.75 + 0.5).clamp(0.0, 1.0);
    up.min(down)
}

/// Attività degli uccelli: più forte all'alba, zitti con la pioggia e d'inverno più radi.
pub fn birds_level(hour: f32, sunrise: f32, sunset: f32, rain: f32, season: Season) -> f32 {
    let dawn = 1.0 + 0.6 * (1.0 - ((hour - sunrise - 0.75).abs() / 1.5).min(1.0));
    let year = match season {
        Season::Spring => 1.0,
        Season::Summer => 0.85,
        Season::Autumn => 0.55,
        Season::Winter => 0.25,
    };
    daylight(hour, sunrise, sunset) * dawn * year * (1.0 - rain * 1.4).max(0.0)
}

/// I grilli cantano nelle notti tiepide e asciutte.
pub fn crickets_level(light: f32, temp: f32, rain: f32, snow: f32) -> f32 {
    (1.0 - light)
        * ((temp - 9.0) / 7.0).clamp(0.0, 1.0)
        * (1.0 - rain * 2.0).max(0.0)
        * (1.0 - snow * 3.0).max(0.0)
}

/// Volume di una sorgente a distanza `d` con portata `range`.
pub fn falloff(d: f32, range: f32) -> f32 {
    let x = (1.0 - d / range).clamp(0.0, 1.0);
    x * x
}

/// Il brusio in piazza c'è dalle 8 alle 19 e cala con il maltempo.
pub fn market_level(d: f32, hour: f32, rain: f32) -> f32 {
    let open = ((hour - 7.5).min(19.5 - hour) * 2.0).clamp(0.0, 1.0);
    open * falloff(d, MARKET_RANGE) * (1.0 - rain * 1.2).max(0.1)
}

/// Ultima superficie dei passi (0 = nessun passo ancora), per lo stato del pilota automatico.
static LAST_STEP: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

/// Nome dell'ultima superficie calpestata («Grass», «Water»…; vuoto prima del primo passo).
pub fn last_step() -> String {
    match LAST_STEP.load(std::sync::atomic::Ordering::Relaxed) {
        0 => String::new(),
        n => format!("{:?}", Surface::ALL[(n - 1) as usize]),
    }
}

/// Superficie sotto i piedi: `feet` è la quota del giocatore, `at_sea` dice se il punto è sul
/// mare aperto. Una conca dell'entroterra più bassa del mare (il fossato fuori dalle mura) resta
/// erba: conta la maschera del mare, non la quota.
/// `on_deck`: sotto i piedi c'è un oggetto solido (assi del molo, barca, ponte), non il terreno.
pub fn step_surface(
    ground: Surface,
    feet: f32,
    terrain_y: f32,
    at_sea: bool,
    on_wall: bool,
    snow: f32,
    on_deck: bool,
) -> Surface {
    if at_sea && terrain_y < SEA_LEVEL {
        // Sopra il mare si sta su un molo o si è in acqua bassa. Le assi in fondo al molo stanno
        // poco sopra l'acqua: prima lì si sentiva l'acqua (segnalazione 2026-11-18_23-14-37).
        return if on_deck || feet > SEA_LEVEL + 0.7 {
            Surface::Wood
        } else {
            Surface::Water
        };
    }
    if feet > terrain_y + 0.25 {
        return if on_wall {
            Surface::Stone
        } else {
            Surface::Wood
        };
    }
    if snow > 0.35 && matches!(ground, Surface::Grass | Surface::Dirt | Surface::Sand) {
        return Surface::Snow;
    }
    ground
}

// --- Sistemi -----------------------------------------------------------------------------------

/// Brusio del mercato: la registrazione «Vita tra i banchi» dell'autore del gioco, in ciclo
/// (160 s, coda e inizio sfumati l'una nell'altro). Beta v0.0.63, n. 35.
pub const MARKET_FILE: &str = "audio/ambience/vita_tra_i_banchi.ogg";

fn setup(
    mut commands: Commands,
    mut sources: ResMut<Assets<AudioSource>>,
    asset_server: Res<AssetServer>,
) {
    let mut add = |bytes: Vec<u8>| {
        sources.add(AudioSource {
            bytes: bytes.into(),
        })
    };
    let beds = [
        add(synth_waves()),
        add(synth_stream()),
        add(synth_crickets()),
        asset_server.load(MARKET_FILE),
        add(crate::weather::synth_wind()),
    ];
    let birds = (0..6).map(|i| add(synth_bird(0xB1D0 + i * 977))).collect();
    let gulls = (0..3).map(|i| add(synth_gull(0x6A11 + i * 613))).collect();
    let steps = Surface::ALL
        .iter()
        .map(|s| (0..3).map(|i| add(synth_step(*s, i + 1))).collect())
        .collect();
    let lands = Surface::ALL
        .iter()
        .map(|s| (0..3).map(|i| add(synth_land(*s, i + 1))).collect())
        .collect();
    for ((bed, gain), handle) in BEDS.into_iter().zip(beds) {
        commands.spawn((
            AmbientLoop {
                bed,
                gain,
                level: 0.0,
            },
            AudioPlayer::new(handle),
            PlaybackSettings::LOOP.with_volume(Volume::Linear(0.0)),
        ));
    }
    let splash = add(synth_splash());
    let fish = add(synth_fish());
    commands.insert_resource(AmbienceSounds {
        birds,
        gulls,
        steps,
        lands,
        splash,
        fish,
    });
}

#[derive(Default)]
struct Scan {
    timer: f32,
    shore: f32,
    water: f32,
    forest: f32,
    bird: f32,
    gull: f32,
    fish: f32,
    logged: [f32; 5],
    rng: u32,
}

impl Scan {
    fn uniform(&mut self) -> f32 {
        if self.rng == 0 {
            self.rng = 0x2545_F491;
        }
        (Noise::step(&mut self.rng) + 1.0) * 0.5
    }
}

/// Sistema: volume degli anelli e suoni sparsi.
#[allow(clippy::too_many_arguments)]
fn update_ambience(
    mut commands: Commands,
    time: Res<Time>,
    state: Res<State<AppState>>,
    clock: Res<GameClock>,
    weather: Res<WeatherState>,
    settings: Res<AudioSettings>,
    duck: Res<MusicDuck>,
    field: Option<Res<TerrainField>>,
    village: Option<Res<VillageInfo>>,
    sounds: Option<Res<AmbienceSounds>>,
    player: Query<&Transform, With<Player>>,
    mut loops: Query<(&mut AmbientLoop, &mut AudioSink)>,
    mut st: Local<Scan>,
) {
    let dt = time.delta_secs();
    let in_world = !matches!(
        state.get(),
        AppState::MainMenu | AppState::Loading | AppState::Resetting
    );
    let (Some(field), Some(sounds), Ok(player)) = (field, sounds, player.single()) else {
        return;
    };
    let p = player.translation;
    let flat = p.xz();
    st.timer -= dt;
    if st.timer <= 0.0 {
        st.timer = 0.25;
        st.shore = field.distance_to_shore(flat);
        st.water = field.distance_to_fresh_water(flat);
        st.forest = crate::water::load_spec_cached()
            .forests
            .iter()
            .map(|f| 1.0 - ((flat.distance(f.center) / f.radius - 0.6) * 2.5).clamp(0.0, 1.0))
            .fold(0.0, f32::max);
    }
    let light = daylight(clock.hour, clock.sunrise, clock.sunset);
    let plaza = village.map_or(f32::MAX, |v| flat.distance(v.spec.plaza));
    // Dentro casa l'esterno si sente molto attutito.
    let inside = 1.0 - 0.88 * weather.sheltered;
    let master = settings.ambient_volume * duck.level * inside;
    let windy = 0.25 + (weather.wind / 10.0).min(1.0);

    let mut targets = [0.0f32; 5];
    if in_world {
        for (slot, (bed, _)) in targets.iter_mut().zip(BEDS) {
            *slot = match bed {
                Bed::Waves => falloff(st.shore, WAVES_RANGE) * (0.7 + 0.5 * windy),
                Bed::Stream => falloff(st.water, STREAM_RANGE),
                Bed::Crickets => {
                    crickets_level(light, weather.temp, weather.rain, weather.snow_cover)
                        * (0.45 + 0.55 * st.forest)
                }
                // Dentro un edificio il brusio dei banchi non entra.
                Bed::Market => {
                    market_level(plaza, clock.hour, weather.rain)
                        * (1.0 - (weather.sheltered * 1.6).clamp(0.0, 1.0))
                }
                Bed::HighWind => {
                    ((p.y - FEET_BELOW_CENTER - WIND_ALTITUDE) / 14.0).clamp(0.0, 1.0) * windy
                }
            };
        }
    }
    let k = 1.0 - (-dt * FADE_RATE).exp();
    for (mut bed, mut sink) in &mut loops {
        let i = BEDS.iter().position(|(b, _)| *b == bed.bed).unwrap_or(0);
        bed.level += (targets[i] - bed.level) * k;
        // Con la testa sott'acqua i suoni di fuori arrivano attutiti (ADR 0067).
        let target = Volume::Linear(master * bed.gain * bed.level * crate::diving::muffle());
        if sink.volume() != target {
            sink.set_volume(target);
        }
    }
    if targets
        .iter()
        .zip(st.logged)
        .any(|(a, b)| (a - b).abs() > 0.2)
    {
        st.logged = targets;
        info!(
            "[AMBIENTE] onde {:.2} ruscello {:.2} grilli {:.2} piazza {:.2} vento {:.2}",
            targets[0], targets[1], targets[2], targets[3], targets[4]
        );
    }
    if !in_world || *state.get() != AppState::Playing {
        return;
    }

    // Uccelli: più fitti nel bosco.
    let birds = birds_level(
        clock.hour,
        clock.sunrise,
        clock.sunset,
        weather.rain,
        clock.date.season(),
    ) * (0.35 + 0.65 * st.forest);
    st.bird -= dt;
    if st.bird <= 0.0 {
        let wait = 1.2 + st.uniform() * 5.0;
        st.bird = wait / (0.35 + birds);
        if birds > 0.03 {
            let i = (st.uniform() * sounds.birds.len() as f32) as usize % sounds.birds.len();
            let loud = 0.25 + st.uniform() * 0.5;
            // Da un albero qualsiasi attorno, a qualche metro d'altezza.
            let at = crate::audio::around(
                player.translation,
                st.uniform() * std::f32::consts::TAU,
                6.0 + st.uniform() * 14.0,
                3.0 + st.uniform() * 5.0,
            );
            commands.spawn((
                AudioPlayer::new(sounds.birds[i].clone()),
                crate::audio::spatial_once(master * birds.min(1.0) * loud * 0.55)
                    .with_speed(0.9 + st.uniform() * 0.25),
                at,
            ));
        }
    }
    // Pesci che guizzano: vicino al laghetto e al ruscello, di giorno.
    st.fish -= dt;
    if st.fish <= 0.0 {
        st.fish = 4.0 + st.uniform() * 8.0;
        let near = falloff(st.water, 18.0) * light;
        if near > 0.05 {
            let at = crate::audio::around(
                player.translation,
                st.uniform() * std::f32::consts::TAU,
                4.0 + st.uniform() * 8.0,
                -0.5,
            );
            commands.spawn((
                AudioPlayer::new(sounds.fish.clone()),
                crate::audio::spatial_once(master * near * 0.8)
                    .with_speed(0.9 + st.uniform() * 0.25),
                at,
            ));
        }
    }
    // Gabbiani: di giorno, vicino alla costa.
    st.gull -= dt;
    if st.gull <= 0.0 {
        st.gull = 3.0 + st.uniform() * 9.0;
        let near = falloff(st.shore, 60.0) * light * (1.0 - weather.rain).max(0.0);
        if near > 0.03 {
            let i = (st.uniform() * sounds.gulls.len() as f32) as usize % sounds.gulls.len();
            let loud = 0.4 + st.uniform() * 0.5;
            // In volo, in alto e più lontani degli uccelli.
            let at = crate::audio::around(
                player.translation,
                st.uniform() * std::f32::consts::TAU,
                15.0 + st.uniform() * 25.0,
                10.0 + st.uniform() * 10.0,
            );
            commands.spawn((
                AudioPlayer::new(sounds.gulls[i].clone()),
                crate::audio::spatial_once(master * near * loud * 0.5)
                    .with_speed(0.92 + st.uniform() * 0.2),
                at,
            ));
        }
    }
}

#[derive(Default)]
struct Steps {
    last: Option<Vec3>,
    walked: f32,
    speed: f32,
    air: f32,
    variant: usize,
    surface: Option<Surface>,
    rng: u32,
}

/// Sistema: passi del giocatore secondo lo spazio percorso e la superficie.
#[allow(clippy::too_many_arguments)]
fn footsteps(
    mut commands: Commands,
    time: Res<Time>,
    settings: Res<AudioSettings>,
    weather: Res<WeatherState>,
    cheats: Res<Cheats>,
    field: Option<Res<TerrainField>>,
    village: Option<Res<VillageInfo>>,
    sounds: Option<Res<AmbienceSounds>>,
    dbg: Res<crate::debug_place::DebugPlace>,
    buildings: Query<(&GlobalTransform, &crate::world_props::BuildingFootprint)>,
    stone_surfaces: Query<(), With<StoneSurface>>,
    player: Query<(Entity, &Transform, &GroundedState), With<Player>>,
    spatial: one_engine::physics::prelude::SpatialQuery,
    mut st: Local<Steps>,
) {
    let (Some(field), Some(sounds), Ok((me, t, grounded))) = (field, sounds, player.single())
    else {
        return;
    };
    let dt = time.delta_secs().max(1e-4);
    let p = t.translation;
    let moved = st.last.map_or(0.0, |l| (p - l).xz().length());
    st.last = Some(p);
    if moved > 4.0 || cheats.noclip {
        // Teletrasporto, ricarica o volo: nessun passo.
        st.walked = 0.0;
        st.air = 0.0;
        return;
    }
    st.speed += (moved / dt - st.speed) * (1.0 - (-dt * 8.0).exp());
    // `grounded.grounded_now` scatta già a 1,50 m (`GROUND_DETECT_DISTANCE`, ~65 cm sopra il suolo!),
    // che prima faceva partire l'atterraggio a mezz'aria classificando ogni terreno come `Wood`!
    // Qui aspettiamo il contatto fisico reale dei piedi col suolo (`ground_dist <= SNAP + 0,08`).
    let touching_ground = grounded.grounded_now
        && !grounded.jumping
        && grounded.ground_dist <= crate::player::GROUND_SNAP_DISTANCE + 0.08;
    let air_before = st.air;
    let landed = touching_ground && air_before > 0.22;
    st.air = if touching_ground { 0.0 } else { st.air + dt };
    if !touching_ground {
        return;
    }
    st.walked += moved;
    let running = st.speed > RUN_SPEED;
    let stride = if running { RUN_STRIDE } else { WALK_STRIDE };
    if st.walked < stride && !landed {
        return;
    }
    st.walked = 0.0;
    let terrain_y = field.height_at(p.x, p.z);
    // Quota reale della superficie toccata dai piedi (dal raycast di `GroundedState`).
    let feet = if grounded.ground_dist.is_finite() {
        (p.y - grounded.ground_dist).min(p.y - FEET_BELOW_CENTER + 0.04)
    } else {
        p.y - FEET_BELOW_CENTER
    };
    // Cosa regge i piedi: un collider sopra il terreno (assi di molo/barca/ponte oppure masso/rovina di pietra).
    let down_hit = spatial.cast_ray(
        p,
        Dir3::NEG_Y,
        FEET_BELOW_CENTER + 0.35,
        true,
        &one_engine::physics::prelude::SpatialQueryFilter::from_excluded_entities([me]),
    );
    let hit_stone_collider = down_hit.is_some_and(|hit| stone_surfaces.contains(hit.entity));
    let on_deck =
        down_hit.is_some_and(|hit| p.y - hit.distance > terrain_y + 0.15 && !hit_stone_collider);
    let on_wall = hit_stone_collider || village.is_some_and(|v| v.in_wall_band(p.xz()));
    let surface = step_surface(
        field.surface_at(p.x, p.z),
        feet,
        terrain_y,
        field.in_sea(p.x, p.z),
        on_wall,
        weather.snow_cover,
        on_deck,
    );
    let surface = if field.in_fresh_water(p.x, p.z) && feet < terrain_y + 0.25 {
        Surface::Water
    } else {
        surface
    };
    // Dentro un edificio si cammina su assi di legno (o su lastricato in pietra in chiesa/faro),
    // anche se il pavimento sta al livello del suolo.
    let inside = !hit_stone_collider
        && buildings.iter().any(|(g, f)| {
            let l = g.affine().inverse().transform_point3(p);
            l.x.abs() <= f.half.x && l.z.abs() <= f.half.y && (l.y - FEET_BELOW_CENTER) > -0.5
        });
    let surface = match surface {
        Surface::Grass | Surface::Dirt | Surface::Sand | Surface::Snow if inside => Surface::Wood,
        Surface::Grass | Surface::Dirt
            if dbg
                .items
                .iter()
                .filter(|i| matches!(i.kind.as_str(), "campo" | "orto"))
                .any(|i| i.points.iter().any(|q| q.distance(p.xz()) < 0.9)) =>
        {
            Surface::Crops
        }
        s => s,
    };
    if st.surface != Some(surface) {
        if surface == Surface::Water && !landed {
            commands.spawn((
                AudioPlayer::new(sounds.splash.clone()),
                PlaybackSettings::DESPAWN
                    .with_volume(Volume::Linear(settings.ambient_volume * 0.9)),
            ));
        }
        st.surface = Some(surface);
        LAST_STEP.store(surface as u8 + 1, std::sync::atomic::Ordering::Relaxed);
        info!("[PASSI] superficie: {surface:?}");
    }
    let bank = if landed { &sounds.lands } else { &sounds.steps };
    let Some(set) = Surface::ALL
        .iter()
        .position(|s| *s == surface)
        .and_then(|i| bank.get(i))
    else {
        return;
    };
    st.variant = (st.variant + 1) % set.len();
    if st.rng == 0 {
        st.rng = 0x1F2E_3D4C;
    }
    let jitter = (Noise::step(&mut st.rng) + 1.0) * 0.06;
    let (loud, pace) = if landed {
        let drop_w = ((air_before - 0.22) / 0.65).clamp(0.0, 1.0);
        info!(
            "[ATTERRAGGIO] superficie: {surface:?} (aria {:.2}s)",
            air_before
        );
        (0.82 + 0.26 * drop_w, 0.95 + jitter - 0.04 * drop_w)
    } else if running {
        (0.75, 0.94 + jitter)
    } else {
        (0.5, 0.94 + jitter)
    };
    commands.spawn((
        AudioPlayer::new(set[st.variant].clone()),
        PlaybackSettings::DESPAWN
            .with_volume(Volume::Linear(settings.ambient_volume * loud * 0.72))
            .with_speed(pace),
    ));
}

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, setup).add_systems(
        Update,
        (
            update_ambience,
            footsteps.run_if(in_state(AppState::Playing)),
        ),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pcm(wav: &[u8]) -> Vec<i16> {
        let (chunks, _) = wav[44..].as_chunks::<2>();
        chunks.iter().map(|c| i16::from_le_bytes(*c)).collect()
    }

    fn audible(wav: &[u8]) {
        assert_eq!(&wav[..4], b"RIFF");
        let s = pcm(wav);
        let rms = (s.iter().map(|v| (*v as f64).powi(2)).sum::<f64>() / s.len() as f64).sqrt();
        assert!(rms > 300.0, "troppo piano: {rms}");
        let peak = s.iter().map(|v| v.unsigned_abs()).max().unwrap();
        assert!(peak < 32_000, "satura: {peak}");
    }

    #[test]
    fn every_sound_is_a_valid_audible_wav() {
        for wav in [
            synth_waves(),
            synth_stream(),
            synth_spring(),
            synth_fire(),
            synth_crickets(),
            synth_bird(3),
            synth_gull(5),
        ] {
            audible(&wav);
        }
        for s in Surface::ALL {
            audible(&synth_step(s, 1));
            audible(&synth_land(s, 1));
        }
    }

    #[test]
    fn landing_sounds_are_distinct_for_every_material() {
        let samples: Vec<(Surface, Vec<i16>)> = Surface::ALL
            .into_iter()
            .map(|s| (s, pcm(&synth_land(s, 1))))
            .collect();
        // Ogni materiale deve avere una forma d'onda e una firma spettrale/temporale propria.
        for i in 0..samples.len() {
            assert_ne!(
                synth_land(samples[i].0, 1),
                synth_step(samples[i].0, 1),
                "l'atterraggio su {:?} non deve essere identico al passo semplice",
                samples[i].0
            );
            for j in (i + 1)..samples.len() {
                assert_ne!(
                    samples[i].1, samples[j].1,
                    "atterraggi identici tra {:?} e {:?}",
                    samples[i].0, samples[j].0
                );
            }
        }
        // Il legno ha forte risonanza bassa delle assi, l'erba è un fruscio erboso chiaro, la pietra ha attacco acuto.
        let wood_bass = bass_share(&pcm(&synth_land(Surface::Wood, 1)));
        let grass_bass = bass_share(&pcm(&synth_land(Surface::Grass, 1)));
        let stone_bass = bass_share(&pcm(&synth_land(Surface::Stone, 1)));
        assert!(
            wood_bass > grass_bass + 0.12 && wood_bass > stone_bass + 0.08,
            "spettro bassi inatteso: wood={wood_bass:.2} grass={grass_bass:.2} stone={stone_bass:.2}"
        );
    }

    /// Quota dell'energia sotto i 250 Hz (FFT a mano, solo per i test).
    fn bass_share(s: &[i16]) -> f64 {
        let n = s.len().min(4096);
        let (mut low, mut all) = (0.0f64, 0.0f64);
        for k in 1..n / 2 {
            let (mut re, mut im) = (0.0f64, 0.0f64);
            for (i, v) in s[..n].iter().enumerate() {
                let a = std::f64::consts::TAU * (k * i) as f64 / n as f64;
                re += *v as f64 * a.cos();
                im -= *v as f64 * a.sin();
            }
            let e = re * re + im * im;
            all += e;
            if (k as f64) * (RATE as f64) / (n as f64) < 250.0 {
                low += e;
            }
        }
        low / all
    }

    #[test]
    fn grass_steps_are_soft_rustles() {
        let grass = pcm(&synth_step(Surface::Grass, 1));
        let stone = pcm(&synth_step(Surface::Stone, 1));
        let peak = |s: &[i16]| s.iter().map(|v| v.unsigned_abs() as u32).max().unwrap();
        // Più piano della pietra.
        assert!(
            peak(&grass) < peak(&stone) * 6 / 10,
            "{} {}",
            peak(&grass),
            peak(&stone)
        );
        // Niente tonfo: quasi tutta l'energia sopra i 250 Hz.
        let bass = bass_share(&grass);
        assert!(bass < 0.1, "bassi {bass:.2}");
    }

    /// Scrive un passo per superficie in `PLANET_ONE_OUT` (WAV) per ascoltarli con `scripts/ascolta.py`:
    /// `PLANET_ONE_OUT=cartella cargo test write_step_samples -- --ignored`.
    #[test]
    #[ignore]
    fn write_step_samples() {
        let dir =
            std::path::PathBuf::from(std::env::var("PLANET_ONE_OUT").unwrap_or("passi".into()));
        std::fs::create_dir_all(&dir).unwrap();
        for s in Surface::ALL {
            let mut all = Vec::new();
            for v in 1..=4 {
                all.extend(pcm(&synth_step(s, v)));
                all.extend(std::iter::repeat_n(0i16, RATE as usize / 3));
            }
            let bytes: Vec<u8> = all.iter().flat_map(|v| v.to_le_bytes()).collect();
            std::fs::write(
                dir.join(format!("{s:?}.wav").to_lowercase()),
                crate::ai::tts::pcm_to_wav(&bytes, RATE),
            )
            .unwrap();
        }
    }

    #[test]
    fn step_variants_differ() {
        assert_ne!(synth_step(Surface::Sand, 1), synth_step(Surface::Sand, 2));
    }

    #[test]
    fn crickets_loop_without_a_seam() {
        let s = pcm(&synth_crickets());
        let jump = (s[0] as i32 - s[s.len() - 1] as i32).abs();
        assert!(jump < 9_000, "salto {jump}");
    }

    #[test]
    fn birds_sing_by_day_and_stop_in_the_rain() {
        let day = birds_level(12.0, 6.0, 20.0, 0.0, Season::Spring);
        assert!(day > 0.9);
        assert_eq!(birds_level(23.0, 6.0, 20.0, 0.0, Season::Spring), 0.0);
        assert_eq!(birds_level(12.0, 6.0, 20.0, 1.0, Season::Spring), 0.0);
        assert!(birds_level(6.8, 6.0, 20.0, 0.0, Season::Spring) > day);
        assert!(birds_level(12.0, 6.0, 20.0, 0.0, Season::Winter) < day);
    }

    #[test]
    fn crickets_need_a_warm_dry_night() {
        assert!(crickets_level(0.0, 20.0, 0.0, 0.0) > 0.9);
        assert_eq!(crickets_level(1.0, 20.0, 0.0, 0.0), 0.0);
        assert_eq!(crickets_level(0.0, 2.0, 0.0, 0.0), 0.0);
        assert_eq!(crickets_level(0.0, 20.0, 0.6, 0.0), 0.0);
    }

    #[test]
    fn the_market_recording_is_shipped() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("assets")
            .join(MARKET_FILE);
        let bytes = std::fs::read(&path).expect("registrazione del mercato");
        assert_eq!(
            &bytes[..4],
            b"OggS",
            "deve essere Ogg Vorbis (niente mp3 in Bevy)"
        );
    }

    #[test]
    fn market_closes_at_night_and_fades_with_distance() {
        assert!(market_level(0.0, 12.0, 0.0) > 0.9);
        assert_eq!(market_level(0.0, 23.0, 0.0), 0.0);
        assert_eq!(market_level(MARKET_RANGE + 1.0, 12.0, 0.0), 0.0);
    }

    #[test]
    fn surface_follows_where_the_feet_are() {
        use Surface::*;
        assert_eq!(
            step_surface(Grass, 3.0, 3.0, false, false, 0.0, false),
            Grass
        );
        assert_eq!(
            step_surface(Grass, 3.0, 3.0, false, false, 0.8, false),
            Snow
        );
        assert_eq!(
            step_surface(Stone, 3.0, 3.0, false, false, 0.8, false),
            Stone
        );
        assert_eq!(
            step_surface(Grass, 3.5, 3.0, false, false, 0.8, false),
            Wood
        );
        assert_eq!(
            step_surface(Grass, 8.0, 3.0, false, true, 0.0, false),
            Stone
        );
        assert_eq!(step_surface(Sand, 0.1, -2.0, true, false, 0.0, false), Wood);
        assert_eq!(
            step_surface(Sand, -1.4, -2.0, true, false, 0.0, false),
            Water
        );
        // Le assi basse in fondo al molo, poco sopra l'acqua: legno.
        assert_eq!(step_surface(Sand, -1.4, -2.0, true, false, 0.0, true), Wood);
        // Beta v0.0.63, n. 26: il fossato erboso fuori dalle mura è sotto il livello del mare
        // (terreno a -1,4 m), ma non è mare: si sente l'erba, non lo sciabordio.
        assert_eq!(
            step_surface(Grass, -1.3, -1.4, false, false, 0.0, false),
            Grass
        );
    }
}
