//! Vegetazione dell'isola (ADR 0027): boschi, macchie, cespugli, rocce, fiori ed erba alta.
//!
//! Gli alberi non sono entità singole: per ogni riquadro di 30 m si fondono in poche mesh. Vicino al
//! giocatore si vede la versione piena, lontano quella semplificata senza ombre; erba e fiori solo vicino.

use crate::debug_place::DebugPlace;
use crate::scene::SceneNode;
use crate::seasons::{SeasonGround, SeasonLeaf, SeasonLook, SeasonSnowRoof};
use crate::terrain::{TerrainField, noise2};
use crate::trees::{
    FirAssets, botanical_oak_foliage, botanical_oak_trunk, botanical_oak_trunk_far, broadleaf_bush,
    broadleaf_trunk, bush, fir_foliage_far,
};
use crate::village::{VillageInfo, dist_to_segment, in_polygon};
use crate::water::{Forest, ForestKind, IslandSpec};
use crate::world_props::hash01;
use one_engine::asset::RenderAssetUsages;
use one_engine::light::NotShadowCaster;
use one_engine::mesh::{
    Indices, MeshVertexAttribute, Meshable, PrimitiveTopology, VertexAttributeValues,
};
use one_engine::pbr::{ExtendedMaterial, MaterialExtension};
use one_engine::physics::prelude::*;
use one_engine::prelude::*;
use one_engine::shader::ShaderRef;
use std::collections::BTreeMap;

/// Materiale esteso per chiome, cespugli, erba e fiori mossi dal vento direttamente su GPU.
pub type FoliageWindMaterial = ExtendedMaterial<StandardMaterial, WindSway>;

/// Parametri del vento per [`FoliageWindMaterial`]: `(wind_x, wind_z, bend_amp, flutter_amp)`.
#[derive(Asset, AsBindGroup, Reflect, Debug, Clone, Default)]
pub struct WindSway {
    #[uniform(100)]
    pub wind_params: Vec4,
}

impl WindSway {
    pub const fn canopy() -> Self {
        Self {
            wind_params: Vec4::new(0.93, 0.36, 0.16, 0.045),
        }
    }

    pub const fn bush() -> Self {
        Self {
            wind_params: Vec4::new(0.93, 0.36, 0.09, 0.030),
        }
    }

    pub const fn meadow() -> Self {
        Self {
            wind_params: Vec4::new(0.93, 0.36, 0.11, 0.025),
        }
    }
}

impl MaterialExtension for WindSway {
    fn vertex_shader() -> ShaderRef {
        "shaders/foliage_wind.wesl".into()
    }

    fn prepass_vertex_shader() -> ShaderRef {
        "shaders/foliage_wind_prepass.wesl".into()
    }

    fn custom_shader_kind(&self) -> one_engine::render::CustomShaderKind {
        one_engine::render::CustomShaderKind::FoliageWind {
            params: Vec4::new(
                self.wind_params.z * 6.0,
                self.wind_params.w,
                self.wind_params.x,
                self.wind_params.y,
            )
            .to_array(),
        }
    }
}

const CHUNK: f32 = 30.0;
/// Passo della griglia degli alberi (m): nel fitto un albero ogni 3 m circa.
const TREE_STEP: f32 = 2.9;
/// Fin dove si vedono alberi pieni e dettagli (erba, fiori, cespugli), in metri.
const NEAR_TREES: f32 = 55.0;
const NEAR_DETAIL: f32 = 42.0;
/// Densità fuori dai boschi: qualche albero isolato.
const SCATTER: f32 = 0.05;

/// Copia modificabile di una mesh, per fonderne molte.
#[derive(Clone)]
struct Proto {
    pos: Vec<Vec3>,
    nor: Vec<Vec3>,
    uv: Vec<[f32; 2]>,
    sway: Option<Vec<f32>>,
    tan: Option<Vec<[f32; 4]>>,
    col: Option<Vec<[f32; 4]>>,
    idx: Vec<u32>,
}

fn attr3(mesh: &Mesh, a: MeshVertexAttribute) -> Vec<Vec3> {
    match mesh.attribute(a) {
        Some(VertexAttributeValues::Float32x3(v)) => {
            v.iter().map(|p| Vec3::from_array(*p)).collect()
        }
        _ => Vec::new(),
    }
}

/// Modelli di `scripts/build_animals_trees.py`: nome e tipo di corteccia e foglie.
const LEAFY_MODELS: [(&str, &str, &str); 3] = [
    ("birch_a", "birch_bark.png", "birch_leaves.png"),
    ("leafy_a", "tree_bark.jpg", "tree_leaves.png"),
    ("birch_b", "birch_bark.png", "birch_leaves.png"),
];

/// Un albero importato: corteccia e foglie, da vicino e da lontano.
#[allow(dead_code)]
struct LeafyTree {
    bark: Proto,
    leaves: Proto,
    bark_far: Proto,
    leaves_far: Proto,
}

impl Proto {
    /// Legge una parte di un file `.pmesh`; `None` se il file è tronco.
    fn read(data: &[u8], at: &mut usize) -> Option<Self> {
        let number = |at: &mut usize| -> Option<u32> {
            let raw = data.get(*at..*at + 4)?;
            *at += 4;
            Some(u32::from_le_bytes(raw.try_into().ok()?))
        };
        let verts = number(at)? as usize;
        let count = number(at)? as usize;
        let mut p = Self {
            pos: Vec::with_capacity(verts),
            nor: Vec::with_capacity(verts),
            uv: Vec::with_capacity(verts),
            sway: None,
            tan: None,
            col: None,
            idx: Vec::with_capacity(count),
        };
        for _ in 0..verts {
            let mut v = [0.0f32; 8];
            for x in &mut v {
                *x = f32::from_bits(number(at)?);
            }
            p.pos.push(Vec3::new(v[0], v[1], v[2]));
            p.nor.push(Vec3::new(v[3], v[4], v[5]));
            p.uv.push([v[6], v[7]]);
        }
        for _ in 0..count {
            let i = number(at)?;
            if i as usize >= verts {
                return None;
            }
            p.idx.push(i);
        }
        p.compute_tangents();
        Some(p)
    }

    /// Genera i vettori tangente MikkTSpace così i modelli `.pmesh` usano correttamente le normal map.
    fn compute_tangents(&mut self) {
        if self.pos.is_empty() || self.uv.len() != self.pos.len() || self.idx.is_empty() {
            return;
        }
        let mut m = Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::MAIN_WORLD,
        );
        m.insert_attribute(
            Mesh::ATTRIBUTE_POSITION,
            self.pos.iter().map(|v| v.to_array()).collect::<Vec<_>>(),
        );
        m.insert_attribute(
            Mesh::ATTRIBUTE_NORMAL,
            self.nor.iter().map(|v| v.to_array()).collect::<Vec<_>>(),
        );
        m.insert_attribute(Mesh::ATTRIBUTE_UV_0, self.uv.clone());
        m.insert_indices(Indices::U32(self.idx.clone()));
        if m.generate_tangents().is_ok()
            && let Some(VertexAttributeValues::Float32x4(t)) = m.attribute(Mesh::ATTRIBUTE_TANGENT)
        {
            self.tan = Some(t.clone());
        }
    }

    /// Occlusione ambientale volumetrica nella chioma: più ombrosa all'interno e in basso,
    /// luminosa sulle punte esterne esposte al cielo.
    fn with_canopy_ao(mut self) -> Self {
        if self.pos.is_empty() {
            return self;
        }
        let (mut lo, mut hi) = (Vec3::INFINITY, Vec3::NEG_INFINITY);
        for p in &self.pos {
            lo = lo.min(*p);
            hi = hi.max(*p);
        }
        let center = Vec3::new(
            (lo.x + hi.x) * 0.5,
            lo.y + (hi.y - lo.y) * 0.42,
            (lo.z + hi.z) * 0.5,
        );
        let rad = ((hi.x - lo.x).max(hi.z - lo.z) * 0.5).max(0.4);
        let h_span = (hi.y - lo.y).max(0.4);
        self.col = Some(
            self.pos
                .iter()
                .map(|p| {
                    let up = ((p.y - lo.y) / h_span).clamp(0.0, 1.0);
                    let out = (p.distance(center) / rad).clamp(0.0, 1.15);
                    let ao = (0.64 + 0.22 * up + 0.17 * out).clamp(0.62, 1.03);
                    [ao * 0.98, ao, ao * 0.96, 1.0]
                })
                .collect(),
        );
        self
    }

    /// Leggera ombra di contatto alla base dei tronchi dove le radici incontrano l'erba.
    fn with_trunk_ao(mut self) -> Self {
        if self.pos.is_empty() {
            return self;
        }
        self.col = Some(
            self.pos
                .iter()
                .map(|p| {
                    let k = 0.72 + 0.28 * (p.y / 0.75).clamp(0.0, 1.0);
                    [k, k, k * 0.98, 1.0]
                })
                .collect(),
        );
        self
    }

    fn of(mesh: &Mesh) -> Self {
        let uv = match mesh.attribute(Mesh::ATTRIBUTE_UV_0) {
            Some(VertexAttributeValues::Float32x2(v)) => v.clone(),
            _ => Vec::new(),
        };
        let tan = match mesh.attribute(Mesh::ATTRIBUTE_TANGENT) {
            Some(VertexAttributeValues::Float32x4(v)) => Some(v.clone()),
            _ => None,
        };
        let col = match mesh.attribute(Mesh::ATTRIBUTE_COLOR) {
            Some(VertexAttributeValues::Float32x4(v)) => Some(v.clone()),
            _ => None,
        };
        let idx = match mesh.indices() {
            Some(Indices::U32(i)) => i.clone(),
            Some(Indices::U16(i)) => i.iter().map(|v| u32::from(*v)).collect(),
            None => Vec::new(),
        };
        Self {
            pos: attr3(mesh, Mesh::ATTRIBUTE_POSITION),
            nor: attr3(mesh, Mesh::ATTRIBUTE_NORMAL),
            uv,
            sway: None,
            tan,
            col,
            idx,
        }
    }

    /// Peso di oscillazione al vento per chiome d'albero e cespugli (0 vicino a terra/tronco, 1 sulle punte).
    /// Codifica anche `0.5 + 0.49 * w` in `col.a` così il vento su GPU resta ancorato al suolo a qualsiasi quota.
    fn with_canopy_wind(mut self, min_y: f32, span_y: f32, radial_ref: f32) -> Self {
        let weights: Vec<f32> = self
            .pos
            .iter()
            .map(|p| {
                let h = ((p.y - min_y) / span_y).clamp(0.0, 1.0);
                let r = (p.xz().length() / radial_ref).clamp(0.0, 1.0);
                (h * (0.28 + 0.72 * r)).clamp(0.0, 1.0)
            })
            .collect();
        let cols = self
            .col
            .get_or_insert_with(|| vec![[1.0, 1.0, 1.0, 1.0]; weights.len()]);
        for (c, &w) in cols.iter_mut().zip(&weights) {
            c[3] = (0.5 + 0.49 * w).clamp(0.5, 0.99);
        }
        self.sway = Some(weights);
        self
    }

    /// Peso di oscillazione al vento per steli d'erba e fiori (0 alle radici, curva flessibile fino alla cima).
    fn with_stem_wind(mut self, top_y: f32) -> Self {
        let weights: Vec<f32> = self
            .pos
            .iter()
            .map(|p| (p.y / top_y).clamp(0.0, 1.0).powf(1.45))
            .collect();
        let cols = self
            .col
            .get_or_insert_with(|| vec![[1.0, 1.0, 1.0, 1.0]; weights.len()]);
        for (c, &w) in cols.iter_mut().zip(&weights) {
            c[3] = (0.5 + 0.49 * w).clamp(0.5, 0.99);
        }
        self.sway = Some(weights);
        self
    }
}

