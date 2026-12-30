//! Spazi colore fisici (lineare HDR e sRGB) per OneEngine.

use crate::ecs::Resource;
use glam::{Vec3, Vec4};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LinearRgba {
    pub red: f32,
    pub green: f32,
    pub blue: f32,
    pub alpha: f32,
}

impl Default for LinearRgba {
    fn default() -> Self {
        Self::WHITE
    }
}

impl LinearRgba {
    pub const WHITE: Self = Self::new(1.0, 1.0, 1.0, 1.0);
    pub const BLACK: Self = Self::new(0.0, 0.0, 0.0, 1.0);
    pub const NONE: Self = Self::new(0.0, 0.0, 0.0, 0.0);

    pub const fn new(red: f32, green: f32, blue: f32, alpha: f32) -> Self {
        Self {
            red,
            green,
            blue,
            alpha,
        }
    }

    pub const fn rgb(red: f32, green: f32, blue: f32) -> Self {
        Self::new(red, green, blue, 1.0)
    }

    pub const fn rgba(red: f32, green: f32, blue: f32, alpha: f32) -> Self {
        Self::new(red, green, blue, alpha)
    }

    pub const fn gray(v: f32) -> Self {
        Self::rgb(v, v, v)
    }

    pub fn to_f32_array(self) -> [f32; 4] {
        [self.red, self.green, self.blue, self.alpha]
    }

    pub fn to_vec4(self) -> Vec4 {
        Vec4::new(self.red, self.green, self.blue, self.alpha)
    }

    pub fn to_vec3(self) -> Vec3 {
        Vec3::new(self.red, self.green, self.blue)
    }
}

impl std::ops::Mul<f32> for LinearRgba {
    type Output = Self;
    #[inline]
    fn mul(self, rhs: f32) -> Self::Output {
        Self {
            red: self.red * rhs,
            green: self.green * rhs,
            blue: self.blue * rhs,
            alpha: self.alpha,
        }
    }
}

