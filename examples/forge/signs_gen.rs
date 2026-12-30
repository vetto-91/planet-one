//! Tipografia vettoriale procedurale originale (stile lapidario romano / insegna intagliata) e
//! generatore delle 24 tabelle dei cartelli (`assets/textures/cartelli/*.png`), della serranda
//! (`assets/textures/serranda.png`) e della correzione vettoriale su `assets/textures/capanna.png`.
//!
//! 100% codice originale del progetto (GPLv3): nessun font `.ttf`/`.otf` di sistema o di terze parti.

use glam::Vec2;
use image::{Rgba, RgbaImage};
use rayon::prelude::*;
use std::f32::consts::PI;
use std::fs;
use std::path::Path;

#[derive(Clone, Copy)]
enum Stroke {
    Line(Vec2, Vec2, f32),
    Quad(Vec2, Vec2, Vec2, f32),
}

struct Glyph {
    advance: f32,
    strokes: Vec<Stroke>,
}

fn push_serif_h(strokes: &mut Vec<Stroke>, x: f32, y: f32, half_len: f32, w: f32) {
    strokes.push(Stroke::Line(
        Vec2::new(x - half_len, y),
        Vec2::new(x + half_len, y),
        w * 0.52,
    ));
}

fn push_oval(strokes: &mut Vec<Stroke>, cx: f32, cy: f32, rx: f32, ry: f32, w: f32) {
    let k = 0.95;
    let p_top = Vec2::new(cx, cy + ry);
    let p_right = Vec2::new(cx + rx, cy);
    let p_bot = Vec2::new(cx, cy - ry);
    let p_left = Vec2::new(cx - rx, cy);
    strokes.push(Stroke::Quad(
        p_top,
        Vec2::new(cx + rx * k, cy + ry * k),
        p_right,
        w,
    ));
    strokes.push(Stroke::Quad(
        p_right,
        Vec2::new(cx + rx * k, cy - ry * k),
        p_bot,
        w,
    ));
    strokes.push(Stroke::Quad(
        p_bot,
        Vec2::new(cx - rx * k, cy - ry * k),
        p_left,
        w,
    ));
    strokes.push(Stroke::Quad(
        p_left,
        Vec2::new(cx - rx * k, cy + ry * k),
        p_top,
        w,
    ));
}