/// Carica un albero importato; se manca o è rovinato si usa quello generato nel codice.
fn load_leafy(name: &str) -> Option<LeafyTree> {
    let rel = format!("assets/models/trees/{name}.pmesh");
    let data = std::fs::read(&rel)
        .or_else(|_| std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(&rel)))
        .ok()?;
    if data.get(..4)? != b"PMS1" {
        return None;
    }
    let mut at = 4;
    Some(LeafyTree {
        bark: Proto::read(&data, &mut at)?,
        leaves: Proto::read(&data, &mut at)?,
        bark_far: Proto::read(&data, &mut at)?,
        leaves_far: Proto::read(&data, &mut at)?,
    })
}

/// Dove mettere una copia di un prototipo.
#[derive(Clone, Copy)]
struct Place {
    pos: Vec3,
    yaw: f32,
    scale: f32,
}

/// Fonde le copie in una mesh sola, in coordinate del mondo.
fn merge(proto: &Proto, places: &[Place]) -> Mesh {
    let n = proto.pos.len() * places.len();
    let (mut pos, mut nor, mut uv) = (
        Vec::with_capacity(n),
        Vec::with_capacity(n),
        Vec::with_capacity(n),
    );
    let mut uv_b = proto.sway.as_ref().map(|_| Vec::with_capacity(n));
    let mut tan = proto.tan.as_ref().map(|_| Vec::with_capacity(n));
    let mut col = proto.col.as_ref().map(|_| Vec::with_capacity(n));
    let mut idx = Vec::with_capacity(proto.idx.len() * places.len());
    for (k, place) in places.iter().enumerate() {
        let rot = Quat::from_rotation_y(place.yaw);
        for p in &proto.pos {
            pos.push((place.pos + rot * (*p * place.scale)).to_array());
        }
        for v in &proto.nor {
            nor.push((rot * *v).to_array());
        }
        uv.extend_from_slice(&proto.uv);
        if let (Some(out), Some(src)) = (&mut uv_b, &proto.sway) {
            let phase = (place.pos.x * 0.173 + place.pos.z * 0.291).rem_euclid(1.0);
            for &w in src {
                out.push([w, phase]);
            }
        }
        if let (Some(out), Some(src)) = (&mut tan, &proto.tan) {
            for t in src {
                let v = rot * Vec3::new(t[0], t[1], t[2]);
                out.push([v.x, v.y, v.z, t[3]]);
            }
        }
        if let (Some(out), Some(src)) = (&mut col, &proto.col) {
            out.extend_from_slice(src);
        }
        let base = (k * proto.pos.len()) as u32;
        idx.extend(proto.idx.iter().map(|i| i + base));
    }
    let mut m = Mesh::new(
        PrimitiveTopology::TriangleList,
        // Mesh unite: nessuno le rilegge, vivono solo sulla GPU (ADR 0056).
        RenderAssetUsages::RENDER_WORLD,
    );
    m.insert_attribute(Mesh::ATTRIBUTE_POSITION, pos);
    m.insert_attribute(Mesh::ATTRIBUTE_NORMAL, nor);
    m.insert_attribute(Mesh::ATTRIBUTE_UV_0, uv);
    if let Some(b) = uv_b {
        m.insert_attribute(Mesh::ATTRIBUTE_UV_1, b);
    }
    if let Some(t) = tan {
        m.insert_attribute(Mesh::ATTRIBUTE_TANGENT, t);
    }
    if let Some(c) = col {
        m.insert_attribute(Mesh::ATTRIBUTE_COLOR, c);
    }
    m.insert_indices(Indices::U32(idx));
    m
}

/// Roccia scolpita: stratificazioni naturali, piani di frattura e occlusione nelle fessure e alla base.
pub fn rock(seed: f32) -> Mesh {
    rock_lod(seed, 3)
}

fn rock_lod(seed: f32, subdiv: u32) -> Mesh {
    let mut m: Mesh = Sphere::new(1.0).mesh().ico(subdiv).expect("sfera");
    let mut colors = Vec::new();
    if let Some(VertexAttributeValues::Float32x3(pos)) = m.attribute_mut(Mesh::ATTRIBUTE_POSITION) {
        colors.reserve(pos.len());
        for p in pos.iter_mut() {
            let v = Vec3::from_array(*p);
            let coarse = noise2(v.x * 1.65 + seed, v.z * 1.65 + v.y * 1.2 - seed);
            let strata = ((v.y * 5.2 + coarse * 1.6 + seed).sin() * 0.5 + 0.5).powf(1.6) * 0.11;
            let facet = noise2(v.x * 3.8 - seed * 0.7, v.z * 3.8 + v.y * 2.7) * 0.12;
            let bump = 0.70 + 0.42 * coarse + strata + facet - 0.08;
            p[0] *= bump;
            // Base leggermente appiattita così il masso poggia saldamente nel terreno.
            let y_raw = p[1] * bump * 0.62;
            p[1] = if y_raw < -0.34 {
                -0.34 + (y_raw + 0.34) * 0.35
            } else {
                y_raw
            };
            p[2] *= bump;
            let ground_ao = 0.68 + 0.32 * ((p[1] + 0.38) / 0.55).clamp(0.0, 1.0);
            let crevice_ao = 0.80 + 0.24 * (coarse * 0.7 + facet * 2.0).clamp(0.0, 1.0);
            let k = (ground_ao * crevice_ao).clamp(0.55, 1.05);
            colors.push([k * 0.99, k, k * 0.97, 1.0]);
        }
    }
    m.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
    m.compute_smooth_normals();
    m.with_generated_tangents().expect("roccia con UV")
}