#[inline]
pub fn srgb_to_linear(c: f32) -> f32 {
    if c <= 0.0 {
        0.0
    } else if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

#[inline]
pub fn linear_to_srgb(c: f32) -> f32 {
    if c <= 0.0 {
        0.0
    } else if c <= 0.0031308 {
        c * 12.92
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Srgba {
    pub red: f32,
    pub green: f32,
    pub blue: f32,
    pub alpha: f32,
}

impl Default for Srgba {
    fn default() -> Self {
        Self::WHITE
    }
}

impl Srgba {
    pub const WHITE: Self = Self::new(1.0, 1.0, 1.0, 1.0);
    pub const BLACK: Self = Self::new(0.0, 0.0, 0.0, 1.0);
    pub const NONE: Self = Self::new(0.0, 0.0, 0.0, 0.0);

    pub const fn new(red: f32, green: f32, blue: f32, alpha: f32) -> Self {
        Self {
            red,
            green,
            blue,
            alpha,
        }
    }

    pub const fn rgb(red: f32, green: f32, blue: f32) -> Self {
        Self::new(red, green, blue, 1.0)
    }

    pub fn to_f32_array(self) -> [f32; 4] {
        [self.red, self.green, self.blue, self.alpha]
    }

    pub fn to_u8_array(self) -> [u8; 4] {
        [
            (self.red.clamp(0.0, 1.0) * 255.0).round() as u8,
            (self.green.clamp(0.0, 1.0) * 255.0).round() as u8,
            (self.blue.clamp(0.0, 1.0) * 255.0).round() as u8,
            (self.alpha.clamp(0.0, 1.0) * 255.0).round() as u8,
        ]
    }
}

impl From<Srgba> for LinearRgba {
    fn from(c: Srgba) -> Self {
        Self {
            red: srgb_to_linear(c.red),
            green: srgb_to_linear(c.green),
            blue: srgb_to_linear(c.blue),
            alpha: c.alpha,
        }
    }
}

impl From<LinearRgba> for Srgba {
    fn from(c: LinearRgba) -> Self {
        Self {
            red: linear_to_srgb(c.red),
            green: linear_to_srgb(c.green),
            blue: linear_to_srgb(c.blue),
            alpha: c.alpha,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Color {
    Srgba(Srgba),
    LinearRgba(LinearRgba),
}

impl Default for Color {
    fn default() -> Self {
        Self::WHITE
    }
}

impl Color {
    pub const WHITE: Self = Self::Srgba(Srgba::WHITE);
    pub const BLACK: Self = Self::Srgba(Srgba::BLACK);
    pub const NONE: Self = Self::Srgba(Srgba::NONE);

    pub const fn srgb(r: f32, g: f32, b: f32) -> Self {
        Self::Srgba(Srgba::new(r, g, b, 1.0))
    }

    pub const fn srgba(r: f32, g: f32, b: f32, a: f32) -> Self {
        Self::Srgba(Srgba::new(r, g, b, a))
    }

    pub fn srgb_u8(r: u8, g: u8, b: u8) -> Self {
        Self::srgb(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0)
    }

    pub fn srgba_u8(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self::srgba(
            r as f32 / 255.0,
            g as f32 / 255.0,
            b as f32 / 255.0,
            a as f32 / 255.0,
        )
    }

    pub const fn linear_rgb(r: f32, g: f32, b: f32) -> Self {
        Self::LinearRgba(LinearRgba::new(r, g, b, 1.0))
    }

    pub const fn linear_rgba(r: f32, g: f32, b: f32, a: f32) -> Self {
        Self::LinearRgba(LinearRgba::new(r, g, b, a))
    }

    pub fn hsl(hue_deg: f32, sat: f32, light: f32) -> Self {
        let h = (hue_deg.rem_euclid(360.0)) / 360.0;
        let s = sat.clamp(0.0, 1.0);
        let l = light.clamp(0.0, 1.0);
        if s == 0.0 {
            return Self::srgb(l, l, l);
        }
        let q = if l < 0.5 {
            l * (1.0 + s)
        } else {
            l + s - l * s
        };
        let p = 2.0 * l - q;
        let hue2rgb = |mut t: f32| {
            if t < 0.0 {
                t += 1.0;
            }
            if t > 1.0 {
                t -= 1.0;
            }
            if t < 1.0 / 6.0 {
                p + (q - p) * 6.0 * t
            } else if t < 0.5 {
                q
            } else if t < 2.0 / 3.0 {
                p + (q - p) * (2.0 / 3.0 - t) * 6.0
            } else {
                p
            }
        };
        Self::srgb(hue2rgb(h + 1.0 / 3.0), hue2rgb(h), hue2rgb(h - 1.0 / 3.0))
    }

    pub fn to_linear(self) -> LinearRgba {
        match self {
            Self::LinearRgba(l) => l,
            Self::Srgba(s) => s.into(),
        }
    }

    pub fn to_srgba(self) -> Srgba {
        match self {
            Self::Srgba(s) => s,
            Self::LinearRgba(l) => l.into(),
        }
    }

    pub fn alpha(&self) -> f32 {
        match self {
            Self::Srgba(s) => s.alpha,
            Self::LinearRgba(l) => l.alpha,
        }
    }

    pub fn set_alpha(&mut self, alpha: f32) {
        match self {
            Self::Srgba(s) => s.alpha = alpha,
            Self::LinearRgba(l) => l.alpha = alpha,
        }
    }

    pub fn with_alpha(mut self, alpha: f32) -> Self {
        self.set_alpha(alpha);
        self
    }

    pub fn mix(&self, other: &Self, factor: f32) -> Self {
        let a = self.to_linear();
        let b = other.to_linear();
        let t = factor.clamp(0.0, 1.0);
        Self::LinearRgba(LinearRgba::new(
            a.red + (b.red - a.red) * t,
            a.green + (b.green - a.green) * t,
            a.blue + (b.blue - a.blue) * t,
            a.alpha + (b.alpha - a.alpha) * t,
        ))
    }
}

impl From<Srgba> for Color {
    fn from(s: Srgba) -> Self {
        Self::Srgba(s)
    }
}

impl From<LinearRgba> for Color {
    fn from(l: LinearRgba) -> Self {
        Self::LinearRgba(l)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct ClearColor(pub Color);

impl Default for ClearColor {
    fn default() -> Self {
        Self(Color::srgb(0.02, 0.03, 0.05))
    }
}
impl Resource for ClearColor {}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum ClearColorConfig {
    #[default]
    Default,
    Custom(Color),
    None,
}