/// Costruisce un glifo vettoriale in coordinate normalizzate (`y = 0` linea di base, `y = 1.0` altezza maiuscole,
/// `y ≈ 0.66` altezza minuscole, `y ≈ -0.26` discendenti).
fn build_glyph(ch: char, serif: bool) -> Glyph {
    let w = 0.115f32;
    let thin = w * 0.78;
    let mut s = Vec::new();

    // Gestione lettere accentate italiane per decomposizione sul carattere base + accento vettoriale.
    let (base, accent) = match ch {
        'à' => ('a', Some((false, 0.78))),
        'è' => ('e', Some((false, 0.78))),
        'é' => ('e', Some((true, 0.78))),
        'ì' => ('i', Some((false, 0.78))),
        'ò' => ('o', Some((false, 0.78))),
        'ù' => ('u', Some((false, 0.78))),
        'À' => ('A', Some((false, 1.14))),
        'È' => ('E', Some((false, 1.14))),
        'É' => ('E', Some((true, 1.14))),
        'Ì' => ('I', Some((false, 1.14))),
        'Ò' => ('O', Some((false, 1.14))),
        'Ù' => ('U', Some((false, 1.14))),
        other => (other, None),
    };

    let adv = match base {
        ' ' => 0.34,
        '\'' => {
            s.push(Stroke::Quad(
                Vec2::new(0.16, 1.02),
                Vec2::new(0.17, 0.86),
                Vec2::new(0.10, 0.74),
                w * 0.75,
            ));
            0.28
        }
        ',' => {
            s.push(Stroke::Quad(
                Vec2::new(0.16, 0.08),
                Vec2::new(0.18, -0.06),
                Vec2::new(0.08, -0.18),
                w * 0.82,
            ));
            0.30
        }
        '-' => {
            s.push(Stroke::Line(
                Vec2::new(0.08, 0.36),
                Vec2::new(0.40, 0.36),
                thin,
            ));
            0.48
        }
        '(' => {
            s.push(Stroke::Quad(
                Vec2::new(0.28, 1.04),
                Vec2::new(0.06, 0.46),
                Vec2::new(0.28, -0.12),
                thin,
            ));
            0.36
        }
        ')' => {
            s.push(Stroke::Quad(
                Vec2::new(0.08, 1.04),
                Vec2::new(0.30, 0.46),
                Vec2::new(0.08, -0.12),
                thin,
            ));
            0.36
        }
        // --- MAIUSCOLE ---
        'A' => {
            s.push(Stroke::Line(
                Vec2::new(0.08, 0.0),
                Vec2::new(0.36, 1.0),
                thin,
            ));
            s.push(Stroke::Line(Vec2::new(0.36, 1.0), Vec2::new(0.64, 0.0), w));
            s.push(Stroke::Line(
                Vec2::new(0.18, 0.36),
                Vec2::new(0.54, 0.36),
                thin,
            ));
            if serif {
                push_serif_h(&mut s, 0.09, 0.0, 0.08, w);
                push_serif_h(&mut s, 0.63, 0.0, 0.08, w);
            }
            0.72
        }
        'B' => {
            s.push(Stroke::Line(Vec2::new(0.14, 0.0), Vec2::new(0.14, 1.0), w));
            s.push(Stroke::Line(
                Vec2::new(0.14, 1.0),
                Vec2::new(0.40, 1.0),
                thin,
            ));
            s.push(Stroke::Quad(
                Vec2::new(0.40, 1.0),
                Vec2::new(0.60, 0.96),
                Vec2::new(0.58, 0.76),
                w,
            ));
            s.push(Stroke::Quad(
                Vec2::new(0.58, 0.76),
                Vec2::new(0.58, 0.54),
                Vec2::new(0.38, 0.52),
                thin,
            ));
            s.push(Stroke::Line(
                Vec2::new(0.14, 0.52),
                Vec2::new(0.40, 0.52),
                thin,
            ));
            s.push(Stroke::Quad(
                Vec2::new(0.40, 0.52),
                Vec2::new(0.64, 0.50),
                Vec2::new(0.62, 0.25),
                w,
            ));
            s.push(Stroke::Quad(
                Vec2::new(0.62, 0.25),
                Vec2::new(0.62, 0.02),
                Vec2::new(0.38, 0.0),
                thin,
            ));
            s.push(Stroke::Line(
                Vec2::new(0.14, 0.0),
                Vec2::new(0.38, 0.0),
                thin,
            ));
            if serif {
                push_serif_h(&mut s, 0.14, 1.0, 0.08, w);
                push_serif_h(&mut s, 0.14, 0.0, 0.08, w);
            }
            0.70
        }
        'C' => {
            s.push(Stroke::Quad(
                Vec2::new(0.60, 0.84),
                Vec2::new(0.52, 1.02),
                Vec2::new(0.36, 1.0),
                thin,
            ));
            s.push(Stroke::Quad(
                Vec2::new(0.36, 1.0),
                Vec2::new(0.08, 0.96),
                Vec2::new(0.08, 0.50),
                w,
            ));
            s.push(Stroke::Quad(
                Vec2::new(0.08, 0.50),
                Vec2::new(0.08, 0.04),
                Vec2::new(0.36, 0.0),
                w,
            ));
            s.push(Stroke::Quad(
                Vec2::new(0.36, 0.0),
                Vec2::new(0.54, -0.02),
                Vec2::new(0.61, 0.16),
                thin,
            ));
            0.68
        }
        'D' => {
            s.push(Stroke::Line(Vec2::new(0.14, 0.0), Vec2::new(0.14, 1.0), w));
            s.push(Stroke::Line(
                Vec2::new(0.14, 1.0),
                Vec2::new(0.34, 1.0),
                thin,
            ));
            s.push(Stroke::Quad(
                Vec2::new(0.34, 1.0),
                Vec2::new(0.64, 0.96),
                Vec2::new(0.64, 0.50),
                w,
            ));
            s.push(Stroke::Quad(
                Vec2::new(0.64, 0.50),
                Vec2::new(0.64, 0.04),
                Vec2::new(0.34, 0.0),
                w,
            ));
            s.push(Stroke::Line(
                Vec2::new(0.14, 0.0),
                Vec2::new(0.34, 0.0),
                thin,
            ));
            if serif {
                push_serif_h(&mut s, 0.14, 1.0, 0.08, w);
                push_serif_h(&mut s, 0.14, 0.0, 0.08, w);
            }
            0.72
        }
        'E' => {
            s.push(Stroke::Line(Vec2::new(0.14, 0.0), Vec2::new(0.14, 1.0), w));
            s.push(Stroke::Line(
                Vec2::new(0.14, 1.0),
                Vec2::new(0.56, 1.0),
                thin,
            ));
            s.push(Stroke::Line(
                Vec2::new(0.14, 0.52),
                Vec2::new(0.48, 0.52),
                thin,
            ));
            s.push(Stroke::Line(
                Vec2::new(0.14, 0.0),
                Vec2::new(0.58, 0.0),
                thin,
            ));
            if serif {
                push_serif_h(&mut s, 0.14, 1.0, 0.08, w);
                push_serif_h(&mut s, 0.14, 0.0, 0.08, w);
            }
            0.65
        }
        'F' => {
            s.push(Stroke::Line(Vec2::new(0.14, 0.0), Vec2::new(0.14, 1.0), w));
            s.push(Stroke::Line(
                Vec2::new(0.14, 1.0),
                Vec2::new(0.56, 1.0),
                thin,
            ));
            s.push(Stroke::Line(
                Vec2::new(0.14, 0.52),
                Vec2::new(0.46, 0.52),
                thin,
            ));
            if serif {
                push_serif_h(&mut s, 0.14, 1.0, 0.08, w);
                push_serif_h(&mut s, 0.14, 0.0, 0.09, w);
            }
            0.62
        }
        'G' => {
            s.push(Stroke::Quad(
                Vec2::new(0.60, 0.84),
                Vec2::new(0.52, 1.02),
                Vec2::new(0.36, 1.0),
                thin,
            ));
            s.push(Stroke::Quad(
                Vec2::new(0.36, 1.0),
                Vec2::new(0.08, 0.96),
                Vec2::new(0.08, 0.50),
                w,
            ));
            s.push(Stroke::Quad(
                Vec2::new(0.08, 0.50),
                Vec2::new(0.08, 0.04),
                Vec2::new(0.36, 0.0),
                w,
            ));
            s.push(Stroke::Quad(
                Vec2::new(0.36, 0.0),
                Vec2::new(0.56, 0.0),
                Vec2::new(0.58, 0.16),
                thin,
            ));
            s.push(Stroke::Line(
                Vec2::new(0.58, 0.04),
                Vec2::new(0.58, 0.44),
                w,
            ));
            s.push(Stroke::Line(
                Vec2::new(0.38, 0.44),
                Vec2::new(0.62, 0.44),
                thin,
            ));
            0.70
        }
        'H' => {
            s.push(Stroke::Line(Vec2::new(0.14, 0.0), Vec2::new(0.14, 1.0), w));
            s.push(Stroke::Line(Vec2::new(0.58, 0.0), Vec2::new(0.58, 1.0), w));
            s.push(Stroke::Line(
                Vec2::new(0.14, 0.52),
                Vec2::new(0.58, 0.52),
                thin,
            ));
            if serif {
                for &x in &[0.14, 0.58] {
                    push_serif_h(&mut s, x, 1.0, 0.08, w);
                    push_serif_h(&mut s, x, 0.0, 0.08, w);
                }
            }
            0.72
        }
        'I' => {
            s.push(Stroke::Line(Vec2::new(0.18, 0.0), Vec2::new(0.18, 1.0), w));
            if serif {
                push_serif_h(&mut s, 0.18, 1.0, 0.10, w);
                push_serif_h(&mut s, 0.18, 0.0, 0.10, w);
            }
            0.36
        }
        'L' => {
            s.push(Stroke::Line(Vec2::new(0.14, 0.0), Vec2::new(0.14, 1.0), w));
            s.push(Stroke::Line(
                Vec2::new(0.14, 0.0),
                Vec2::new(0.56, 0.0),
                thin,
            ));
            if serif {
                push_serif_h(&mut s, 0.14, 1.0, 0.09, w);
                push_serif_h(&mut s, 0.14, 0.0, 0.08, w);
            }
            0.62
        }
        'M' => {
            s.push(Stroke::Line(
                Vec2::new(0.10, 0.0),
                Vec2::new(0.12, 1.0),
                thin,
            ));
            s.push(Stroke::Line(Vec2::new(0.12, 1.0), Vec2::new(0.42, 0.12), w));
            s.push(Stroke::Line(
                Vec2::new(0.42, 0.12),
                Vec2::new(0.72, 1.0),
                thin,
            ));
            s.push(Stroke::Line(Vec2::new(0.72, 1.0), Vec2::new(0.74, 0.0), w));
            if serif {
                push_serif_h(&mut s, 0.10, 0.0, 0.08, w);
                push_serif_h(&mut s, 0.74, 0.0, 0.08, w);
            }
            0.84
        }
        'N' => {
            s.push(Stroke::Line(
                Vec2::new(0.14, 0.0),
                Vec2::new(0.14, 1.0),
                thin,
            ));
            s.push(Stroke::Line(Vec2::new(0.14, 1.0), Vec2::new(0.58, 0.0), w));
            s.push(Stroke::Line(
                Vec2::new(0.58, 0.0),
                Vec2::new(0.58, 1.0),
                thin,
            ));
            if serif {
                push_serif_h(&mut s, 0.14, 0.0, 0.08, w);
                push_serif_h(&mut s, 0.58, 1.0, 0.08, w);
            }
            0.72
        }
        'O' => {
            push_oval(&mut s, 0.37, 0.50, 0.29, 0.50, w);
            0.74
        }
        'P' => {
            s.push(Stroke::Line(Vec2::new(0.14, 0.0), Vec2::new(0.14, 1.0), w));
            s.push(Stroke::Line(
                Vec2::new(0.14, 1.0),
                Vec2::new(0.40, 1.0),
                thin,
            ));
            s.push(Stroke::Quad(
                Vec2::new(0.40, 1.0),
                Vec2::new(0.62, 0.96),
                Vec2::new(0.62, 0.74),
                w,
            ));
            s.push(Stroke::Quad(
                Vec2::new(0.62, 0.74),
                Vec2::new(0.62, 0.50),
                Vec2::new(0.38, 0.48),
                thin,
            ));
            s.push(Stroke::Line(
                Vec2::new(0.14, 0.48),
                Vec2::new(0.38, 0.48),
                thin,
            ));
            if serif {
                push_serif_h(&mut s, 0.14, 1.0, 0.08, w);
                push_serif_h(&mut s, 0.14, 0.0, 0.09, w);
            }
            0.68
        }
        'Q' => {
            push_oval(&mut s, 0.37, 0.50, 0.29, 0.50, w);
            s.push(Stroke::Quad(
                Vec2::new(0.44, 0.16),
                Vec2::new(0.56, -0.06),
                Vec2::new(0.70, -0.10),
                thin,
            ));
            0.76
        }
        'R' => {
            s.push(Stroke::Line(Vec2::new(0.14, 0.0), Vec2::new(0.14, 1.0), w));
            s.push(Stroke::Line(
                Vec2::new(0.14, 1.0),
                Vec2::new(0.38, 1.0),
                thin,
            ));
            s.push(Stroke::Quad(
                Vec2::new(0.38, 1.0),
                Vec2::new(0.60, 0.96),
                Vec2::new(0.60, 0.75),
                w,
            ));
            s.push(Stroke::Quad(
                Vec2::new(0.60, 0.75),
                Vec2::new(0.60, 0.52),
                Vec2::new(0.36, 0.50),
                thin,
            ));
            s.push(Stroke::Line(
                Vec2::new(0.14, 0.50),
                Vec2::new(0.36, 0.50),
                thin,
            ));
            s.push(Stroke::Line(Vec2::new(0.36, 0.50), Vec2::new(0.62, 0.0), w));
            if serif {
                push_serif_h(&mut s, 0.14, 1.0, 0.08, w);
                push_serif_h(&mut s, 0.14, 0.0, 0.08, w);
                push_serif_h(&mut s, 0.62, 0.0, 0.07, w);
            }
            0.70
        }
        'S' => {
            s.push(Stroke::Quad(
                Vec2::new(0.56, 0.84),
                Vec2::new(0.48, 1.02),
                Vec2::new(0.32, 1.0),
                thin,
            ));
            s.push(Stroke::Quad(
                Vec2::new(0.32, 1.0),
                Vec2::new(0.10, 0.96),
                Vec2::new(0.12, 0.75),
                w,
            ));
            s.push(Stroke::Quad(
                Vec2::new(0.12, 0.75),
                Vec2::new(0.14, 0.56),
                Vec2::new(0.36, 0.50),
                w,
            ));
            s.push(Stroke::Quad(
                Vec2::new(0.36, 0.50),
                Vec2::new(0.58, 0.44),
                Vec2::new(0.58, 0.24),
                w,
            ));
            s.push(Stroke::Quad(
                Vec2::new(0.58, 0.24),
                Vec2::new(0.58, 0.02),
                Vec2::new(0.34, 0.0),
                w,
            ));
            s.push(Stroke::Quad(
                Vec2::new(0.34, 0.0),
                Vec2::new(0.14, -0.02),
                Vec2::new(0.08, 0.18),
                thin,
            ));
            0.66
        }
        'T' => {
            s.push(Stroke::Line(Vec2::new(0.34, 0.0), Vec2::new(0.34, 1.0), w));
            s.push(Stroke::Line(
                Vec2::new(0.06, 1.0),
                Vec2::new(0.62, 1.0),
                thin,
            ));
            if serif {
                push_serif_h(&mut s, 0.34, 0.0, 0.10, w);
            }
            0.68
        }
        'U' => {
            s.push(Stroke::Line(Vec2::new(0.14, 1.0), Vec2::new(0.14, 0.32), w));
            s.push(Stroke::Quad(
                Vec2::new(0.14, 0.32),
                Vec2::new(0.14, 0.0),
                Vec2::new(0.36, 0.0),
                w,
            ));
            s.push(Stroke::Quad(
                Vec2::new(0.36, 0.0),
                Vec2::new(0.58, 0.0),
                Vec2::new(0.58, 0.32),
                thin,
            ));
            s.push(Stroke::Line(
                Vec2::new(0.58, 0.32),
                Vec2::new(0.58, 1.0),
                thin,
            ));
            if serif {
                push_serif_h(&mut s, 0.14, 1.0, 0.08, w);
                push_serif_h(&mut s, 0.58, 1.0, 0.08, w);
            }
            0.72
        }
        'V' => {
            s.push(Stroke::Line(Vec2::new(0.08, 1.0), Vec2::new(0.36, 0.0), w));
            s.push(Stroke::Line(
                Vec2::new(0.36, 0.0),
                Vec2::new(0.64, 1.0),
                thin,
            ));
            if serif {
                push_serif_h(&mut s, 0.09, 1.0, 0.08, w);
                push_serif_h(&mut s, 0.63, 1.0, 0.08, w);
            }
            0.72
        }
        'Z' => {
            s.push(Stroke::Line(
                Vec2::new(0.08, 1.0),
                Vec2::new(0.60, 1.0),
                thin,
            ));
            s.push(Stroke::Line(Vec2::new(0.60, 1.0), Vec2::new(0.08, 0.0), w));
            s.push(Stroke::Line(
                Vec2::new(0.08, 0.0),
                Vec2::new(0.60, 0.0),
                thin,
            ));
            0.68
        }
        // --- MINUSCOLE ---
        'a' => {
            s.push(Stroke::Quad(
                Vec2::new(0.12, 0.54),
                Vec2::new(0.20, 0.68),
                Vec2::new(0.34, 0.66),
                thin,
            ));
            s.push(Stroke::Quad(
                Vec2::new(0.34, 0.66),
                Vec2::new(0.50, 0.64),
                Vec2::new(0.50, 0.44),
                w,
            ));
            s.push(Stroke::Line(Vec2::new(0.50, 0.44), Vec2::new(0.50, 0.0), w));
            s.push(Stroke::Quad(
                Vec2::new(0.50, 0.36),
                Vec2::new(0.10, 0.36),
                Vec2::new(0.10, 0.16),
                thin,
            ));
            s.push(Stroke::Quad(
                Vec2::new(0.10, 0.16),
                Vec2::new(0.10, -0.02),
                Vec2::new(0.32, 0.0),
                w,
            ));
            s.push(Stroke::Quad(
                Vec2::new(0.32, 0.0),
                Vec2::new(0.46, 0.02),
                Vec2::new(0.50, 0.14),
                thin,
            ));
            0.60
        }
        'b' => {
            s.push(Stroke::Line(Vec2::new(0.13, 0.0), Vec2::new(0.13, 1.02), w));
            push_oval(&mut s, 0.33, 0.33, 0.20, 0.33, w * 0.92);
            if serif {
                push_serif_h(&mut s, 0.11, 1.02, 0.06, w);
            }
            0.62
        }
        'c' => {
            s.push(Stroke::Quad(
                Vec2::new(0.48, 0.54),
                Vec2::new(0.42, 0.68),
                Vec2::new(0.30, 0.66),
                thin,
            ));
            s.push(Stroke::Quad(
                Vec2::new(0.30, 0.66),
                Vec2::new(0.09, 0.64),
                Vec2::new(0.09, 0.33),
                w,
            ));
            s.push(Stroke::Quad(
                Vec2::new(0.09, 0.33),
                Vec2::new(0.09, 0.02),
                Vec2::new(0.30, 0.0),
                w,
            ));
            s.push(Stroke::Quad(
                Vec2::new(0.30, 0.0),
                Vec2::new(0.44, -0.02),
                Vec2::new(0.50, 0.14),
                thin,
            ));
            0.56
        }
        'd' => {
            s.push(Stroke::Line(Vec2::new(0.51, 0.0), Vec2::new(0.51, 1.02), w));
            push_oval(&mut s, 0.31, 0.33, 0.20, 0.33, w * 0.92);
            if serif {
                push_serif_h(&mut s, 0.53, 0.0, 0.06, w);
            }
            0.62
        }
        'e' => {
            s.push(Stroke::Line(
                Vec2::new(0.10, 0.35),
                Vec2::new(0.50, 0.35),
                thin,
            ));
            s.push(Stroke::Quad(
                Vec2::new(0.50, 0.35),
                Vec2::new(0.50, 0.66),
                Vec2::new(0.30, 0.66),
                w,
            ));
            s.push(Stroke::Quad(
                Vec2::new(0.30, 0.66),
                Vec2::new(0.09, 0.64),
                Vec2::new(0.09, 0.33),
                w,
            ));
            s.push(Stroke::Quad(
                Vec2::new(0.09, 0.33),
                Vec2::new(0.09, 0.02),
                Vec2::new(0.31, 0.0),
                w,
            ));
            s.push(Stroke::Quad(
                Vec2::new(0.31, 0.0),
                Vec2::new(0.46, -0.02),
                Vec2::new(0.50, 0.14),
                thin,
            ));
            0.58
        }
        'f' => {
            s.push(Stroke::Line(Vec2::new(0.20, 0.0), Vec2::new(0.20, 0.84), w));
            s.push(Stroke::Quad(
                Vec2::new(0.20, 0.84),
                Vec2::new(0.20, 1.04),
                Vec2::new(0.40, 1.02),
                thin,
            ));
            s.push(Stroke::Line(
                Vec2::new(0.08, 0.64),
                Vec2::new(0.36, 0.64),
                thin,
            ));
            if serif {
                push_serif_h(&mut s, 0.20, 0.0, 0.08, w);
            }
            0.40
        }
        'g' => {
            push_oval(&mut s, 0.30, 0.34, 0.19, 0.32, w * 0.90);
            s.push(Stroke::Line(
                Vec2::new(0.49, 0.66),
                Vec2::new(0.49, -0.08),
                w,
            ));
            s.push(Stroke::Quad(
                Vec2::new(0.49, -0.08),
                Vec2::new(0.49, -0.28),
                Vec2::new(0.28, -0.28),
                w,
            ));
            s.push(Stroke::Quad(
                Vec2::new(0.28, -0.28),
                Vec2::new(0.12, -0.28),
                Vec2::new(0.10, -0.14),
                thin,
            ));
            0.60
        }
        'h' => {
            s.push(Stroke::Line(Vec2::new(0.13, 0.0), Vec2::new(0.13, 1.02), w));
            s.push(Stroke::Quad(
                Vec2::new(0.13, 0.48),
                Vec2::new(0.22, 0.68),
                Vec2::new(0.38, 0.66),
                thin,
            ));
            s.push(Stroke::Quad(
                Vec2::new(0.38, 0.66),
                Vec2::new(0.50, 0.64),
                Vec2::new(0.50, 0.44),
                w,
            ));
            s.push(Stroke::Line(Vec2::new(0.50, 0.44), Vec2::new(0.50, 0.0), w));
            if serif {
                push_serif_h(&mut s, 0.13, 0.0, 0.06, w);
                push_serif_h(&mut s, 0.50, 0.0, 0.06, w);
            }
            0.62
        }
        'i' => {
            s.push(Stroke::Line(Vec2::new(0.16, 0.0), Vec2::new(0.16, 0.66), w));
            if accent.is_none() {
                s.push(Stroke::Line(
                    Vec2::new(0.16, 0.88),
                    Vec2::new(0.16, 0.92),
                    w * 1.15,
                ));
            }
            if serif {
                push_serif_h(&mut s, 0.16, 0.0, 0.07, w);
            }
            0.32
        }
        'l' => {
            s.push(Stroke::Line(Vec2::new(0.16, 0.0), Vec2::new(0.16, 1.02), w));
            if serif {
                push_serif_h(&mut s, 0.16, 0.0, 0.07, w);
                push_serif_h(&mut s, 0.14, 1.02, 0.05, w);
            }
            0.32
        }
        'm' => {
            s.push(Stroke::Line(Vec2::new(0.12, 0.0), Vec2::new(0.12, 0.66), w));
            s.push(Stroke::Quad(
                Vec2::new(0.12, 0.48),
                Vec2::new(0.20, 0.68),
                Vec2::new(0.34, 0.66),
                thin,
            ));
            s.push(Stroke::Quad(
                Vec2::new(0.34, 0.66),
                Vec2::new(0.45, 0.64),
                Vec2::new(0.45, 0.44),
                w,
            ));
            s.push(Stroke::Line(Vec2::new(0.45, 0.44), Vec2::new(0.45, 0.0), w));
            s.push(Stroke::Quad(
                Vec2::new(0.45, 0.48),
                Vec2::new(0.53, 0.68),
                Vec2::new(0.67, 0.66),
                thin,
            ));
            s.push(Stroke::Quad(
                Vec2::new(0.67, 0.66),
                Vec2::new(0.78, 0.64),
                Vec2::new(0.78, 0.44),
                w,
            ));
            s.push(Stroke::Line(Vec2::new(0.78, 0.44), Vec2::new(0.78, 0.0), w));
            0.90
        }
        'n' => {
            s.push(Stroke::Line(Vec2::new(0.13, 0.0), Vec2::new(0.13, 0.66), w));
            s.push(Stroke::Quad(
                Vec2::new(0.13, 0.48),
                Vec2::new(0.22, 0.68),
                Vec2::new(0.38, 0.66),
                thin,
            ));
            s.push(Stroke::Quad(
                Vec2::new(0.38, 0.66),
                Vec2::new(0.50, 0.64),
                Vec2::new(0.50, 0.44),
                w,
            ));
            s.push(Stroke::Line(Vec2::new(0.50, 0.44), Vec2::new(0.50, 0.0), w));
            if serif {
                push_serif_h(&mut s, 0.13, 0.0, 0.06, w);
                push_serif_h(&mut s, 0.50, 0.0, 0.06, w);
            }
            0.62
        }
        'o' => {
            push_oval(&mut s, 0.30, 0.33, 0.21, 0.33, w);
            0.60
        }
        'p' => {
            s.push(Stroke::Line(
                Vec2::new(0.13, -0.28),
                Vec2::new(0.13, 0.66),
                w,
            ));
            push_oval(&mut s, 0.33, 0.33, 0.20, 0.33, w * 0.92);
            if serif {
                push_serif_h(&mut s, 0.13, -0.28, 0.07, w);
            }
            0.62
        }
        'q' => {
            s.push(Stroke::Line(
                Vec2::new(0.51, -0.28),
                Vec2::new(0.51, 0.66),
                w,
            ));
            push_oval(&mut s, 0.31, 0.33, 0.20, 0.33, w * 0.92);
            if serif {
                push_serif_h(&mut s, 0.51, -0.28, 0.07, w);
            }
            0.62
        }
        'r' => {
            s.push(Stroke::Line(Vec2::new(0.14, 0.0), Vec2::new(0.14, 0.66), w));
            s.push(Stroke::Quad(
                Vec2::new(0.14, 0.46),
                Vec2::new(0.22, 0.68),
                Vec2::new(0.38, 0.65),
                thin,
            ));
            if serif {
                push_serif_h(&mut s, 0.14, 0.0, 0.07, w);
            }
            0.44
        }
        's' => {
            s.push(Stroke::Quad(
                Vec2::new(0.45, 0.55),
                Vec2::new(0.39, 0.68),
                Vec2::new(0.26, 0.66),
                thin,
            ));
            s.push(Stroke::Quad(
                Vec2::new(0.26, 0.66),
                Vec2::new(0.10, 0.64),
                Vec2::new(0.11, 0.50),
                w,
            ));
            s.push(Stroke::Quad(
                Vec2::new(0.11, 0.50),
                Vec2::new(0.12, 0.38),
                Vec2::new(0.29, 0.33),
                w,
            ));
            s.push(Stroke::Quad(
                Vec2::new(0.29, 0.33),
                Vec2::new(0.46, 0.28),
                Vec2::new(0.46, 0.15),
                w,
            ));
            s.push(Stroke::Quad(
                Vec2::new(0.46, 0.15),
                Vec2::new(0.46, 0.0),
                Vec2::new(0.27, 0.0),
                w,
            ));
            s.push(Stroke::Quad(
                Vec2::new(0.27, 0.0),
                Vec2::new(0.13, -0.01),
                Vec2::new(0.09, 0.12),
                thin,
            ));
            0.54
        }
        't' => {
            s.push(Stroke::Line(
                Vec2::new(0.20, 0.86),
                Vec2::new(0.20, 0.14),
                w,
            ));
            s.push(Stroke::Quad(
                Vec2::new(0.20, 0.14),
                Vec2::new(0.20, 0.0),
                Vec2::new(0.36, 0.02),
                thin,
            ));
            s.push(Stroke::Line(
                Vec2::new(0.08, 0.64),
                Vec2::new(0.36, 0.64),
                thin,
            ));
            0.42
        }
        'u' => {
            s.push(Stroke::Line(
                Vec2::new(0.13, 0.66),
                Vec2::new(0.13, 0.22),
                w,
            ));
            s.push(Stroke::Quad(
                Vec2::new(0.13, 0.22),
                Vec2::new(0.13, 0.0),
                Vec2::new(0.30, 0.0),
                w,
            ));
            s.push(Stroke::Quad(
                Vec2::new(0.30, 0.0),
                Vec2::new(0.45, 0.02),
                Vec2::new(0.49, 0.18),
                thin,
            ));
            s.push(Stroke::Line(Vec2::new(0.49, 0.66), Vec2::new(0.49, 0.0), w));
            0.62
        }
        'v' => {
            s.push(Stroke::Line(Vec2::new(0.08, 0.66), Vec2::new(0.29, 0.0), w));
            s.push(Stroke::Line(
                Vec2::new(0.29, 0.0),
                Vec2::new(0.50, 0.66),
                thin,
            ));
            0.58
        }
        'z' => {
            s.push(Stroke::Line(
                Vec2::new(0.09, 0.66),
                Vec2::new(0.48, 0.66),
                thin,
            ));
            s.push(Stroke::Line(Vec2::new(0.48, 0.66), Vec2::new(0.09, 0.0), w));
            s.push(Stroke::Line(
                Vec2::new(0.09, 0.0),
                Vec2::new(0.48, 0.0),
                thin,
            ));
            0.56
        }
        _ => 0.40,
    };

    if let Some((acute, ay)) = accent {
        let cx = adv * 0.48;
        if acute {
            s.push(Stroke::Line(
                Vec2::new(cx - 0.06, ay),
                Vec2::new(cx + 0.09, ay + 0.17),
                thin,
            ));
        } else {
            s.push(Stroke::Line(
                Vec2::new(cx + 0.06, ay),
                Vec2::new(cx - 0.09, ay + 0.17),
                thin,
            ));
        }
    }

    Glyph {
        advance: adv,
        strokes: s,
    }
}