/// Ciuffo d'erba realistico: 12 fili arcuati a due segmenti con assottigliamento, spighe leggere e
/// occlusione morbida alle radici.
fn grass_tuft(seed: f32) -> Mesh {
    let (mut pos, mut nor, mut uv, mut col, mut idx) = (vec![], vec![], vec![], vec![], vec![]);
    let blades = 12u32;
    for i in 0..blades {
        let fi = i as f32;
        let a = (fi * 2.399_963 + seed * 1.7).rem_euclid(std::f32::consts::TAU);
        let ring = 0.03 + 0.14 * ((fi + 0.5) / blades as f32).sqrt();
        let dir = Vec3::new(a.cos(), 0.0, a.sin());
        let side = Vec3::new(-a.sin(), 0.0, a.cos());
        let root = dir * ring;
        let is_stalk = i % 4 == 0;
        let h = if is_stalk {
            0.34 + 0.10 * ((fi * 3.1 + seed).sin() * 0.5 + 0.5)
        } else {
            0.17 + 0.15 * ((fi * 1.9 + seed * 2.3).cos() * 0.5 + 0.5)
        };
        let w0 = if is_stalk { 0.013 } else { 0.0185 };
        let w1 = w0 * 0.58;
        let arch = 0.08 + 0.11 * ((fi * 2.7 + seed).sin() * 0.5 + 0.5);
        let mid = root + dir * (arch * 0.42) + Vec3::Y * (h * 0.54);
        let tip = root + dir * arch + Vec3::Y * h;

        let n_blade = (-dir * 0.38 + Vec3::Y * 0.92).normalize();
        let shade = 0.90 + 0.20 * ((fi * 4.3 + seed).sin() * 0.5 + 0.5);
        let c_root = [0.17 * shade, 0.26 * shade, 0.10 * shade, 1.0];
        let c_mid = [0.31 * shade, 0.45 * shade, 0.16 * shade, 1.0];
        let c_tip = if is_stalk {
            [0.54 * shade, 0.60 * shade, 0.28 * shade, 1.0]
        } else {
            [0.44 * shade, 0.57 * shade, 0.22 * shade, 1.0]
        };

        let base = pos.len() as u32;
        for (p, c, u) in [
            (root - side * w0, c_root, [0.0, 1.0]),
            (root + side * w0, c_root, [1.0, 1.0]),
            (mid - side * w1, c_mid, [0.15, 0.46]),
            (mid + side * w1, c_mid, [0.85, 0.46]),
            (tip, c_tip, [0.5, 0.0]),
        ] {
            pos.push(p.to_array());
            nor.push(n_blade.to_array());
            uv.push(u);
            col.push(c);
        }
        idx.extend([base, base + 1, base + 2, base + 2, base + 1, base + 3]);
        idx.extend([base + 2, base + 3, base + 4]);
    }
    let mut m = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    );
    m.insert_attribute(Mesh::ATTRIBUTE_POSITION, pos);
    m.insert_attribute(Mesh::ATTRIBUTE_NORMAL, nor);
    m.insert_attribute(Mesh::ATTRIBUTE_UV_0, uv);
    m.insert_attribute(Mesh::ATTRIBUTE_COLOR, col);
    m.insert_indices(Indices::U32(idx));
    m
}

/// Mazzetto di fiori di campo: 5 steli incurvati con foglioline basali, corolla a coppa a 5 petali
/// e bottone centrale dorato di polline.
fn flower(color: [f32; 4]) -> Mesh {
    let (mut pos, mut nor, mut uv, mut col, mut idx) = (vec![], vec![], vec![], vec![], vec![]);
    let mut tri =
        |a: Vec3, b: Vec3, d: Vec3, n: Vec3, c_a: [f32; 4], c_b: [f32; 4], c_d: [f32; 4]| {
            let base = pos.len() as u32;
            for (p, c) in [(a, c_a), (b, c_b), (d, c_d)] {
                pos.push(p.to_array());
                nor.push(n.to_array());
                uv.push([0.5, 0.5]);
                col.push(c);
            }
            idx.extend([base, base + 1, base + 2]);
        };
    let stems = [
        (0.0f32, 0.0f32, 0.29f32, 0.02f32),
        (0.11, 0.07, 0.25, 0.04),
        (-0.09, 0.10, 0.27, -0.03),
        (0.07, -0.10, 0.23, 0.03),
        (-0.11, -0.06, 0.26, -0.04),
    ];
    for (si, (x, z, h, lean)) in stems.into_iter().enumerate() {
        let root = Vec3::new(x, 0.0, z);
        let dir = Vec3::new(x + 0.02, 0.0, z - 0.01).normalize_or(Vec3::X);
        let side = Vec3::new(-dir.z, 0.0, dir.x);
        let top = root + dir * lean.abs() + Vec3::Y * h;
        let stem_dark = [0.16, 0.30, 0.10, 1.0];
        let stem_lit = [0.24, 0.44, 0.15, 1.0];
        tri(
            root - side * 0.009,
            root + side * 0.009,
            top,
            Vec3::Y,
            stem_dark,
            stem_dark,
            stem_lit,
        );
        // Fogliolina basale ogni due steli.
        if si % 2 == 0 {
            let leaf_tip = root + dir * 0.09 + Vec3::Y * 0.11;
            tri(
                root - side * 0.015 + Vec3::Y * 0.02,
                root + side * 0.015 + Vec3::Y * 0.02,
                leaf_tip,
                (Vec3::Y * 0.8 - dir * 0.2).normalize(),
                stem_dark,
                stem_dark,
                stem_lit,
            );
        }
        // Corolla a coppa di 5 petali + cuore dorato.
        let petals = 5u32;
        let r = 0.056;
        let inner_col = [
            (color[0] * 0.82).clamp(0.0, 1.0),
            (color[1] * 0.78).clamp(0.0, 1.0),
            (color[2] * 0.82).clamp(0.0, 1.0),
            1.0,
        ];
        for k in 0..petals {
            let ang = k as f32 / petals as f32 * std::f32::consts::TAU + si as f32 * 0.5;
            let pd = Vec3::new(ang.cos(), 0.0, ang.sin());
            let ps = Vec3::new(-ang.sin(), 0.0, ang.cos());
            let tip = top + pd * r + Vec3::Y * 0.020;
            let n_p = (-pd * 0.28 + Vec3::Y * 0.96).normalize();
            tri(
                top,
                tip + ps * (r * 0.44),
                tip - ps * (r * 0.44),
                n_p,
                inner_col,
                color,
                color,
            );
        }
        let pollen = [0.96, 0.76, 0.16, 1.0];
        let pr = 0.018;
        let cy = top + Vec3::Y * 0.006;
        tri(
            cy + Vec3::X * pr,
            cy + Vec3::new(-0.5, 0.0, 0.866) * pr,
            cy + Vec3::new(-0.5, 0.0, -0.866) * pr,
            Vec3::Y,
            pollen,
            pollen,
            pollen,
        );
    }
    let mut m = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    );
    m.insert_attribute(Mesh::ATTRIBUTE_POSITION, pos);
    m.insert_attribute(Mesh::ATTRIBUTE_NORMAL, nor);
    m.insert_attribute(Mesh::ATTRIBUTE_UV_0, uv);
    m.insert_attribute(Mesh::ATTRIBUTE_COLOR, col);
    m.insert_indices(Indices::U32(idx));
    m
}

/// Mappa a celle di 1 m dei punti dove non crescono piante.
pub(crate) struct Blocked {
    n: usize,
    cells: Vec<bool>,
}

impl Blocked {
    fn index(&self, p: Vec2) -> Option<usize> {
        let f = |v: f32| (v + crate::terrain::size() / 2.0).floor() as isize;
        let (x, z) = (f(p.x), f(p.y));
        let n = self.n as isize;
        ((0..n).contains(&x) && (0..n).contains(&z)).then(|| (z * n + x) as usize)
    }

    pub(crate) fn is(&self, p: Vec2) -> bool {
        self.index(p).is_none_or(|i| self.cells[i])
    }

    fn stamp(&mut self, c: Vec2, radius: f32) {
        let r = radius.ceil() as i32;
        for dz in -r..=r {
            for dx in -r..=r {
                let q = c + Vec2::new(dx as f32, dz as f32);
                if q.distance(c) <= radius
                    && let Some(i) = self.index(q)
                {
                    self.cells[i] = true;
                }
            }
        }
    }
}

/// Dove non si pianta: paese, strade, sentieri, edifici, campi, ponti.
pub(crate) fn blocked_map(dbg: &DebugPlace, village: &VillageInfo, island: &IslandSpec) -> Blocked {
    let n = crate::terrain::size() as usize + 1;
    let mut b = Blocked {
        n,
        cells: vec![false; n * n],
    };
    let poly = &village.poly;
    for z in 0..n {
        for x in 0..n {
            let p = Vec2::new(
                x as f32 - crate::terrain::size() / 2.0 + 0.5,
                z as f32 - crate::terrain::size() / 2.0 + 0.5,
            );
            let near_wall = poly.len() >= 3
                && (in_polygon(poly, p)
                    || (0..poly.len())
                        .any(|i| dist_to_segment(p, poly[i], poly[(i + 1) % poly.len()]) < 7.0));
            if near_wall {
                b.cells[z * n + x] = true;
            }
        }
    }
    for road in &village.spec.roads {
        for seg in road.pts.windows(2) {
            let steps = (seg[0].distance(seg[1]).ceil() as usize).max(1);
            for k in 0..=steps {
                b.stamp(
                    seg[0].lerp(seg[1], k as f32 / steps as f32),
                    road.width / 2.0 + 1.4,
                );
            }
        }
    }
    // Tutto il ponte, non solo i capi: una betulla cresciuta a metà fermava chi lo attraversava
    // (segnalazione 2026-11-19_22-29-52).
    for (x, y) in &island.bridges {
        let steps = (x.distance(*y).ceil() as usize).max(1);
        for k in 0..=steps {
            b.stamp(x.lerp(*y, k as f32 / steps as f32), 3.0);
        }
    }
    for pl in &dbg.items {
        let radius = match pl.kind.as_str() {
            "campo" | "orto" => 1.6,
            "albero" => 2.2,
            "fiori" | "panchina" | "lampione" | "cartello" => 1.5,
            kind => crate::buildings::interior_half(kind).map_or(4.5, |h| h.length() + 4.5),
        };
        for p in &pl.points {
            b.stamp(*p, radius);
        }
    }
    for (c, r) in crate::world_props::tree_keep_out() {
        b.stamp(c, r + 1.0);
    }
    b
}

/// Dove mucche e pecore non vanno: il paese murato (con un margine) e gli edifici. Strade, sentieri e
/// piccoli oggetti no: prima gli animali usavano la mappa della vegetazione, che chiude ogni strada e
/// ogni oggetto in un largo cerchio, e spaventati non uscivano dal pascolo (segnalazione
/// 2026-11-28_20-20-02). Staccionate, carri e alberi li ferma il controllo davanti al muso
/// (`animals::blocked_ahead`).
pub(crate) fn animal_map(dbg: &DebugPlace, village: &VillageInfo) -> Blocked {
    let n = crate::terrain::size() as usize + 1;
    let mut b = Blocked {
        n,
        cells: vec![false; n * n],
    };
    let poly = &village.poly;
    for z in 0..n {
        for x in 0..n {
            let p = Vec2::new(
                x as f32 - crate::terrain::size() / 2.0 + 0.5,
                z as f32 - crate::terrain::size() / 2.0 + 0.5,
            );
            if poly.len() >= 3
                && (in_polygon(poly, p)
                    || (0..poly.len())
                        .any(|i| dist_to_segment(p, poly[i], poly[(i + 1) % poly.len()]) < 3.0))
            {
                b.cells[z * n + x] = true;
            }
        }
    }
    for pl in &dbg.items {
        if let Some(h) = crate::buildings::interior_half(&pl.kind) {
            for p in &pl.points {
                b.stamp(*p, h.length() + 0.8);
            }
        }
    }
    b
}

/// Quanto bosco c'è in un punto, e di che tipo.
fn forest_at(forests: &[Forest], p: Vec2) -> (f32, ForestKind) {
    let mut best = (SCATTER, ForestKind::Mixed);
    for f in forests {
        let t = (p.distance(f.center) / f.radius).clamp(0.0, 1.0);
        // Pieno fino a metà raggio, poi sfuma verso il margine.
        let t = ((t - 0.5) * 2.0).clamp(0.0, 1.0);
        let d = f.density * (1.0 - t * t * (3.0 - 2.0 * t));
        if d > best.0 {
            best = (d, f.kind);
        }
    }
    best
}

fn smooth(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Ciò che cresce in un riquadro.
#[derive(Default)]
struct Chunk {
    firs: [Vec<Place>; 3],
    broad: [Vec<Place>; 3],
    bushes: [Vec<Place>; 3],
    rocks: [Vec<Place>; 3],
    grass: Vec<Place>,
    flowers: [Vec<Place>; 4],
    /// Tronchi: piede e raggio.
    colliders: Vec<(Vec3, f32)>,
}

/// Altezza (m) della collisione dei tronchi: due volte e mezza il giocatore (1,7 m), così sopra non
/// si passa fra i rami (segnalazione 2026-11-28_19-42-00). Prima era 2,6 m.
pub const TREE_COLLIDER_H: f32 = 4.25;

/// Decide cosa cresce dove.
#[allow(clippy::too_many_lines)]
fn plant(
    field: &TerrainField,
    blocked: &Blocked,
    forests: &[Forest],
    vegetation: f32,
    only: Option<(i32, i32)>,
) -> BTreeMap<(i32, i32), Chunk> {
    let mut chunks: BTreeMap<(i32, i32), Chunk> = BTreeMap::new();
    let half = crate::terrain::size() / 2.0;
    // Limiti (m) della zona da piantare: tutto il terreno, o un riquadro con un margine per
    // i punti che lo spostamento casuale porta dentro da fuori.
    let (lo, hi) = match only {
        Some((cx, cz)) => (
            Vec2::new(cx as f32, cz as f32) * CHUNK - Vec2::splat(4.0),
            Vec2::new(cx as f32 + 1.0, cz as f32 + 1.0) * CHUNK + Vec2::splat(4.0),
        ),
        None => (Vec2::splat(-half), Vec2::splat(half)),
    };
    let key = |p: Vec2| ((p.x / CHUNK).floor() as i32, (p.y / CHUNK).floor() as i32);
    // Terra asciutta, non in pendenza forte.
    let ground = |p: Vec2| -> Option<Vec3> {
        let h = field.height_at(p.x, p.y);
        if h < 0.2 || blocked.is(p) || field.in_fresh_water(p.x, p.y) {
            return None;
        }
        let dx = field.height_at(p.x + 1.0, p.y) - field.height_at(p.x - 1.0, p.y);
        let dz = field.height_at(p.x, p.y + 1.0) - field.height_at(p.x, p.y - 1.0);
        ((dx * dx + dz * dz).sqrt() / 2.0 < 0.65).then_some(Vec3::new(p.x, h, p.y))
    };
    let grid = |step: f32| {
        let n = (crate::terrain::size() / step) as i32;
        // Indici del reticolo globale (uguale per ogni riquadro: i bordi combaciano).
        let range = |a: f32, b: f32| {
            let i0 = (((a + half) / step).floor() as i32).clamp(0, n);
            let i1 = (((b + half) / step).ceil() as i32).clamp(0, n);
            i0..i1
        };
        let (xs, zs) = (range(lo.x, hi.x), range(lo.y, hi.y));
        zs.flat_map(move |iz| {
            xs.clone()
                .map(move |ix| Vec2::new(ix as f32 * step - half, iz as f32 * step - half))
        })
    };
    let jitter = |c: Vec2, step: f32, salt: f32| {
        c + Vec2::new(hash01(c, salt) - 0.5, hash01(c, salt + 1.0) - 0.5) * step * 0.85
    };
    // Radure: il rumore apre spazi anche dentro i boschi.
    let clearing = |p: Vec2| smooth(0.18, 0.4, noise2(p.x * 0.06 + 40.0, p.y * 0.06 + 13.0));
    for c in grid(TREE_STEP) {
        let p = jitter(c, TREE_STEP, 1.0);
        let (d, kind) = forest_at(forests, p);
        if hash01(c, 3.0) >= d * clearing(p) * vegetation {
            continue;
        }
        let Some(at) = ground(p) else {
            continue;
        };
        let chunk = chunks.entry(key(p)).or_default();
        // Continente: le betulle sono le varianti 0 e 2, la quercia è la 1, più grande.
        let birch = if hash01(c, 7.0) < 0.5 { 0 } else { 2 };
        let oak = match kind {
            ForestKind::Oaks => Some(true),
            ForestKind::Birches => Some(false),
            ForestKind::OakBirch => Some(hash01(c, 4.0) < 0.45),
            _ => None,
        };
        let broad = match kind {
            ForestKind::Firs => false,
            ForestKind::Mixed => hash01(c, 4.0) < 0.5,
            _ => true,
        };
        let size = match oak {
            Some(true) => 1.35 + hash01(c, 6.0) * 0.6,
            Some(false) => 0.9 + hash01(c, 6.0) * 0.45,
            None => 0.8 + hash01(c, 6.0) * 0.55,
        };
        let place = Place {
            pos: at - Vec3::Y * 0.1,
            yaw: hash01(c, 5.0) * std::f32::consts::TAU,
            scale: size,
        };
        let v = match oak {
            Some(true) => 1,
            Some(false) => birch,
            None => (hash01(c, 7.0) * 3.0) as usize % 3,
        };
        if broad {
            chunk.broad[v].push(place);
        } else {
            chunk.firs[v].push(place);
        }
        chunk.colliders.push((at, 0.32 * place.scale));
    }
    for c in grid(3.0) {
        let p = jitter(c, 3.0, 11.0);
        let (d, _) = forest_at(forests, p);
        if hash01(c, 13.0) >= (d * 0.4 + 0.02) * vegetation {
            continue;
        }
        if let Some(at) = ground(p) {
            let v = (hash01(c, 14.0) * 3.0) as usize % 3;
            chunks.entry(key(p)).or_default().bushes[v].push(Place {
                pos: at,
                yaw: hash01(c, 15.0) * std::f32::consts::TAU,
                scale: 0.8 + hash01(c, 16.0) * 0.8,
            });
        }
    }
    for c in grid(8.0) {
        let p = jitter(c, 8.0, 21.0);
        let height = field.height_at(p.x, p.y);
        if hash01(c, 22.0) >= 0.07 + smooth(4.0, 11.0, height) * 0.25 {
            continue;
        }
        if let Some(at) = ground(p) {
            let scale = 0.35 + hash01(c, 23.0).powi(2) * 1.3;
            let v = (hash01(c, 24.0) * 3.0) as usize % 3;
            let chunk = chunks.entry(key(p)).or_default();
            // Ogni sasso, anche il più piccolo, ha la collisione della sua forma (in
            // `spawn_chunks`): prima solo quelli sopra 0,65 e come mezze sfere più larghe del
            // sasso (segnalazioni 2026-11-28_20-42-06, 20-47-20).
            chunk.rocks[v].push(Place {
                pos: at - Vec3::Y * 0.08 * scale,
                yaw: hash01(c, 25.0) * std::f32::consts::TAU,
                scale,
            });
        }
    }
    // Prati: erba alta e fiori a macchie naturali, fuori dal fitto del bosco.
    for c in grid(1.35) {
        let p = jitter(c, 1.35, 31.0);
        let meadow = noise2(p.x * 0.09 + 7.0, p.y * 0.09 + 29.0);
        let (d, _) = forest_at(forests, p);
        if meadow < 0.44 || d > 0.60 {
            continue;
        }
        let r = hash01(c, 32.0);
        if r > 0.56 * vegetation {
            continue;
        }
        let Some(at) = ground(p) else {
            continue;
        };
        let chunk = chunks.entry(key(p)).or_default();
        let place = Place {
            pos: at,
            yaw: hash01(c, 33.0) * std::f32::consts::TAU,
            scale: 0.85 + hash01(c, 34.0) * 0.55,
        };
        if meadow > 0.64 && r < 0.12 {
            chunk.flowers[(hash01(c, 35.0) * 4.0) as usize % 4].push(place);
        } else {
            chunk.grass.push(place);
        }
    }
    if let Some(key) = only {
        chunks.retain(|k, _| *k == key);
    }
    chunks
}

/// Quando appare una parte: stagione delle foglie o della fioritura.
#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub enum SeasonGate {
    Leaves,
    Blooms,
}