fn dist_seg(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    let ab = b - a;
    let l2 = ab.length_squared();
    if l2 < 1e-8 {
        return p.distance(a);
    }
    let t = ((p - a).dot(ab) / l2).clamp(0.0, 1.0);
    p.distance(a + ab * t)
}

fn dist_stroke(p: Vec2, stroke: &Stroke) -> (f32, f32) {
    match *stroke {
        Stroke::Line(a, b, w) => (dist_seg(p, a, b), w * 0.5),
        Stroke::Quad(p0, p1, p2, w) => {
            let mut best = 1e9f32;
            let steps = 10;
            let mut prev = p0;
            for i in 1..=steps {
                let t = i as f32 / steps as f32;
                let omt = 1.0 - t;
                let cur = p0 * (omt * omt) + p1 * (2.0 * omt * t) + p2 * (t * t);
                best = best.min(dist_seg(p, prev, cur));
                prev = cur;
            }
            (best, w * 0.5)
        }
    }
}

fn measure_text(text: &str, cap_px: f32, serif: bool, tracking: f32) -> f32 {
    let mut w = 0.0f32;
    let chars: Vec<char> = text.chars().collect();
    for (i, &ch) in chars.iter().enumerate() {
        w += build_glyph(ch, serif).advance * cap_px;
        if i + 1 < chars.len() {
            w += tracking * cap_px;
        }
    }
    w
}

/// Disegna testo vettoriale centrato orizzontalmente attorno a `center_x` con linea di base `baseline_y`,
/// inclusa ombra d'intaglio incassata nel legno e riempimento verniciato anti-aliasato.
#[allow(clippy::too_many_arguments)]
fn draw_centered_text(
    img: &mut RgbaImage,
    text: &str,
    center_x: f32,
    baseline_y: f32,
    mut cap_px: f32,
    max_width: f32,
    serif: bool,
    tracking: f32,
    fill: [u8; 4],
    outline: Option<([u8; 4], f32)>,
) {
    if text.is_empty() {
        return;
    }
    while cap_px > 9.0 && measure_text(text, cap_px, serif, tracking) > max_width {
        cap_px -= 1.5;
    }
    let total_w = measure_text(text, cap_px, serif, tracking);
    let mut cursor_x = center_x - total_w * 0.5;

    let mut positioned: Vec<(f32, Glyph)> = Vec::new();
    for ch in text.chars() {
        let g = build_glyph(ch, serif);
        let adv = g.advance * cap_px;
        positioned.push((cursor_x, g));
        cursor_x += adv + tracking * cap_px;
    }

    let pad = cap_px * 0.35 + outline.map_or(2.0, |(_, ow)| ow + 2.0);
    let min_x = ((center_x - total_w * 0.5 - pad).floor() as i32).max(0) as u32;
    let max_x = ((center_x + total_w * 0.5 + pad).ceil() as i32).min(img.width() as i32 - 1) as u32;
    let min_y = ((baseline_y - cap_px * 1.35 - pad).floor() as i32).max(0) as u32;
    let max_y =
        ((baseline_y + cap_px * 0.38 + pad).ceil() as i32).min(img.height() as i32 - 1) as u32;

    for py in min_y..=max_y {
        for px in min_x..=max_x {
            let p_px = Vec2::new(px as f32 + 0.5, py as f32 + 0.5);
            let mut min_sdf = 1e9f32;
            for (gx, glyph) in &positioned {
                if p_px.x < *gx - pad || p_px.x > *gx + glyph.advance * cap_px + pad {
                    continue;
                }
                let local = Vec2::new((p_px.x - *gx) / cap_px, (baseline_y - p_px.y) / cap_px);
                for st in &glyph.strokes {
                    let (d, r) = dist_stroke(local, st);
                    let sdf_px = (d - r) * cap_px;
                    min_sdf = min_sdf.min(sdf_px);
                }
            }

            if let Some((ocol, ow)) = outline {
                let out_a = (ow + 0.8 - min_sdf).clamp(0.0, 1.0) * (ocol[3] as f32 / 255.0);
                if out_a > 0.001 {
                    blend_pixel(img, px, py, ocol, out_a);
                }
            }
            let fill_a = (0.75 - min_sdf).clamp(0.0, 1.0) * (fill[3] as f32 / 255.0);
            if fill_a > 0.001 {
                blend_pixel(img, px, py, fill, fill_a);
            }
        }
    }
}