/// Riquadro di vegetazione.
#[derive(Component)]
pub struct NatureChunk {
    center: Vec2,
}

/// Gruppo mostrato secondo la distanza.
#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub enum NatureGroup {
    NearTrees,
    FarTrees,
    Detail,
}

/// Tutto ciò che serve alla vegetazione, costruito una volta.
struct Kit {
    fir_trunk: Handle<Mesh>,
    bark: Handle<StandardMaterial>,
    /// Corteccia di ogni variante di latifoglia.
    broad_bark: [Handle<StandardMaterial>; 3],
    needles: [Handle<FoliageWindMaterial>; 3],
    leaves: [Handle<FoliageWindMaterial>; 3],
    /// Da lontano la trasparenza si taglia più in basso, altrimenti i rami spariscono.
    needles_far: [Handle<FoliageWindMaterial>; 3],
    leaves_far: [Handle<FoliageWindMaterial>; 3],
    bushes: [Handle<FoliageWindMaterial>; 3],
    snow: Handle<FoliageWindMaterial>,
    stone: Handle<StandardMaterial>,
    flowers: Handle<FoliageWindMaterial>,
    grass: Handle<FoliageWindMaterial>,
    /// Collisione di ogni variante di sasso (guscio convesso a scala 1).
    rock_hulls: [Collider; 3],
    protos: Protos,
}

struct Protos {
    fir_trunk: Proto,
    fir: [Proto; 3],
    fir_far: [Proto; 3],
    broad_bark: [Proto; 3],
    broad_bark_far: [Proto; 3],
    broad: [Proto; 3],
    broad_far: [Proto; 3],
    bush: [Proto; 3],
    rock: [Proto; 3],
    rock_far: [Proto; 3],
    grass: Proto,
    flowers: [Proto; 4],
}

fn make_kit(
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    wind_materials: &mut Assets<FoliageWindMaterial>,
    images: &mut Assets<Image>,
    server: &AssetServer,
    pbr: &crate::pbr::PbrMaterials,
) -> Kit {
    let firs = FirAssets::new(meshes, materials, server);
    let copy = |m: &Handle<Mesh>, meshes: &Assets<Mesh>| {
        Proto::of(meshes.get(m).expect("mesh dell'abete appena creata"))
    };
    let needles_base: [StandardMaterial; 3] = firs
        .needles
        .clone()
        .map(|h| materials.get(&h).cloned().unwrap_or_default());
    let mut leaves_base: [StandardMaterial; 3] = needles_base.clone().map(|mut m| {
        m.perceptual_roughness = 0.78;
        m.diffuse_transmission = 0.32;
        m
    });
    let (birch_nor, birch_arm) = crate::pbr::bark_detail_maps(images, true);
    let (oak_nor, oak_arm) = crate::pbr::bark_detail_maps(images, false);
    let (leaf_nor, leaf_arm) = crate::pbr::leaf_detail_maps(images);
    let (oak_sprig_diff, oak_sprig_nor, oak_sprig_arm) = crate::pbr::oak_sprig_maps(images);
    let models = LEAFY_MODELS.map(|(name, ..)| load_leafy(name));
    let mut broad_bark = [firs.bark.clone(), firs.bark.clone(), firs.bark.clone()];
    for (v, (model, bark, leaf)) in LEAFY_MODELS.iter().enumerate().map(|(v, m)| (v, *m)) {
        if v != 1 && models[v].is_none() {
            warn!("[NATURE] modello {model} assente: uso la latifoglia generata");
            continue;
        }
        let is_birch = bark.starts_with("birch");
        let (b_nor, b_arm, b_tint) = if is_birch {
            (
                birch_nor.clone(),
                birch_arm.clone(),
                Color::srgb(0.88, 0.85, 0.79),
            )
        } else {
            (
                oak_nor.clone(),
                oak_arm.clone(),
                Color::srgb(0.86, 0.80, 0.72),
            )
        };
        broad_bark[v] = materials.add(StandardMaterial {
            base_color: b_tint,
            base_color_texture: Some(crate::pbr::load_tex(
                server,
                format!("textures/alberi/{bark}"),
                true,
            )),
            normal_map_texture: Some(b_nor),
            metallic_roughness_texture: Some(b_arm.clone()),
            occlusion_texture: Some(b_arm),
            perceptual_roughness: 1.0,
            ..default()
        });
        let leaf_species_tint = match v {
            0 => Color::srgb(0.95, 1.02, 0.86),
            1 => Color::WHITE,
            _ => Color::srgb(0.90, 0.94, 0.78),
        };
        let _ = (&leaf, &leaf_nor, &leaf_arm);
        // Tutte le latifoglie (Betulla, Quercia, Faggio/Castagno) usano l'atlante botanico 512×512 con foglie lobate e venature.
        leaves_base[v] = StandardMaterial {
            base_color: leaf_species_tint,
            base_color_texture: Some(oak_sprig_diff.clone()),
            normal_map_texture: Some(oak_sprig_nor.clone()),
            metallic_roughness_texture: Some(oak_sprig_arm.clone()),
            occlusion_texture: Some(oak_sprig_arm.clone()),
            diffuse_transmission: 0.38,
            shading_domain: one_engine::render::ShadingDomain::Foliage,
            subsurface_strength: 0.78,
            perceptual_roughness: 0.74,
            alpha_mode: AlphaMode::Mask(0.36),
            cull_mode: None,
            double_sided: true,
            ..default()
        };
    }
    let needles = [0, 1, 2].map(|i| {
        wind_materials.add(FoliageWindMaterial {
            base: needles_base[i].clone(),
            extension: WindSway::canopy(),
        })
    });
    let bush_bases = [
        leaves_base[1].clone(),
        needles_base[1].clone(),
        leaves_base[1].clone(),
    ];
    let bushes = [0, 1, 2].map(|i| {
        wind_materials.add(FoliageWindMaterial {
            base: bush_bases[i].clone(),
            extension: WindSway::bush(),
        })
    });
    let leaves = [0, 1, 2].map(|i| {
        wind_materials.add(FoliageWindMaterial {
            base: leaves_base[i].clone(),
            extension: WindSway::canopy(),
        })
    });
    let mut far_wind = |base: &StandardMaterial| {
        let mut m = base.clone();
        m.alpha_mode = AlphaMode::Mask(0.12);
        wind_materials.add(FoliageWindMaterial {
            base: m,
            extension: WindSway::canopy(),
        })
    };
    let needles_far = [0, 1, 2].map(|i| far_wind(&needles_base[i]));
    let leaves_far = [0, 1, 2].map(|i| far_wind(&leaves_base[i]));
    let snow_base = materials.get(&firs.snow).cloned().unwrap_or_default();
    let snow = wind_materials.add(FoliageWindMaterial {
        base: snow_base,
        extension: WindSway::canopy(),
    });
    let meadow_mat = |wind_materials: &mut Assets<FoliageWindMaterial>, trans: f32| {
        wind_materials.add(FoliageWindMaterial {
            base: StandardMaterial {
                perceptual_roughness: 0.80,
                diffuse_transmission: trans,
                shading_domain: one_engine::render::ShadingDomain::Foliage,
                subsurface_strength: 0.68,
                double_sided: true,
                cull_mode: None,
                ..default()
            },
            extension: WindSway::meadow(),
        })
    };
    let part = |v: usize, pick: fn(&LeafyTree) -> &Proto, fallback: &dyn Fn() -> Proto| {
        models[v]
            .as_ref()
            .map_or_else(fallback, |t| pick(t).clone())
    };
    let seeds = [0.3, 2.1, 4.4];
    let trunk = || Proto::of(&broadleaf_trunk());
    let _ = (&models, &part, &trunk);
    let protos = Protos {
        fir_trunk: copy(&firs.trunk, meshes).with_trunk_ao(),
        fir: [0, 1, 2].map(|i| {
            copy(&firs.foliage[i], meshes)
                .with_canopy_ao()
                .with_canopy_wind(1.1, 5.2, 1.8)
        }),
        fir_far: [0.0, 1.7, 3.9].map(|s| {
            Proto::of(&fir_foliage_far(s))
                .with_canopy_ao()
                .with_canopy_wind(1.1, 5.2, 1.8)
        }),
        broad_bark: [
            Proto::of(&botanical_oak_trunk(seeds[0])).with_trunk_ao(),
            Proto::of(&botanical_oak_trunk(seeds[1])).with_trunk_ao(),
            Proto::of(&botanical_oak_trunk(seeds[2])).with_trunk_ao(),
        ],
        broad_bark_far: [
            Proto::of(&botanical_oak_trunk_far(seeds[0])).with_trunk_ao(),
            Proto::of(&botanical_oak_trunk_far(seeds[1])).with_trunk_ao(),
            Proto::of(&botanical_oak_trunk_far(seeds[2])).with_trunk_ao(),
        ],
        broad: [
            Proto::of(&botanical_oak_foliage(seeds[0], 12))
                .with_canopy_ao()
                .with_canopy_wind(1.8, 5.6, 2.6),
            Proto::of(&botanical_oak_foliage(seeds[1], 14))
                .with_canopy_ao()
                .with_canopy_wind(1.9, 5.4, 2.8),
            Proto::of(&botanical_oak_foliage(seeds[2], 14))
                .with_canopy_ao()
                .with_canopy_wind(1.8, 5.5, 2.7),
        ],
        broad_far: [
            Proto::of(&botanical_oak_foliage(seeds[0], 4))
                .with_canopy_ao()
                .with_canopy_wind(1.8, 5.6, 2.6),
            Proto::of(&botanical_oak_foliage(seeds[1], 4))
                .with_canopy_ao()
                .with_canopy_wind(1.9, 5.4, 2.8),
            Proto::of(&botanical_oak_foliage(seeds[2], 4))
                .with_canopy_ao()
                .with_canopy_wind(1.8, 5.5, 2.7),
        ],
        bush: [
            Proto::of(&broadleaf_bush(0.5))
                .with_canopy_ao()
                .with_canopy_wind(0.05, 0.95, 0.75),
            Proto::of(&bush(1.9))
                .with_canopy_ao()
                .with_canopy_wind(0.05, 0.95, 0.75),
            Proto::of(&broadleaf_bush(3.3))
                .with_canopy_ao()
                .with_canopy_wind(0.05, 0.95, 0.75),
        ],
        rock: [0.7, 2.9, 5.1].map(|s| Proto::of(&rock(s))),
        rock_far: [0.7, 2.9, 5.1].map(|s| Proto::of(&rock_lod(s, 1))),
        grass: Proto::of(&grass_tuft(0.4)).with_stem_wind(0.42),
        flowers: [
            [0.95, 0.45, 0.7, 1.0],
            [0.98, 0.85, 0.25, 1.0],
            [0.96, 0.96, 0.92, 1.0],
            [0.6, 0.4, 0.9, 1.0],
        ]
        .map(|c| Proto::of(&flower(c)).with_stem_wind(0.32)),
    };
    Kit {
        fir_trunk: firs.trunk.clone(),
        bark: firs.bark.clone(),
        broad_bark,
        needles,
        leaves,
        needles_far,
        leaves_far,
        bushes,
        snow,
        stone: pbr.get(crate::pbr::Mat::Stone),
        flowers: meadow_mat(wind_materials, 0.28),
        grass: meadow_mat(wind_materials, 0.38),
        // Una volta per variante: le copie la scalano e la ruotano col loro `Transform`.
        rock_hulls: [0, 1, 2].map(|v| rock_hull(&protos.rock[v].pos)),
        protos,
    }
}