fn blend_pixel(img: &mut RgbaImage, x: u32, y: u32, src: [u8; 4], alpha: f32) {
    let dst = *img.get_pixel(x, y);
    let inv = 1.0 - alpha;
    img.put_pixel(
        x,
        y,
        Rgba([
            (dst[0] as f32 * inv + src[0] as f32 * alpha).round() as u8,
            (dst[1] as f32 * inv + src[1] as f32 * alpha).round() as u8,
            (dst[2] as f32 * inv + src[2] as f32 * alpha).round() as u8,
            dst[3].max((alpha * 255.0) as u8),
        ]),
    );
}

#[inline]
fn hash01(x: u32, y: u32, seed: u32) -> f32 {
    let mut h = x
        .wrapping_mul(374_761_393)
        .wrapping_add(y.wrapping_mul(668_265_263))
        .wrapping_add(seed.wrapping_mul(2_246_822_519));
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    ((h ^ (h >> 16)) & 0x00ff_ffff) as f32 / 16_777_215.0
}

fn value_noise(x: f32, y: f32, seed: u32) -> f32 {
    let x0 = x.floor() as i32;
    let y0 = y.floor() as i32;
    let fx = x - x0 as f32;
    let fy = y - y0 as f32;
    let sx = fx * fx * (3.0 - 2.0 * fx);
    let sy = fy * fy * (3.0 - 2.0 * fy);
    let h = |ix: i32, iy: i32| hash01(ix as u32, iy as u32, seed);
    let a = h(x0, y0) + (h(x0 + 1, y0) - h(x0, y0)) * sx;
    let b = h(x0, y0 + 1) + (h(x0 + 1, y0 + 1) - h(x0, y0 + 1)) * sx;
    a + (b - a) * sy
}