/// Vertici del sasso della variante `v` (a scala 1), per le prove.
#[cfg(test)]
pub(crate) fn rock_points(v: usize) -> Vec<Vec3> {
    attr3(&rock([0.7, 2.9, 5.1][v]), Mesh::ATTRIBUTE_POSITION)
}

/// Collisione di un sasso: il guscio convesso dei vertici della sua mesh.
fn rock_hull(points: &[Vec3]) -> Collider {
    Collider::convex_hull(points).unwrap_or_else(|| Collider::sphere(0.6))
}

/// Costruisce i riquadri.
/// Mesh unite di un gruppo di alberi e rocce (vicini con ombre piene, lontani leggeri senza ombre).
struct TreeMeshes {
    fir_trunk: Option<Mesh>,
    rocks: Option<Mesh>,
    firs: [Option<Mesh>; 3],
    bark: [Option<Mesh>; 3],
    broad: [Option<Mesh>; 3],
}

/// Tutte le mesh unite di un riquadro, calcolate prima dello spawn.
struct ChunkMeshes {
    groups: [TreeMeshes; 2],
    bushes: [Option<Mesh>; 3],
    grass: Option<Mesh>,
    flowers: Option<Mesh>,
}

/// Fonde le copie se ce ne sono (come i controlli `is_empty` dello spawn).
fn merge_some(proto: &Proto, places: &[Place]) -> Option<Mesh> {
    (!places.is_empty()).then(|| merge(proto, places))
}

/// Fonde in una sola mesh tutte le varianti che condividono lo stesso materiale nel riquadro.
fn merge_variants<const N: usize>(protos: &[Proto; N], lists: &[Vec<Place>; N]) -> Option<Mesh> {
    let total_v: usize = (0..N).map(|v| protos[v].pos.len() * lists[v].len()).sum();
    if total_v == 0 {
        return None;
    }
    let total_i: usize = (0..N).map(|v| protos[v].idx.len() * lists[v].len()).sum();
    let has_sway = protos[0].sway.is_some();
    let has_tan = protos[0].tan.is_some();
    let has_col = protos[0].col.is_some();
    let (mut pos, mut nor, mut uv) = (
        Vec::with_capacity(total_v),
        Vec::with_capacity(total_v),
        Vec::with_capacity(total_v),
    );
    let mut uv_b = has_sway.then(|| Vec::with_capacity(total_v));
    let mut tan = has_tan.then(|| Vec::with_capacity(total_v));
    let mut col = has_col.then(|| Vec::with_capacity(total_v));
    let mut idx = Vec::with_capacity(total_i);
    for v in 0..N {
        let proto = &protos[v];
        for place in &lists[v] {
            let base = pos.len() as u32;
            let rot = Quat::from_rotation_y(place.yaw);
            for p in &proto.pos {
                pos.push((place.pos + rot * (*p * place.scale)).to_array());
            }
            for n in &proto.nor {
                nor.push((rot * *n).to_array());
            }
            uv.extend_from_slice(&proto.uv);
            if let (Some(out), Some(src)) = (&mut uv_b, &proto.sway) {
                let phase = (place.pos.x * 0.173 + place.pos.z * 0.291).rem_euclid(1.0);
                for &w in src {
                    out.push([w, phase]);
                }
            }
            if let (Some(out), Some(src)) = (&mut tan, &proto.tan) {
                for t in src {
                    let tv = rot * Vec3::new(t[0], t[1], t[2]);
                    out.push([tv.x, tv.y, tv.z, t[3]]);
                }
            }
            if let (Some(out), Some(src)) = (&mut col, &proto.col) {
                out.extend_from_slice(src);
            }
            idx.extend(proto.idx.iter().map(|i| i + base));
        }
    }
    let mut m = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    );
    m.insert_attribute(Mesh::ATTRIBUTE_POSITION, pos);
    m.insert_attribute(Mesh::ATTRIBUTE_NORMAL, nor);
    m.insert_attribute(Mesh::ATTRIBUTE_UV_0, uv);
    if let Some(b) = uv_b {
        m.insert_attribute(Mesh::ATTRIBUTE_UV_1, b);
    }
    if let Some(t) = tan {
        m.insert_attribute(Mesh::ATTRIBUTE_TANGENT, t);
    }
    if let Some(c) = col {
        m.insert_attribute(Mesh::ATTRIBUTE_COLOR, c);
    }
    m.insert_indices(Indices::U32(idx));
    Some(m)
}