const SIGNS: [(&str, &str, &str); 24] = [
    ("fontevivo", "FONTEVIVO", "borgo fortificato"),
    ("porta-nord", "PORTA NORD", "Fontevivo"),
    ("porta-sud", "PORTA SUD", "Fontevivo"),
    ("piazza", "Piazza", "Fontevivo"),
    ("chiesa", "Chiesa", "San Fontino"),
    ("locanda", "Locanda", "vitto e alloggio"),
    ("forno", "Forno", "pane fresco"),
    ("fabbro", "Fabbro", ""),
    ("arcere", "Arciere", "archi e frecce"),
    ("faro", "Faro", "a sud, sulla scogliera"),
    ("porticciolo", "Porticciolo", "barche e pesca"),
    ("mulino", "Mulino", "a nord"),
    ("fattoria", "Fattoria", ""),
    ("torre", "Torre antica", "sull'altura"),
    ("rovine", "Rovine", "antico tempio"),
    ("grotta", "Grotta", "attenti ai banditi"),
    ("santuario", "Santuario", ""),
    ("fontebruma", "FONTEBRUMA", "il paese nel bosco"),
    ("approdo", "Approdo", "delle Brume"),
    ("lanterna", "Lanterna Spezzata", "stazione di posta"),
    ("lago", "Lago", "degli Specchi Bianchi"),
    ("torre-muschiosa", "Torre muschiosa", "a ovest"),
    ("collina", "Collina", "di Barnaba, a est"),
    ("arco", "Arco di pietra", "a nord"),
];