impl ChunkMeshes {
    fn of(p: &Protos, c: &Chunk) -> Self {
        let firs_all: Vec<Place> = c.firs.iter().flatten().copied().collect();
        let trees = |fir_set: &[Proto; 3],
                     broad_set: &[Proto; 3],
                     bark_set: &[Proto; 3],
                     rock_set: &[Proto; 3]| TreeMeshes {
            fir_trunk: merge_some(&p.fir_trunk, &firs_all),
            rocks: merge_variants(rock_set, &c.rocks),
            firs: [0, 1, 2].map(|v| merge_some(&fir_set[v], &c.firs[v])),
            bark: [0, 1, 2].map(|v| merge_some(&bark_set[v], &c.broad[v])),
            broad: [0, 1, 2].map(|v| merge_some(&broad_set[v], &c.broad[v])),
        };
        Self {
            groups: [
                trees(&p.fir, &p.broad, &p.broad_bark, &p.rock),
                trees(&p.fir_far, &p.broad_far, &p.broad_bark_far, &p.rock_far),
            ],
            bushes: [0, 1, 2].map(|v| merge_some(&p.bush[v], &c.bushes[v])),
            grass: merge_some(&p.grass, &c.grass),
            flowers: merge_variants(&p.flowers, &c.flowers),
        }
    }
}

fn spawn_chunks(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    kit: &Kit,
    chunks: BTreeMap<(i32, i32), Chunk>,
) {
    // Le mesh unite di ogni riquadro sono indipendenti: si fondono su tutti i core, poi si
    // aggiungono e si creano le entità in serie, nello stesso ordine di prima (ADR 0056).
    let list: Vec<((i32, i32), Chunk)> = chunks.into_iter().collect();
    let merged = crate::par::map(list.len(), |i| ChunkMeshes::of(&kit.protos, &list[i].1));
    for (((cx, cz), c), m) in list.into_iter().zip(merged) {
        let ChunkMeshes {
            groups,
            bushes,
            grass,
            flowers,
        } = m;
        let center = Vec2::new((cx as f32 + 0.5) * CHUNK, (cz as f32 + 0.5) * CHUNK);
        // I piedi dei tronchi hanno la quota del terreno usata per piantarli: bastano per il
        // controllo degli appoggi.
        let feet: Vec<Vec3> = c.colliders.iter().take(6).map(|(at, _)| *at).collect();
        let mut chunk = commands.spawn((
            SceneNode,
            NatureChunk { center },
            RigidBody::Static,
            Transform::default(),
            Visibility::default(),
            crate::props::GroundLabel(format!("vegetazione {cx},{cz}")),
        ));
        if !feet.is_empty() {
            chunk.insert(crate::props::GroundCheck::Points(feet));
        }
        chunk.with_children(|root| {
            for (at, radius) in &c.colliders {
                root.spawn((
                    Collider::cylinder(*radius, TREE_COLLIDER_H),
                    Transform::from_translation(*at + Vec3::Y * (TREE_COLLIDER_H / 2.0 - 0.4)),
                ));
            }
            // Sassi: il guscio convesso della loro mesh, scalato e ruotato come la copia.
            for (v, places) in c.rocks.iter().enumerate() {
                for place in places {
                    root.spawn((
                        kit.rock_hulls[v].clone(),
                        Transform::from_translation(place.pos)
                            .with_rotation(Quat::from_rotation_y(place.yaw))
                            .with_scale(Vec3::splat(place.scale)),
                    ));
                }
            }
            for (group, trees) in [NatureGroup::NearTrees, NatureGroup::FarTrees]
                .into_iter()
                .zip(groups)
            {
                let far = group == NatureGroup::FarTrees;
                let TreeMeshes {
                    fir_trunk,
                    rocks,
                    firs,
                    bark,
                    broad,
                } = trees;
                root.spawn((group, Transform::default(), Visibility::Hidden))
                    .with_children(|g| {
                        if let Some(mesh) = fir_trunk {
                            let mut e = g.spawn((
                                Mesh3d(meshes.add(mesh)),
                                MeshMaterial3d(kit.bark.clone()),
                            ));
                            if far {
                                e.insert(NotShadowCaster);
                            }
                        }
                        if let Some(mesh) = rocks {
                            let mut e = g.spawn((
                                Mesh3d(meshes.add(mesh)),
                                MeshMaterial3d(kit.stone.clone()),
                            ));
                            if far {
                                e.insert(NotShadowCaster);
                            }
                        }
                        for (v, ((fir, bark), broad)) in
                            firs.into_iter().zip(bark).zip(broad).enumerate()
                        {
                            if let Some(fir) = fir {
                                let mesh = meshes.add(fir);
                                let mut e = g.spawn((
                                    SeasonLeaf(v),
                                    Mesh3d(mesh.clone()),
                                    MeshMaterial3d(if far {
                                        kit.needles_far[v].clone()
                                    } else {
                                        kit.needles[v].clone()
                                    }),
                                ));
                                if far {
                                    e.insert(NotShadowCaster);
                                }
                                g.spawn((
                                    SeasonSnowRoof,
                                    Mesh3d(mesh),
                                    MeshMaterial3d(kit.snow.clone()),
                                    Transform::from_xyz(0.0, 0.04, 0.0),
                                    Visibility::Hidden,
                                    NotShadowCaster,
                                ));
                            }
                            if let (Some(bark), Some(broad)) = (bark, broad) {
                                let mut trunk = g.spawn((
                                    Mesh3d(meshes.add(bark)),
                                    MeshMaterial3d(kit.broad_bark[v].clone()),
                                ));
                                if far {
                                    trunk.insert(NotShadowCaster);
                                }
                                let mut e = g.spawn((
                                    SeasonLeaf(v),
                                    SeasonGate::Leaves,
                                    Mesh3d(meshes.add(broad)),
                                    MeshMaterial3d(if far {
                                        kit.leaves_far[v].clone()
                                    } else {
                                        kit.leaves[v].clone()
                                    }),
                                ));
                                if far {
                                    e.insert(NotShadowCaster);
                                }
                            }
                        }
                    });
            }
            root.spawn((
                NatureGroup::Detail,
                Transform::default(),
                Visibility::Hidden,
            ))
            .with_children(|g| {
                for (v, mesh) in bushes.into_iter().enumerate() {
                    if let Some(mesh) = mesh {
                        g.spawn((
                            SeasonLeaf(v),
                            Mesh3d(meshes.add(mesh)),
                            MeshMaterial3d(kit.bushes[v].clone()),
                            NotShadowCaster,
                        ));
                    }
                }
                if let Some(mesh) = grass {
                    g.spawn((
                        SeasonGround { sand: false },
                        Mesh3d(meshes.add(mesh)),
                        MeshMaterial3d(kit.grass.clone()),
                        NotShadowCaster,
                    ));
                }
                if let Some(mesh) = flowers {
                    g.spawn((
                        SeasonGate::Blooms,
                        Mesh3d(meshes.add(mesh)),
                        MeshMaterial3d(kit.flowers.clone()),
                        NotShadowCaster,
                    ));
                }
            });
        });
    }
    let _ = &kit.fir_trunk;
}

/// Sistema: pianta tutto quando il terreno è pronto, dopo un reset o se cambia la densità.
#[allow(clippy::too_many_arguments)]
pub fn sync_nature(
    mut commands: Commands,
    field: Option<Res<TerrainField>>,
    dbg: Res<DebugPlace>,
    village: Res<VillageInfo>,
    settings: Res<crate::audio::AudioSettings>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut wind_materials: ResMut<Assets<FoliageWindMaterial>>,
    mut images: ResMut<Assets<Image>>,
    server: Res<AssetServer>,
    pbr: Res<crate::pbr::PbrMaterials>,
    existing: Query<Entity, With<NatureChunk>>,
    mut built: Local<Option<(u32, u8)>>,
) {
    // Solo col terreno di questa regione (dopo un viaggio quello vecchio resta per un attimo).
    let Some(field) = field.filter(|f| f.is_current()) else {
        return;
    };
    // Il continente è troppo grande per piantarlo tutto insieme: ci pensa `stream_nature`.
    if village.poly.len() < 3 || crate::region::current() != crate::region::Region::Isola {
        *built = None;
        return;
    }
    let want = (dbg.revision(), settings.gfx.vegetation);
    let wiped = existing.is_empty() && built.is_some();
    if *built == Some(want) && !wiped {
        return;
    }
    *built = Some(want);
    for e in &existing {
        commands.entity(e).despawn();
    }
    let island = crate::water::load_spec();
    let blocked = blocked_map(&dbg, &village, &island);
    let chunks = plant(
        &field,
        &blocked,
        &island.forests,
        f32::from(settings.gfx.vegetation) / 100.0,
        None,
    );
    let trees: usize = chunks
        .values()
        .map(|c| c.firs.iter().chain(&c.broad).map(Vec::len).sum::<usize>())
        .sum();
    info!("[NATURE] {} riquadri, {trees} alberi", chunks.len());
    let kit = make_kit(
        &mut meshes,
        &mut materials,
        &mut wind_materials,
        &mut images,
        &server,
        &pbr,
    );
    spawn_chunks(&mut commands, &mut meshes, &kit, chunks);
}

/// Riquadri attorno al giocatore tenuti sul continente (raggio in riquadri) e oltre cui spariscono.
const STREAM_NEAR: i32 = 6;
const STREAM_FAR: i32 = 8;
/// Riquadri piantati per volta, per non fermare il gioco.
const STREAM_BATCH: usize = 3;

/// Stato della vegetazione a zone del continente.
#[derive(Default)]
pub struct Stream {
    kit: Option<Kit>,
    blocked: Option<Blocked>,
    forests: Vec<Forest>,
    /// Riquadri senza niente (lago, mare, paese): non si ripiantano a ogni giro.
    empty: std::collections::HashSet<(i32, i32)>,
    built: Option<(u32, u8)>,
    timer: f32,
}

/// Sistema (continente): pianta i riquadri vicini al giocatore e toglie quelli lontani.
/// Sull'isola tutto resta piantato insieme da [`sync_nature`].
#[allow(clippy::too_many_arguments)]
pub fn stream_nature(
    mut commands: Commands,
    time: Res<Time>,
    field: Option<Res<TerrainField>>,
    dbg: Res<DebugPlace>,
    village: Res<VillageInfo>,
    settings: Res<crate::audio::AudioSettings>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut wind_materials: ResMut<Assets<FoliageWindMaterial>>,
    mut images: ResMut<Assets<Image>>,
    server: Res<AssetServer>,
    pbr: Res<crate::pbr::PbrMaterials>,
    existing: Query<(Entity, &NatureChunk)>,
    player: Query<&GlobalTransform, With<crate::player::Player>>,
    mut st: Local<Stream>,
) {
    if crate::region::current() == crate::region::Region::Isola {
        if st.built.is_some() {
            *st = Stream::default();
        }
        return;
    }
    let (Some(field), Ok(player)) = (field.filter(|f| f.is_current()), player.single()) else {
        return;
    };
    if village.poly.len() < 3 {
        return;
    }
    let want = (dbg.revision(), settings.gfx.vegetation);
    if st.built != Some(want) {
        for (e, _) in &existing {
            commands.entity(e).despawn();
        }
        let island = crate::water::load_spec();
        st.blocked = Some(blocked_map(&dbg, &village, &island));
        st.forests = island.forests;
        st.empty.clear();
        if st.kit.is_none() {
            st.kit = Some(make_kit(
                &mut meshes,
                &mut materials,
                &mut wind_materials,
                &mut images,
                &server,
                &pbr,
            ));
        }
        st.built = Some(want);
        st.timer = 0.0;
        info!(
            "[NATURE] continente: vegetazione a zone ({} boschi)",
            st.forests.len()
        );
        return;
    }
    st.timer -= time.delta_secs();
    if st.timer > 0.0 {
        return;
    }
    st.timer = 0.2;
    let key = |p: Vec2| ((p.x / CHUNK).floor() as i32, (p.y / CHUNK).floor() as i32);
    let p = player.translation();
    let here = key(Vec2::new(p.x, p.z));
    let far = |k: (i32, i32)| (k.0 - here.0).abs().max((k.1 - here.1).abs());
    let mut loaded = std::collections::HashSet::new();
    for (e, chunk) in &existing {
        let k = key(chunk.center);
        if far(k) > STREAM_FAR {
            commands.entity(e).despawn();
        } else {
            loaded.insert(k);
        }
    }
    // I più vicini per primi.
    let mut wanted: Vec<(i32, i32)> = (-STREAM_NEAR..=STREAM_NEAR)
        .flat_map(|dz| (-STREAM_NEAR..=STREAM_NEAR).map(move |dx| (here.0 + dx, here.1 + dz)))
        .filter(|k| !loaded.contains(k) && !st.empty.contains(k))
        .collect();
    wanted.sort_by_key(|k| far(*k));
    let vegetation = f32::from(settings.gfx.vegetation) / 100.0;
    let st = &mut *st;
    let (Some(blocked), Some(kit)) = (&st.blocked, &st.kit) else {
        return;
    };
    for k in wanted.into_iter().take(STREAM_BATCH) {
        let chunks = plant(&field, blocked, &st.forests, vegetation, Some(k));
        if chunks.is_empty() {
            st.empty.insert(k);
        } else {
            spawn_chunks(&mut commands, &mut meshes, kit, chunks);
        }
    }
}

/// Sistema: mostra la versione giusta di ogni riquadro secondo la distanza.
#[allow(clippy::type_complexity)]
pub fn nature_lod(
    time: Res<Time>,
    mut timer: Local<f32>,
    player: Query<&GlobalTransform, With<crate::player::Player>>,
    chunks: Query<(&NatureChunk, &Children)>,
    mut groups: Query<(&NatureGroup, &mut Visibility)>,
    settings: Res<crate::audio::AudioSettings>,
) {
    *timer -= time.delta_secs();
    if *timer > 0.0 {
        return;
    }
    *timer = 0.4;
    let Ok(player) = player.single() else {
        return;
    };
    let p = player.translation();
    let here = Vec2::new(p.x, p.z);
    // Erba, fiori e cespugli: più vicini solo se lo chiede la grafica (ADR 0057).
    let detail = match settings.gfx.grass_distance {
        0 => NEAR_DETAIL,
        d => f32::from(d).min(NEAR_DETAIL),
    };
    for (chunk, children) in &chunks {
        let d = chunk.center.distance(here);
        for child in children {
            if let Ok((group, mut vis)) = groups.get_mut(*child) {
                let show = match group {
                    NatureGroup::NearTrees => d < NEAR_TREES,
                    NatureGroup::FarTrees => d >= NEAR_TREES,
                    NatureGroup::Detail => d < detail,
                };
                let wanted = if show {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                };
                if *vis != wanted {
                    *vis = wanted;
                }
            }
        }
    }
}

/// Sistema: le latifoglie perdono le foglie d'inverno, i fiori sbocciano nella loro stagione.
pub fn apply_nature_season(
    season: Res<SeasonLook>,
    mut gates: Query<(&SeasonGate, &mut Visibility)>,
    fresh: Query<(), Added<SeasonGate>>,
) {
    if !season.is_changed() && fresh.is_empty() {
        return;
    }
    for (gate, mut vis) in &mut gates {
        let show = match gate {
            SeasonGate::Leaves => season.0.snow < 0.2,
            SeasonGate::Blooms => season.0.flowers > 0.3,
        };
        *vis = if show {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }
}

/// Sistema: trasmette direzione e forza del vento ai materiali della vegetazione solo quando cambia.
fn update_wind_sway(
    wind: Res<crate::seasons::Wind>,
    mut materials: ResMut<Assets<FoliageWindMaterial>>,
    mut last: Local<Vec2>,
) {
    if wind.0.distance_squared(*last) < 0.0025 {
        return;
    }
    *last = wind.0;
    for (_, mut mat) in materials.iter_mut() {
        mat.extension.wind_params.x = wind.0.x;
        mat.extension.wind_params.y = wind.0.y;
    }
}

pub fn plugin(app: &mut App) {
    app.add_plugins(MaterialPlugin::<FoliageWindMaterial>::default())
        .add_systems(
            Update,
            (
                sync_nature,
                stream_nature,
                nature_lod,
                apply_nature_season,
                update_wind_sway,
            ),
        );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn forests_fade_towards_their_edge() {
        let forests = [Forest {
            center: Vec2::ZERO,
            radius: 20.0,
            density: 1.0,
            kind: ForestKind::Firs,
        }];
        assert_eq!(forest_at(&forests, Vec2::ZERO).0, 1.0);
        let mid = forest_at(&forests, Vec2::new(10.0, 0.0)).0;
        assert_eq!(mid, 1.0, "pieno fino a metà raggio");
        let edge = forest_at(&forests, Vec2::new(16.0, 0.0)).0;
        assert!(edge > SCATTER && edge < 1.0);
        assert_eq!(forest_at(&forests, Vec2::new(40.0, 0.0)).0, SCATTER);
    }

    #[test]
    fn merging_multiplies_vertices_and_moves_them() {
        let proto = Proto::of(&grass_tuft(0.1));
        let places = [
            Place {
                pos: Vec3::new(5.0, 1.0, 2.0),
                yaw: 0.0,
                scale: 1.0,
            },
            Place {
                pos: Vec3::new(-5.0, 2.0, 0.0),
                yaw: 1.0,
                scale: 2.0,
            },
        ];
        let m = merge(&proto, &places);
        assert_eq!(m.count_vertices(), proto.pos.len() * 2);
        let Some(VertexAttributeValues::Float32x3(pos)) = m.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            panic!("senza posizioni");
        };
        assert!((pos[0][0] - (5.0 + proto.pos[0].x)).abs() < 1e-4);
        let Some(Indices::U32(idx)) = m.indices() else {
            panic!("senza indici");
        };
        assert_eq!(*idx.iter().max().unwrap() as usize, m.count_vertices() - 1);
    }

    #[test]
    fn blocked_cells_are_marked_within_the_radius() {
        let n = crate::terrain::size() as usize + 1;
        let mut b = Blocked {
            n,
            cells: vec![false; n * n],
        };
        b.stamp(Vec2::new(10.5, 10.5), 3.0);
        assert!(b.is(Vec2::new(12.5, 10.5)));
        assert!(!b.is(Vec2::new(20.5, 10.5)));
        // Fuori dalla mappa non si pianta.
        assert!(b.is(Vec2::new(900.0, 0.0)));
    }
}