fn render_wood_signboard(title: &str, subtitle: &str, seed: u32) -> RgbaImage {
    let (w, h) = (512u32, 192u32);
    let mut img = RgbaImage::new(w, h);

    // Tavola in legno di castagno stagionato a due doghe con venature, bisello perimetrale e borchie in ferro.
    for y in 0..h {
        for x in 0..w {
            let fx = x as f32;
            let fy = y as f32;
            let grain = value_noise(fx * 0.025, fy * 0.22, seed) * 0.55
                + value_noise(fx * 0.09, fy * 0.55, seed + 17) * 0.30
                + value_noise(fx * 0.35, fy * 1.2, seed + 43) * 0.15;
            let rings = ((fy * 0.16 + grain * 4.2) * PI).sin().abs().powf(0.7);
            let plank_seam = ((fy - 96.0).abs() / 2.2).clamp(0.0, 1.0);

            let mut r = 128.0 + 38.0 * rings + 16.0 * (grain - 0.5);
            let mut g = 86.0 + 28.0 * rings + 12.0 * (grain - 0.5);
            let mut b = 48.0 + 16.0 * rings + 8.0 * (grain - 0.5);

            // Leggera fuga orizzontale centrale fra le due doghe della tabella.
            let seam_k = 0.76 + 0.24 * plank_seam;
            r *= seam_k;
            g *= seam_k;
            b *= seam_k;

            // Cornice bisellata scura lungo il bordo esterno (10 px) + filetto intagliato interno.
            let border = x.min(w - 1 - x).min(y.min(h - 1 - y));
            if border < 9 {
                let k = 0.42 + 0.04 * border as f32;
                r *= k;
                g *= k;
                b *= k;
            } else if border == 13 || border == 14 {
                r *= 0.62;
                g *= 0.60;
                b *= 0.58;
            }

            // 4 chiodi forgiati agli angoli.
            for (nx, ny) in [
                (24.0f32, 24.0f32),
                (488.0, 24.0),
                (24.0, 168.0),
                (488.0, 168.0),
            ] {
                let d = Vec2::new(fx - nx, fy - ny).length();
                if d < 5.5 {
                    let dome = (1.0 - (d / 5.5).powi(2)).sqrt();
                    r = 44.0 + 34.0 * dome;
                    g = 40.0 + 32.0 * dome;
                    b = 38.0 + 30.0 * dome;
                }
            }

            img.put_pixel(
                x,
                y,
                Rgba([
                    r.clamp(0.0, 255.0) as u8,
                    g.clamp(0.0, 255.0) as u8,
                    b.clamp(0.0, 255.0) as u8,
                    255,
                ]),
            );
        }
    }

    let ink = [38, 22, 11, 255];
    let highlight = Some(([178, 134, 84, 150], 1.4));
    if subtitle.is_empty() {
        draw_centered_text(
            &mut img,
            title,
            w as f32 * 0.5,
            122.0,
            62.0,
            444.0,
            true,
            0.05,
            ink,
            highlight,
        );
    } else {
        draw_centered_text(
            &mut img,
            title,
            w as f32 * 0.5,
            92.0,
            54.0,
            444.0,
            true,
            0.045,
            ink,
            highlight,
        );
        draw_centered_text(
            &mut img,
            subtitle,
            w as f32 * 0.5,
            148.0,
            26.0,
            444.0,
            true,
            0.04,
            [52, 31, 16, 255],
            None,
        );
    }
    img
}

fn generate_serranda(path: &Path) -> Result<(), String> {
    let (w, h) = (1024u32, 400u32);
    let mut img = RgbaImage::new(w, h);
    let row_heights = [52u32, 48, 56, 46, 54, 50, 48, 46];
    let mut row_starts = Vec::new();
    let mut acc = 0u32;
    for &rh in &row_heights {
        row_starts.push((acc, rh));
        acc += rh;
    }

    for y in 0..h {
        let (row_idx, ry, rh) = row_starts
            .iter()
            .enumerate()
            .find(|(_, (s, len))| y >= *s && y < *s + *len)
            .map(|(i, (s, len))| (i as u32, y - *s, *len))
            .unwrap_or((0, 0, 50));
        let tint = (hash01(row_idx, 7, 901) - 0.5) * 26.0;
        for x in 0..w {
            let fx = x as f32;
            let fy = y as f32;
            let grain = value_noise(fx * 0.02, fy * 0.30, 919 + row_idx) * 0.65
                + value_noise(fx * 0.10, fy * 0.80, 947 + row_idx) * 0.35;
            let mut r = 96.0 + tint + (grain - 0.5) * 24.0;
            let mut g = 66.0 + tint * 0.75 + (grain - 0.5) * 18.0;
            let mut b = 42.0 + tint * 0.5 + (grain - 0.5) * 12.0;
            if ry + 3 >= rh {
                r = 42.0;
                g = 28.0;
                b = 18.0;
            }
            let border = x.min(w - 1 - x).min(y.min(h - 1 - y));
            if border < 14 {
                r = 40.0;
                g = 27.0;
                b = 18.0;
            }
            img.put_pixel(
                x,
                y,
                Rgba([
                    r.clamp(0.0, 255.0) as u8,
                    g.clamp(0.0, 255.0) as u8,
                    b.clamp(0.0, 255.0) as u8,
                    255,
                ]),
            );
        }
    }

    draw_centered_text(
        &mut img,
        "CHIUSO",
        w as f32 * 0.5,
        262.0,
        132.0,
        w as f32 * 0.76,
        false,
        0.07,
        [232, 222, 196, 255],
        Some(([30, 20, 14, 255], 4.5)),
    );
    img.save(path)
        .map_err(|e| format!("{}: {e}", path.display()))
}

/// Ridisegna con il renderer vettoriale originale il piccolo nastro `(GUSTO DEL BOSCO)` sull'insegna
/// di `assets/textures/capanna.png` (`126..258 × 254..276`), lasciando intatta la fotografia dell'autore.
fn refresh_capanna_banner(path: &Path) -> Result<(), String> {
    if !path.exists() {
        return Ok(());
    }
    let mut img = image::open(path)
        .map_err(|e| format!("{}: {e}", path.display()))?
        .into_rgba8();
    if img.width() < 260 || img.height() < 280 {
        return Ok(());
    }
    let bg = *img.get_pixel(120, 262);
    for y in 254..276 {
        for x in 126..258 {
            img.put_pixel(x, y, Rgba([bg[0], bg[1], bg[2], 255]));
        }
    }
    draw_centered_text(
        &mut img,
        "(GUSTO DEL BOSCO)",
        192.0,
        270.0,
        10.5,
        126.0,
        false,
        0.05,
        [208, 200, 182, 255],
        None,
    );
    img.save(path)
        .map_err(|e| format!("{}: {e}", path.display()))
}

pub fn generate_all_signs(root: &Path) -> Result<(), String> {
    let out_dir = root.join("assets/textures/cartelli");
    fs::create_dir_all(&out_dir).map_err(|e| e.to_string())?;

    SIGNS
        .par_iter()
        .enumerate()
        .try_for_each(|(idx, &(key, title, subtitle))| {
            let img = render_wood_signboard(title, subtitle, 300 + idx as u32 * 37);
            let p = out_dir.join(format!("{key}.png"));
            img.save(&p).map_err(|e| format!("{}: {e}", p.display()))
        })?;

    generate_serranda(&root.join("assets/textures/serranda.png"))?;
    refresh_capanna_banner(&root.join("assets/textures/capanna.png"))?;
    Ok(())
}
