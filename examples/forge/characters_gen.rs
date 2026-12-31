//! Generatore procedurale deterministico dei 28 modelli umanoidi 3D originali ad alto dettaglio
//! (`assets/models/characters/<nome>.gltf` + `.bin` + `textures/*.png`, inclusa la protagonista
//! principale `giocatrice`, `giocatore` e 26 archetipi NPC sartoriali e fisionomici distinti) e
//! delle 16 clip d'animazione scheletrica (`assets/models/characters/animations.gltf` + `animations.bin`).
//!
//! 100% codice e geometria originali del progetto (GPLv3): nessun modello o keyframe di terze parti.

use glam::{Mat4, Quat, Vec2, Vec3, Vec4};
use image::{Rgba, RgbaImage};
use rayon::prelude::*;
use serde_json::{Value, json};
use std::f32::consts::{FRAC_PI_2, PI, TAU};
use std::fs;
use std::path::Path;

// Indici fissi dello scheletro umanoide a 25 nodi (0 = Armature contenitore, 1..25 = 24 articolazioni).
const B_ROOT: usize = 0;
const B_PELVIS: usize = 1;
const B_SPINE1: usize = 2;
const B_SPINE2: usize = 3;
const B_SPINE3: usize = 4;
const B_NECK: usize = 5;
const B_HEAD: usize = 6;
const B_CLAV_L: usize = 7;
const B_UARM_L: usize = 8;
const B_LARM_L: usize = 9;
const B_HAND_L: usize = 10;
const B_MID_L: usize = 11;
const B_CLAV_R: usize = 12;
const B_UARM_R: usize = 13;
const B_LARM_R: usize = 14;
const B_HAND_R: usize = 15;
const B_MID_R: usize = 16;
const B_THIGH_L: usize = 17;
const B_CALF_L: usize = 18;
const B_FOOT_L: usize = 19;
const B_BALL_L: usize = 20;
const B_THIGH_R: usize = 21;
const B_CALF_R: usize = 22;
const B_FOOT_R: usize = 23;
const B_BALL_R: usize = 24;
const NUM_JOINTS: usize = 25;

#[derive(Clone)]
struct JointDef {
    name: &'static str,
    parent: Option<usize>,
    translation: Vec3,
    rotation: Quat,
}

/// Larghezza anatomica dell'articolazione gleno-omerale della spalla dal piano mediano (`±0.200 m`,
/// ampiezza bi-omerale `40 cm`), usata sia dallo scheletro sia da tutte le maniche/braccia/mani.
const ARM_PIVOT_X: f32 = 0.200;

fn build_skeleton() -> Vec<JointDef> {
    let down = Quat::from_rotation_z(PI);
    vec![
        JointDef {
            name: "root",
            parent: None,
            translation: Vec3::ZERO,
            rotation: Quat::IDENTITY,
        },
        JointDef {
            name: "pelvis",
            parent: Some(B_ROOT),
            translation: Vec3::new(0.0, 0.92, 0.0),
            rotation: Quat::IDENTITY,
        },
        JointDef {
            name: "spine_01",
            parent: Some(B_PELVIS),
            translation: Vec3::new(0.0, 0.09, 0.0),
            rotation: Quat::IDENTITY,
        },
        JointDef {
            name: "spine_02",
            parent: Some(B_SPINE1),
            translation: Vec3::new(0.0, 0.14, 0.0),
            rotation: Quat::IDENTITY,
        },
        JointDef {
            name: "spine_03",
            parent: Some(B_SPINE2),
            translation: Vec3::new(0.0, 0.16, 0.0),
            rotation: Quat::IDENTITY,
        },
        JointDef {
            name: "neck_01",
            parent: Some(B_SPINE3),
            translation: Vec3::new(0.0, 0.18, 0.005),
            rotation: Quat::IDENTITY,
        },
        JointDef {
            name: "Head",
            parent: Some(B_NECK),
            translation: Vec3::new(0.0, 0.09, 0.01),
            rotation: Quat::IDENTITY,
        },
        // Braccio sinistro (+X)
        JointDef {
            name: "clavicle_l",
            parent: Some(B_SPINE3),
            translation: Vec3::new(0.055, 0.14, 0.0),
            rotation: Quat::IDENTITY,
        },
        JointDef {
            name: "upperarm_l",
            parent: Some(B_CLAV_L),
            translation: Vec3::new(ARM_PIVOT_X - 0.055, -0.015, 0.0),
            rotation: down,
        },
        JointDef {
            name: "lowerarm_l",
            parent: Some(B_UARM_L),
            translation: Vec3::new(0.0, 0.265, 0.0),
            rotation: Quat::IDENTITY,
        },
        JointDef {
            name: "hand_l",
            parent: Some(B_LARM_L),
            translation: Vec3::new(0.0, 0.245, 0.0),
            rotation: Quat::IDENTITY,
        },
        JointDef {
            name: "middle_01_l",
            parent: Some(B_HAND_L),
            translation: Vec3::new(0.0, 0.088, 0.0),
            rotation: Quat::IDENTITY,
        },
        // Braccio destro (-X)
        JointDef {
            name: "clavicle_r",
            parent: Some(B_SPINE3),
            translation: Vec3::new(-0.055, 0.14, 0.0),
            rotation: Quat::IDENTITY,
        },
        JointDef {
            name: "upperarm_r",
            parent: Some(B_CLAV_R),
            translation: Vec3::new(-(ARM_PIVOT_X - 0.055), -0.015, 0.0),
            rotation: down,
        },
        JointDef {
            name: "lowerarm_r",
            parent: Some(B_UARM_R),
            translation: Vec3::new(0.0, 0.265, 0.0),
            rotation: Quat::IDENTITY,
        },
        JointDef {
            name: "hand_r",
            parent: Some(B_LARM_R),
            translation: Vec3::new(0.0, 0.245, 0.0),
            rotation: Quat::IDENTITY,
        },
        JointDef {
            name: "middle_01_r",
            parent: Some(B_HAND_R),
            translation: Vec3::new(0.0, 0.088, 0.0),
            rotation: Quat::IDENTITY,
        },
        // Gamba sinistra (+X)
        JointDef {
            name: "thigh_l",
            parent: Some(B_PELVIS),
            translation: Vec3::new(0.092, -0.03, 0.0),
            rotation: down,
        },
        JointDef {
            name: "calf_l",
            parent: Some(B_THIGH_L),
            translation: Vec3::new(0.0, 0.41, 0.014),
            rotation: Quat::IDENTITY,
        },
        JointDef {
            name: "foot_l",
            parent: Some(B_CALF_L),
            translation: Vec3::new(0.0, 0.395, -0.014),
            rotation: Quat::IDENTITY,
        },
        JointDef {
            name: "ball_l",
            parent: Some(B_FOOT_L),
            translation: Vec3::new(0.0, 0.065, 0.125),
            rotation: Quat::IDENTITY,
        },
        // Gamba destra (-X)
        JointDef {
            name: "thigh_r",
            parent: Some(B_PELVIS),
            translation: Vec3::new(-0.092, -0.03, 0.0),
            rotation: down,
        },
        JointDef {
            name: "calf_r",
            parent: Some(B_THIGH_R),
            translation: Vec3::new(0.0, 0.41, 0.014),
            rotation: Quat::IDENTITY,
        },
        JointDef {
            name: "foot_r",
            parent: Some(B_CALF_R),
            translation: Vec3::new(0.0, 0.395, -0.014),
            rotation: Quat::IDENTITY,
        },
        JointDef {
            name: "ball_r",
            parent: Some(B_FOOT_R),
            translation: Vec3::new(0.0, 0.065, 0.125),
            rotation: Quat::IDENTITY,
        },
    ]
}

fn compute_bind_matrices(joints: &[JointDef]) -> Vec<Mat4> {
    let mut world = vec![Mat4::IDENTITY; joints.len()];
    for (i, j) in joints.iter().enumerate() {
        let local = Mat4::from_rotation_translation(j.rotation, j.translation);
        world[i] = match j.parent {
            Some(p) => world[p] * local,
            None => local,
        };
    }
    world
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum HairStyle {
    ProtagonistHalfBraid,
    AdventurerParted,
    WayfarerBeard,
    RogueHood,
    RogueHoodBeard,
    GuardHelm,
    GuardHelmBeard,
    GuardHelmClean,
    PriestShortBeard,
    VillagerWavy,
    VillagerCroppedBeard,
    RangerBraid,
    LongWaves,
    GatheredBun,
    TousledYouth,
    ThickMustache,
    ElderLongBeard,
    SailorFullBeard,
    CrownBraids,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Headgear {
    None,
    /// Cappello rustico a tesa larga intrecciato per contadini, apicoltori e viandanti di campagna.
    PeasantBrimHat,
    /// Berretta morbida pieghettata (`chaperon`) per mercanti e borghesi.
    MerchantBeret,
    /// Cuffia soffice in lino chiaro per fornaia e mugnaio.
    MillerCoif,
    /// Fazzoletto da capo tradizionale annodato sulla nuca per le anziane del paese.
    ElderKerchief,
    /// Berretto di lana marina a coste con risvolto per pescatori e guardiano del faro.
    SailorWatchCap,
    /// Fascia da lavoro in cuoio annodata sulla fronte per carpentieri, carbonai e predoni.
    ArtisanHeadband,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum OutfitStyle {
    /// Protagonista (`giocatrice` / `giocatore`): camicia di lino a V + farsetto da viaggio con spallaccio trapuntato, bandoliera e bracciali.
    AdventurerBrigandine,
    /// Viandante: mantello da viaggio con fermaglio in bronzo sopra tunica di lana e borsa a tracolla.
    WayfarerCloak,
    /// Ladro: cappuccio drappeggiato in panno scuro, sciarpa asimmetrica e cinghie incrociate.
    RogueCowl,
    /// Guardia: gambeson trapuntato, sopravveste civica, corazza/spallacci/scarselle d'acciaio rivettato ed elmo a cappello d'arme.
    TownGuardArmor,
    /// Prete / Anziano: tonaca lunga pieghettata con colletto bianco e scapolare/stola liturgica.
    ClericCassock,
    /// Oste / Mercante / Mugnaio (`civile-m-ocra`): maniche di camicia in lino rimboccate, panciotto allacciato e mezzo grembiule.
    MerchantWaistcoat,
    /// Fabbro / Falegname / Contadino (`civile-m-rosso`): corporatura robusta, maniche rimboccate e grembiule intero da lavoro.
    ArtisanApron,
    /// Pescatore / Giovane costiero (`civile-m-verde`): camicia di lino grezzo con maniche a tre quarti, casacca marina e fascia sulle spalle.
    CoastalTunic,
    /// Arciera (`arciera`): maniche in lino chiaro sotto corpetto d'arciere in panno verde, pellegrina asimmetrica e bandoliera.
    RangerDoublet,
    /// Erborista / Anziana saggia (`civile-f-viola`): veste lunga con sottoveste in lino e ampio scialle di lana incrociato sul petto.
    HerbalistShawlGown,
    /// Fornaia / Locandiera / Tessitrice (`civile-f-rosa`): camicetta di lino a tre quarti, bustino allacciato, gonna ampia e grembiule tessuto.
    VillagerBodiceApron,
}

/// Morfologia facciale individuale per evitare l'effetto "cloni".
#[derive(Clone, Copy)]
struct FaceProfile {
    /// Fattore larghezza mandibola (1.0 = neutro, >1 mascella più squadrata, <1 ovale affusolato).
    jaw_width: f32,
    /// Prominenza del mento in metri.
    chin_fwd: f32,
    /// Pienezza di zigomi e guance.
    cheek_full: f32,
    /// Sporgenza dell'arcata sopraccigliare.
    brow_ridge: f32,
    /// Lunghezza/sporgenza del naso (fattore).
    nose_proj: f32,
    /// Larghezza delle pinne nasali (fattore).
    nose_width: f32,
    /// Età epidermica / solchi nasolabiali (0.0 giovane .. 1.0 anziano).
    maturity: f32,
    /// Quadrante dell'atlante `eye_iris.png` (0 = verde-nocciola, 1 = ambra caldo, 2 = azzurro-acciaio, 3 = castano profondo).
    iris_quadrant: u8,
    /// Corporatura spalle/torace (1.0 = normale, 1.07 = fabbro robusto, 0.96 = snello).
    build_width: f32,
}

#[derive(Clone, Copy)]
struct CharSpec {
    name: &'static str,
    female: bool,
    skin_rgb: [f32; 3],
    hair_rgb: [f32; 3],
    tunic_rgb: [f32; 3],
    linen_rgb: [f32; 3],
    accent_rgb: [f32; 3],
    trousers_rgb: [f32; 3],
    leather_rgb: [f32; 3],
    metal_rgb: [f32; 3],
    hair_style: HairStyle,
    headgear: Headgear,
    outfit: OutfitStyle,
    face: FaceProfile,
}

const CHARACTERS: [CharSpec; 28] = [
    // 1. Protagonista principale (Donna): avventuriera atletica, sguardo verde-nocciola, mezza treccia castano scuro.
    CharSpec {
        name: "giocatrice",
        female: true,
        skin_rgb: [0.85, 0.69, 0.58],
        hair_rgb: [0.17, 0.11, 0.08],
        tunic_rgb: [0.16, 0.27, 0.37],
        linen_rgb: [0.86, 0.82, 0.75],
        accent_rgb: [0.29, 0.21, 0.16],
        trousers_rgb: [0.20, 0.19, 0.18],
        leather_rgb: [0.27, 0.17, 0.11],
        metal_rgb: [0.76, 0.64, 0.42],
        hair_style: HairStyle::ProtagonistHalfBraid,
        headgear: Headgear::None,
        outfit: OutfitStyle::AdventurerBrigandine,
        face: FaceProfile {
            jaw_width: 0.95,
            chin_fwd: 0.0075,
            cheek_full: 1.05,
            brow_ridge: 0.72,
            nose_proj: 0.96,
            nose_width: 0.92,
            maturity: 0.15,
            iris_quadrant: 0,
            build_width: 1.0,
        },
    },
    // 2. Protagonista maschile selezionabile: lineamenti scolpiti, occhi grigio-azzurri, barba leggera.
    CharSpec {
        name: "giocatore",
        female: false,
        skin_rgb: [0.83, 0.66, 0.54],
        hair_rgb: [0.16, 0.11, 0.08],
        tunic_rgb: [0.17, 0.28, 0.39],
        linen_rgb: [0.84, 0.80, 0.73],
        accent_rgb: [0.30, 0.22, 0.16],
        trousers_rgb: [0.20, 0.19, 0.18],
        leather_rgb: [0.26, 0.16, 0.10],
        metal_rgb: [0.74, 0.63, 0.42],
        hair_style: HairStyle::AdventurerParted,
        headgear: Headgear::None,
        outfit: OutfitStyle::AdventurerBrigandine,
        face: FaceProfile {
            jaw_width: 1.03,
            chin_fwd: 0.010,
            cheek_full: 0.98,
            brow_ridge: 1.05,
            nose_proj: 1.02,
            nose_width: 1.0,
            maturity: 0.25,
            iris_quadrant: 2,
            build_width: 1.02,
        },
    },
    // 3. Il Viandante: mantello di lana verde-bosco/tabacco con fermaglio, barba brizzolata.
    CharSpec {
        name: "viandante",
        female: false,
        skin_rgb: [0.79, 0.62, 0.50],
        hair_rgb: [0.33, 0.29, 0.25],
        tunic_rgb: [0.24, 0.31, 0.22],
        linen_rgb: [0.78, 0.74, 0.66],
        accent_rgb: [0.42, 0.32, 0.20],
        trousers_rgb: [0.22, 0.20, 0.17],
        leather_rgb: [0.29, 0.18, 0.11],
        metal_rgb: [0.70, 0.58, 0.38],
        hair_style: HairStyle::WayfarerBeard,
        headgear: Headgear::None,
        outfit: OutfitStyle::WayfarerCloak,
        face: FaceProfile {
            jaw_width: 1.02,
            chin_fwd: 0.010,
            cheek_full: 0.92,
            brow_ridge: 1.15,
            nose_proj: 1.08,
            nose_width: 1.04,
            maturity: 0.65,
            iris_quadrant: 2,
            build_width: 1.01,
        },
    },
    // 4. Il Ladro / Bandito A: cappuccio scuro drappeggiato, sciarpa vinaccia spento e pizzetto.
    CharSpec {
        name: "ladro",
        female: false,
        skin_rgb: [0.78, 0.62, 0.51],
        hair_rgb: [0.13, 0.11, 0.10],
        tunic_rgb: [0.17, 0.17, 0.19],
        linen_rgb: [0.56, 0.53, 0.49],
        accent_rgb: [0.28, 0.16, 0.16],
        trousers_rgb: [0.14, 0.14, 0.15],
        leather_rgb: [0.19, 0.13, 0.10],
        metal_rgb: [0.58, 0.59, 0.62],
        hair_style: HairStyle::RogueHood,
        headgear: Headgear::None,
        outfit: OutfitStyle::RogueCowl,
        face: FaceProfile {
            jaw_width: 0.96,
            chin_fwd: 0.009,
            cheek_full: 0.88,
            brow_ridge: 1.10,
            nose_proj: 1.05,
            nose_width: 0.96,
            maturity: 0.35,
            iris_quadrant: 3,
            build_width: 0.98,
        },
    },
    // 5. Bandito / Predone B: fascia in cuoio sulla fronte, barba corta ispida, giubba oliva-fumo e bandoliera.
    CharSpec {
        name: "ladro-fascia",
        female: false,
        skin_rgb: [0.75, 0.59, 0.47],
        hair_rgb: [0.20, 0.14, 0.09],
        tunic_rgb: [0.21, 0.24, 0.19],
        linen_rgb: [0.64, 0.60, 0.53],
        accent_rgb: [0.33, 0.25, 0.18],
        trousers_rgb: [0.16, 0.15, 0.14],
        leather_rgb: [0.24, 0.15, 0.10],
        metal_rgb: [0.55, 0.55, 0.56],
        hair_style: HairStyle::VillagerCroppedBeard,
        headgear: Headgear::ArtisanHeadband,
        outfit: OutfitStyle::CoastalTunic,
        face: FaceProfile {
            jaw_width: 1.07,
            chin_fwd: 0.0105,
            cheek_full: 0.95,
            brow_ridge: 1.18,
            nose_proj: 1.08,
            nose_width: 1.08,
            maturity: 0.52,
            iris_quadrant: 1,
            build_width: 1.04,
        },
    },
    // 6. Bandito / Brigante C: corporatura massiccia, cappuccio bruno-ruggine e barba folta.
    CharSpec {
        name: "ladro-barba",
        female: false,
        skin_rgb: [0.80, 0.63, 0.51],
        hair_rgb: [0.27, 0.16, 0.09],
        tunic_rgb: [0.23, 0.18, 0.15],
        linen_rgb: [0.60, 0.56, 0.50],
        accent_rgb: [0.34, 0.21, 0.15],
        trousers_rgb: [0.17, 0.15, 0.14],
        leather_rgb: [0.22, 0.14, 0.09],
        metal_rgb: [0.62, 0.56, 0.44],
        hair_style: HairStyle::RogueHoodBeard,
        headgear: Headgear::None,
        outfit: OutfitStyle::RogueCowl,
        face: FaceProfile {
            jaw_width: 1.09,
            chin_fwd: 0.010,
            cheek_full: 1.08,
            brow_ridge: 1.14,
            nose_proj: 1.03,
            nose_width: 1.10,
            maturity: 0.55,
            iris_quadrant: 3,
            build_width: 1.07,
        },
    },
    // 7. Guardia cittadina A (baffi): gambeson ecrù, sopravveste blu guardia, corazza ed elmo in acciaio.
    CharSpec {
        name: "guardia",
        female: false,
        skin_rgb: [0.81, 0.64, 0.52],
        hair_rgb: [0.21, 0.15, 0.10],
        tunic_rgb: [0.17, 0.27, 0.44],
        linen_rgb: [0.76, 0.72, 0.64],
        accent_rgb: [0.68, 0.62, 0.48],
        trousers_rgb: [0.21, 0.22, 0.25],
        leather_rgb: [0.25, 0.16, 0.10],
        metal_rgb: [0.74, 0.76, 0.80],
        hair_style: HairStyle::GuardHelm,
        headgear: Headgear::None,
        outfit: OutfitStyle::TownGuardArmor,
        face: FaceProfile {
            jaw_width: 1.06,
            chin_fwd: 0.010,
            cheek_full: 1.02,
            brow_ridge: 1.12,
            nose_proj: 1.02,
            nose_width: 1.04,
            maturity: 0.40,
            iris_quadrant: 2,
            build_width: 1.05,
        },
    },
    // 8. Guardia cittadina B (veterano con barba): mascella larga, barba curata sotto l'elmo, blu notte.
    CharSpec {
        name: "guardia-barba",
        female: false,
        skin_rgb: [0.78, 0.61, 0.49],
        hair_rgb: [0.15, 0.12, 0.10],
        tunic_rgb: [0.14, 0.22, 0.37],
        linen_rgb: [0.73, 0.69, 0.61],
        accent_rgb: [0.62, 0.56, 0.44],
        trousers_rgb: [0.18, 0.19, 0.22],
        leather_rgb: [0.22, 0.14, 0.09],
        metal_rgb: [0.70, 0.72, 0.76],
        hair_style: HairStyle::GuardHelmBeard,
        headgear: Headgear::None,
        outfit: OutfitStyle::TownGuardArmor,
        face: FaceProfile {
            jaw_width: 1.10,
            chin_fwd: 0.011,
            cheek_full: 1.06,
            brow_ridge: 1.16,
            nose_proj: 1.06,
            nose_width: 1.08,
            maturity: 0.58,
            iris_quadrant: 3,
            build_width: 1.08,
        },
    },
    // 9. Guardia cittadina C (giovane sbarbato): volto snello e giovane sotto l'elmo, occhi verdi.
    CharSpec {
        name: "guardia-giovane",
        female: false,
        skin_rgb: [0.85, 0.69, 0.57],
        hair_rgb: [0.32, 0.21, 0.12],
        tunic_rgb: [0.20, 0.31, 0.47],
        linen_rgb: [0.80, 0.76, 0.68],
        accent_rgb: [0.72, 0.66, 0.52],
        trousers_rgb: [0.22, 0.23, 0.26],
        leather_rgb: [0.28, 0.18, 0.11],
        metal_rgb: [0.76, 0.78, 0.82],
        hair_style: HairStyle::GuardHelmClean,
        headgear: Headgear::None,
        outfit: OutfitStyle::TownGuardArmor,
        face: FaceProfile {
            jaw_width: 0.98,
            chin_fwd: 0.0085,
            cheek_full: 0.94,
            brow_ridge: 0.96,
            nose_proj: 0.98,
            nose_width: 0.95,
            maturity: 0.16,
            iris_quadrant: 0,
            build_width: 1.01,
        },
    },
    // 10. Capitano Dario / Sergente Valerio: ufficiale a capo scoperto con barba brizzolata, corazza brunita e sopravveste cremisi.
    CharSpec {
        name: "capitano",
        female: false,
        skin_rgb: [0.80, 0.63, 0.51],
        hair_rgb: [0.29, 0.26, 0.24],
        tunic_rgb: [0.42, 0.16, 0.17],
        linen_rgb: [0.80, 0.76, 0.68],
        accent_rgb: [0.72, 0.60, 0.38],
        trousers_rgb: [0.19, 0.18, 0.20],
        leather_rgb: [0.24, 0.14, 0.09],
        metal_rgb: [0.74, 0.72, 0.68],
        hair_style: HairStyle::SailorFullBeard,
        headgear: Headgear::None,
        outfit: OutfitStyle::TownGuardArmor,
        face: FaceProfile {
            jaw_width: 1.08,
            chin_fwd: 0.011,
            cheek_full: 0.98,
            brow_ridge: 1.18,
            nose_proj: 1.07,
            nose_width: 1.04,
            maturity: 0.66,
            iris_quadrant: 2,
            build_width: 1.07,
        },
    },
    // 11. Guardiano del Faro (Ettore): berretto di lana marina blu notte, folta barba sale e pepe, giaccone pesante da mare.
    CharSpec {
        name: "guardiano-faro",
        female: false,
        skin_rgb: [0.77, 0.60, 0.48],
        hair_rgb: [0.42, 0.40, 0.38],
        tunic_rgb: [0.13, 0.20, 0.29],
        linen_rgb: [0.78, 0.75, 0.68],
        accent_rgb: [0.24, 0.29, 0.35],
        trousers_rgb: [0.15, 0.18, 0.23],
        leather_rgb: [0.23, 0.15, 0.10],
        metal_rgb: [0.74, 0.62, 0.38],
        hair_style: HairStyle::SailorFullBeard,
        headgear: Headgear::SailorWatchCap,
        outfit: OutfitStyle::CoastalTunic,
        face: FaceProfile {
            jaw_width: 1.05,
            chin_fwd: 0.010,
            cheek_full: 1.00,
            brow_ridge: 1.15,
            nose_proj: 1.06,
            nose_width: 1.06,
            maturity: 0.68,
            iris_quadrant: 2,
            build_width: 1.04,
        },
    },
    // 12. Don Anselmo: tonaca scura, colletto candido e stola ecrù-oro antico, barba corta argentea.
    CharSpec {
        name: "prete",
        female: false,
        skin_rgb: [0.83, 0.67, 0.56],
        hair_rgb: [0.62, 0.60, 0.57],
        tunic_rgb: [0.16, 0.16, 0.19],
        linen_rgb: [0.90, 0.88, 0.84],
        accent_rgb: [0.68, 0.61, 0.46],
        trousers_rgb: [0.15, 0.15, 0.17],
        leather_rgb: [0.22, 0.15, 0.11],
        metal_rgb: [0.75, 0.65, 0.44],
        hair_style: HairStyle::PriestShortBeard,
        headgear: Headgear::None,
        outfit: OutfitStyle::ClericCassock,
        face: FaceProfile {
            jaw_width: 0.96,
            chin_fwd: 0.0085,
            cheek_full: 0.86,
            brow_ridge: 1.04,
            nose_proj: 1.06,
            nose_width: 0.98,
            maturity: 0.82,
            iris_quadrant: 3,
            build_width: 0.97,
        },
    },
    // 13. Anziano Vieri / Eremiti (Nereo, Barnaba): corona calva con capelli bianchi ai lati e lunga barba bianca da saggio.
    CharSpec {
        name: "anziano",
        female: false,
        skin_rgb: [0.82, 0.66, 0.55],
        hair_rgb: [0.76, 0.75, 0.72],
        tunic_rgb: [0.22, 0.27, 0.33],
        linen_rgb: [0.84, 0.81, 0.75],
        accent_rgb: [0.55, 0.49, 0.39],
        trousers_rgb: [0.19, 0.20, 0.22],
        leather_rgb: [0.25, 0.17, 0.11],
        metal_rgb: [0.68, 0.60, 0.45],
        hair_style: HairStyle::ElderLongBeard,
        headgear: Headgear::None,
        outfit: OutfitStyle::ClericCassock,
        face: FaceProfile {
            jaw_width: 0.95,
            chin_fwd: 0.009,
            cheek_full: 0.82,
            brow_ridge: 1.12,
            nose_proj: 1.09,
            nose_width: 1.02,
            maturity: 0.90,
            iris_quadrant: 2,
            build_width: 0.96,
        },
    },
    // 14. Oste Osvaldo: guance floride, chioma ondulata castana, panciotto ambra-ocra e grembiule da oste.
    CharSpec {
        name: "civile-m-ocra",
        female: false,
        skin_rgb: [0.84, 0.66, 0.55],
        hair_rgb: [0.25, 0.17, 0.11],
        tunic_rgb: [0.56, 0.40, 0.20],
        linen_rgb: [0.86, 0.82, 0.74],
        accent_rgb: [0.76, 0.71, 0.62],
        trousers_rgb: [0.25, 0.22, 0.18],
        leather_rgb: [0.29, 0.18, 0.11],
        metal_rgb: [0.72, 0.60, 0.38],
        hair_style: HairStyle::VillagerWavy,
        headgear: Headgear::None,
        outfit: OutfitStyle::MerchantWaistcoat,
        face: FaceProfile {
            jaw_width: 1.08,
            chin_fwd: 0.008,
            cheek_full: 1.18,
            brow_ridge: 0.96,
            nose_proj: 1.00,
            nose_width: 1.08,
            maturity: 0.45,
            iris_quadrant: 1,
            build_width: 1.05,
        },
    },
    // 15. Mercante (Tonio, Sereno, Mercante del sale): berretta pieghettata in panno, barba curata, panciotto bordeaux-zafferano.
    CharSpec {
        name: "mercante",
        female: false,
        skin_rgb: [0.82, 0.65, 0.53],
        hair_rgb: [0.19, 0.13, 0.09],
        tunic_rgb: [0.46, 0.22, 0.24],
        linen_rgb: [0.88, 0.84, 0.77],
        accent_rgb: [0.48, 0.35, 0.18],
        trousers_rgb: [0.22, 0.20, 0.19],
        leather_rgb: [0.28, 0.17, 0.10],
        metal_rgb: [0.78, 0.66, 0.40],
        hair_style: HairStyle::PriestShortBeard,
        headgear: Headgear::MerchantBeret,
        outfit: OutfitStyle::MerchantWaistcoat,
        face: FaceProfile {
            jaw_width: 0.99,
            chin_fwd: 0.0095,
            cheek_full: 0.96,
            brow_ridge: 1.02,
            nose_proj: 1.07,
            nose_width: 0.97,
            maturity: 0.42,
            iris_quadrant: 3,
            build_width: 1.00,
        },
    },
    // 16. Mugnaio Gino / Carrettiere Lino: cuffia di lino infarinata, baffoni biondo-cenere, panciotto avena e grembiule bianco.
    CharSpec {
        name: "mugnaio",
        female: false,
        skin_rgb: [0.85, 0.68, 0.56],
        hair_rgb: [0.46, 0.38, 0.28],
        tunic_rgb: [0.54, 0.48, 0.38],
        linen_rgb: [0.91, 0.89, 0.84],
        accent_rgb: [0.88, 0.85, 0.79],
        trousers_rgb: [0.30, 0.27, 0.23],
        leather_rgb: [0.31, 0.20, 0.12],
        metal_rgb: [0.66, 0.58, 0.42],
        hair_style: HairStyle::ThickMustache,
        headgear: Headgear::MillerCoif,
        outfit: OutfitStyle::MerchantWaistcoat,
        face: FaceProfile {
            jaw_width: 1.05,
            chin_fwd: 0.0085,
            cheek_full: 1.14,
            brow_ridge: 1.00,
            nose_proj: 0.99,
            nose_width: 1.06,
            maturity: 0.50,
            iris_quadrant: 2,
            build_width: 1.04,
        },
    },
    // 17. Fabbro (Ferruccio, Corrado): spalle possenti, braccia muscolose scoperte, barba nera corta e grembiule in cuoio scuro.
    CharSpec {
        name: "civile-m-rosso",
        female: false,
        skin_rgb: [0.79, 0.62, 0.49],
        hair_rgb: [0.14, 0.10, 0.08],
        tunic_rgb: [0.48, 0.21, 0.18],
        linen_rgb: [0.79, 0.75, 0.67],
        accent_rgb: [0.30, 0.20, 0.13],
        trousers_rgb: [0.21, 0.19, 0.18],
        leather_rgb: [0.24, 0.15, 0.09],
        metal_rgb: [0.58, 0.58, 0.60],
        hair_style: HairStyle::VillagerCroppedBeard,
        headgear: Headgear::None,
        outfit: OutfitStyle::ArtisanApron,
        face: FaceProfile {
            jaw_width: 1.11,
            chin_fwd: 0.0108,
            cheek_full: 1.06,
            brow_ridge: 1.15,
            nose_proj: 1.03,
            nose_width: 1.11,
            maturity: 0.48,
            iris_quadrant: 1,
            build_width: 1.09,
        },
    },
    // 18. Artigiano / Carpentiere / Carbonaio (Brando, Tullio, Rocco, Brenno): fascia in cuoio sulla fronte, barba piena, casacca noce e grembiule.
    CharSpec {
        name: "artigiano",
        female: false,
        skin_rgb: [0.78, 0.61, 0.49],
        hair_rgb: [0.26, 0.17, 0.10],
        tunic_rgb: [0.39, 0.28, 0.19],
        linen_rgb: [0.80, 0.76, 0.68],
        accent_rgb: [0.54, 0.46, 0.35],
        trousers_rgb: [0.22, 0.20, 0.17],
        leather_rgb: [0.29, 0.18, 0.11],
        metal_rgb: [0.64, 0.56, 0.42],
        hair_style: HairStyle::SailorFullBeard,
        headgear: Headgear::ArtisanHeadband,
        outfit: OutfitStyle::ArtisanApron,
        face: FaceProfile {
            jaw_width: 1.07,
            chin_fwd: 0.010,
            cheek_full: 1.02,
            brow_ridge: 1.10,
            nose_proj: 1.04,
            nose_width: 1.06,
            maturity: 0.44,
            iris_quadrant: 0,
            build_width: 1.06,
        },
    },
    // 19. Contadino / Apicoltore (Beppe, Giona, Martino): cappello rustico a tesa larga, grandi baffi spioventi, volto abbronzato e casacca terra-ruggine.
    CharSpec {
        name: "contadino",
        female: false,
        skin_rgb: [0.76, 0.58, 0.45],
        hair_rgb: [0.28, 0.19, 0.11],
        tunic_rgb: [0.49, 0.31, 0.20],
        linen_rgb: [0.82, 0.78, 0.68],
        accent_rgb: [0.68, 0.57, 0.37],
        trousers_rgb: [0.25, 0.22, 0.18],
        leather_rgb: [0.27, 0.17, 0.10],
        metal_rgb: [0.62, 0.54, 0.38],
        hair_style: HairStyle::ThickMustache,
        headgear: Headgear::PeasantBrimHat,
        outfit: OutfitStyle::CoastalTunic,
        face: FaceProfile {
            jaw_width: 1.04,
            chin_fwd: 0.0095,
            cheek_full: 1.04,
            brow_ridge: 1.12,
            nose_proj: 1.05,
            nose_width: 1.08,
            maturity: 0.56,
            iris_quadrant: 3,
            build_width: 1.03,
        },
    },
    // 20. Pescatore (Gaspare, Olmo): berretto di lana marina a coste, barba corta di mare, casacca pino-mare e spallaccio di tela.
    CharSpec {
        name: "civile-m-verde",
        female: false,
        skin_rgb: [0.77, 0.60, 0.48],
        hair_rgb: [0.28, 0.19, 0.12],
        tunic_rgb: [0.22, 0.35, 0.26],
        linen_rgb: [0.82, 0.78, 0.70],
        accent_rgb: [0.48, 0.40, 0.29],
        trousers_rgb: [0.20, 0.23, 0.25],
        leather_rgb: [0.27, 0.17, 0.11],
        metal_rgb: [0.68, 0.58, 0.40],
        hair_style: HairStyle::VillagerCroppedBeard,
        headgear: Headgear::SailorWatchCap,
        outfit: OutfitStyle::CoastalTunic,
        face: FaceProfile {
            jaw_width: 1.01,
            chin_fwd: 0.0095,
            cheek_full: 0.96,
            brow_ridge: 1.06,
            nose_proj: 1.03,
            nose_width: 1.02,
            maturity: 0.46,
            iris_quadrant: 2,
            build_width: 1.02,
        },
    },
    // 21. Ragazzo del paese (Pietro, Milo): ciuffo spettinato giovanile, volto liscio imberbe, corporatura snella e casacca muschio.
    CharSpec {
        name: "ragazzo",
        female: false,
        skin_rgb: [0.86, 0.70, 0.58],
        hair_rgb: [0.35, 0.23, 0.13],
        tunic_rgb: [0.31, 0.41, 0.26],
        linen_rgb: [0.87, 0.83, 0.75],
        accent_rgb: [0.54, 0.45, 0.32],
        trousers_rgb: [0.25, 0.23, 0.19],
        leather_rgb: [0.30, 0.19, 0.12],
        metal_rgb: [0.68, 0.58, 0.42],
        hair_style: HairStyle::TousledYouth,
        headgear: Headgear::None,
        outfit: OutfitStyle::CoastalTunic,
        face: FaceProfile {
            jaw_width: 0.92,
            chin_fwd: 0.007,
            cheek_full: 1.02,
            brow_ridge: 0.84,
            nose_proj: 0.94,
            nose_width: 0.93,
            maturity: 0.06,
            iris_quadrant: 0,
            build_width: 0.94,
        },
    },
    // 22. Arciera Silvia / Guardia Greta: maniche in lino ecrù sotto giustacuore verde foresta, treccia ramata e stivali alti.
    CharSpec {
        name: "arciera",
        female: true,
        skin_rgb: [0.86, 0.70, 0.58],
        hair_rgb: [0.38, 0.18, 0.09],
        tunic_rgb: [0.18, 0.33, 0.22],
        linen_rgb: [0.87, 0.83, 0.75],
        accent_rgb: [0.38, 0.26, 0.16],
        trousers_rgb: [0.22, 0.19, 0.17],
        leather_rgb: [0.30, 0.18, 0.11],
        metal_rgb: [0.74, 0.64, 0.44],
        hair_style: HairStyle::RangerBraid,
        headgear: Headgear::None,
        outfit: OutfitStyle::RangerDoublet,
        face: FaceProfile {
            jaw_width: 0.93,
            chin_fwd: 0.007,
            cheek_full: 1.00,
            brow_ridge: 0.70,
            nose_proj: 0.95,
            nose_width: 0.90,
            maturity: 0.18,
            iris_quadrant: 0,
            build_width: 0.99,
        },
    },
    // 23. Staffetta Luce / Esploratrice dei fiordi Freydis: treccia biondo-oro nordica, occhi azzurro-ghiaccio, giubba ardesia-fiordo.
    CharSpec {
        name: "esploratrice",
        female: true,
        skin_rgb: [0.88, 0.73, 0.62],
        hair_rgb: [0.64, 0.50, 0.28],
        tunic_rgb: [0.19, 0.31, 0.36],
        linen_rgb: [0.88, 0.85, 0.79],
        accent_rgb: [0.42, 0.31, 0.22],
        trousers_rgb: [0.20, 0.21, 0.23],
        leather_rgb: [0.28, 0.18, 0.12],
        metal_rgb: [0.76, 0.75, 0.72],
        hair_style: HairStyle::ProtagonistHalfBraid,
        headgear: Headgear::None,
        outfit: OutfitStyle::RangerDoublet,
        face: FaceProfile {
            jaw_width: 0.95,
            chin_fwd: 0.008,
            cheek_full: 0.98,
            brow_ridge: 0.74,
            nose_proj: 0.99,
            nose_width: 0.89,
            maturity: 0.20,
            iris_quadrant: 2,
            build_width: 1.00,
        },
    },
    // 24. Erborista (Agnese, Mirta): lunghi capelli scuri ondulati, abito prugna-garanza con ampio scialle di lana salvia-ecrù.
    CharSpec {
        name: "civile-f-viola",
        female: true,
        skin_rgb: [0.86, 0.70, 0.59],
        hair_rgb: [0.16, 0.11, 0.09],
        tunic_rgb: [0.37, 0.23, 0.38],
        linen_rgb: [0.86, 0.82, 0.75],
        accent_rgb: [0.66, 0.58, 0.49],
        trousers_rgb: [0.25, 0.19, 0.26],
        leather_rgb: [0.27, 0.17, 0.11],
        metal_rgb: [0.72, 0.64, 0.48],
        hair_style: HairStyle::LongWaves,
        headgear: Headgear::None,
        outfit: OutfitStyle::HerbalistShawlGown,
        face: FaceProfile {
            jaw_width: 0.94,
            chin_fwd: 0.0075,
            cheek_full: 1.02,
            brow_ridge: 0.74,
            nose_proj: 0.98,
            nose_width: 0.92,
            maturity: 0.32,
            iris_quadrant: 3,
            build_width: 0.98,
        },
    },
    // 25. Anziana del paese (Rosa, Nonna Calliope): capelli argentei sotto il fazzoletto da capo tradizionale, volto dolce segnato dal tempo e scialle caldo.
    CharSpec {
        name: "civile-f-anziana",
        female: true,
        skin_rgb: [0.84, 0.68, 0.57],
        hair_rgb: [0.72, 0.70, 0.68],
        tunic_rgb: [0.25, 0.26, 0.36],
        linen_rgb: [0.88, 0.85, 0.79],
        accent_rgb: [0.58, 0.48, 0.42],
        trousers_rgb: [0.21, 0.21, 0.26],
        leather_rgb: [0.25, 0.16, 0.11],
        metal_rgb: [0.68, 0.62, 0.50],
        hair_style: HairStyle::GatheredBun,
        headgear: Headgear::ElderKerchief,
        outfit: OutfitStyle::HerbalistShawlGown,
        face: FaceProfile {
            jaw_width: 0.96,
            chin_fwd: 0.007,
            cheek_full: 0.90,
            brow_ridge: 0.82,
            nose_proj: 1.02,
            nose_width: 0.98,
            maturity: 0.88,
            iris_quadrant: 3,
            build_width: 0.96,
        },
    },
    // 26. Fornaia Marta: cuffia soffice bianca da fornaia sopra lo chignon, occhi miele, bustino terracotta e grembiule infarinato.
    CharSpec {
        name: "civile-f-rosa",
        female: true,
        skin_rgb: [0.87, 0.71, 0.60],
        hair_rgb: [0.28, 0.18, 0.11],
        tunic_rgb: [0.55, 0.29, 0.28],
        linen_rgb: [0.92, 0.89, 0.83],
        accent_rgb: [0.87, 0.84, 0.77],
        trousers_rgb: [0.34, 0.22, 0.22],
        leather_rgb: [0.29, 0.18, 0.11],
        metal_rgb: [0.72, 0.60, 0.40],
        hair_style: HairStyle::GatheredBun,
        headgear: Headgear::MillerCoif,
        outfit: OutfitStyle::VillagerBodiceApron,
        face: FaceProfile {
            jaw_width: 0.97,
            chin_fwd: 0.007,
            cheek_full: 1.12,
            brow_ridge: 0.70,
            nose_proj: 0.94,
            nose_width: 0.95,
            maturity: 0.24,
            iris_quadrant: 1,
            build_width: 1.01,
        },
    },
    // 27. Pescivendola Nina / Locandiera Dalia: trecce a corona castano scuro, bustino blu-costa e grembiule ocra-corallo.
    CharSpec {
        name: "civile-f-pescivendola",
        female: true,
        skin_rgb: [0.83, 0.66, 0.54],
        hair_rgb: [0.19, 0.12, 0.08],
        tunic_rgb: [0.21, 0.34, 0.44],
        linen_rgb: [0.88, 0.84, 0.77],
        accent_rgb: [0.72, 0.52, 0.38],
        trousers_rgb: [0.19, 0.25, 0.31],
        leather_rgb: [0.27, 0.17, 0.11],
        metal_rgb: [0.74, 0.64, 0.44],
        hair_style: HairStyle::CrownBraids,
        headgear: Headgear::None,
        outfit: OutfitStyle::VillagerBodiceApron,
        face: FaceProfile {
            jaw_width: 0.95,
            chin_fwd: 0.0078,
            cheek_full: 1.06,
            brow_ridge: 0.73,
            nose_proj: 0.97,
            nose_width: 0.94,
            maturity: 0.28,
            iris_quadrant: 0,
            build_width: 1.00,
        },
    },
    // 28. Contadina Ida / Tessitrice Sira / Vasaia Ada: trecce biondo-grano raccolte a corona, carnagione dorata, bustino salvia-oliva e grembiule ocra.
    CharSpec {
        name: "civile-f-contadina",
        female: true,
        skin_rgb: [0.85, 0.68, 0.55],
        hair_rgb: [0.56, 0.41, 0.22],
        tunic_rgb: [0.33, 0.40, 0.25],
        linen_rgb: [0.87, 0.83, 0.74],
        accent_rgb: [0.74, 0.62, 0.40],
        trousers_rgb: [0.28, 0.30, 0.21],
        leather_rgb: [0.29, 0.18, 0.11],
        metal_rgb: [0.70, 0.60, 0.40],
        hair_style: HairStyle::CrownBraids,
        headgear: Headgear::None,
        outfit: OutfitStyle::VillagerBodiceApron,
        face: FaceProfile {
            jaw_width: 0.96,
            chin_fwd: 0.0072,
            cheek_full: 1.08,
            brow_ridge: 0.71,
            nose_proj: 0.95,
            nose_width: 0.96,
            maturity: 0.26,
            iris_quadrant: 2,
            build_width: 1.01,
        },
    },
];

impl CharSpec {
    fn has_bare_forearms(&self) -> bool {
        matches!(
            self.outfit,
            OutfitStyle::MerchantWaistcoat
                | OutfitStyle::ArtisanApron
                | OutfitStyle::VillagerBodiceApron
        )
    }

    fn has_long_skirt_or_robe(&self) -> bool {
        matches!(
            self.outfit,
            OutfitStyle::ClericCassock
                | OutfitStyle::HerbalistShawlGown
                | OutfitStyle::VillagerBodiceApron
        )
    }

    fn has_covering_hat(&self) -> bool {
        matches!(
            self.headgear,
            Headgear::PeasantBrimHat
                | Headgear::MerchantBeret
                | Headgear::MillerCoif
                | Headgear::ElderKerchief
                | Headgear::SailorWatchCap
        )
    }

    fn has_steel_helm(&self) -> bool {
        matches!(
            self.hair_style,
            HairStyle::GuardHelm | HairStyle::GuardHelmBeard | HairStyle::GuardHelmClean
        )
    }
}

#[derive(Default)]
struct SkinnedMeshBuf {
    pos: Vec<[f32; 3]>,
    nor: Vec<[f32; 3]>,
    uv: Vec<[f32; 2]>,
    col: Vec<[f32; 4]>,
    joints: Vec<[u16; 4]>,
    weights: Vec<[f32; 4]>,
    idx: Vec<u32>,
}

#[derive(Clone, Copy)]
struct SkinWeight {
    j: [u16; 4],
    w: [f32; 4],
}

impl SkinWeight {
    fn one(b: usize) -> Self {
        Self {
            j: [b as u16, 0, 0, 0],
            w: [1.0, 0.0, 0.0, 0.0],
        }
    }

    fn two(b0: usize, w0: f32, b1: usize, w1: f32) -> Self {
        let s = (w0 + w1).max(1e-6);
        Self {
            j: [b0 as u16, b1 as u16, 0, 0],
            w: [w0 / s, w1 / s, 0.0, 0.0],
        }
    }
}

#[derive(Clone)]
struct LoftRing {
    center: Vec3,
    right: Vec3,
    forward: Vec3,
    rx: f32,
    rz: f32,
    skin: SkinWeight,
    color: [f32; 4],
    v_coord: f32,
    /// Modulazione radiale `(angolo -> (fattore_rx, fattore_rz, dz_offset))`.
    profile: fn(f32) -> (f32, f32, f32),
}

fn plain_profile(_a: f32) -> (f32, f32, f32) {
    (1.0, 1.0, 0.0)
}

fn fold_profile(a: f32) -> (f32, f32, f32) {
    let f = 1.0 + 0.018 * (a * 6.0).sin() + 0.010 * (a * 11.0 + 0.8).cos();
    (f, f, 0.0)
}

/// Sezione anatomica umana del torace maschile (pettorali ampi con lieve solco sternale,
/// scapole/dorsali posteriori con solco vertebrale, fianchi asciutti, zero ondulazioni a barile).
fn male_chest_profile(a: f32) -> (f32, f32, f32) {
    let s = a.sin();
    let c = a.cos();
    let front = c.max(0.0);
    let back = (-c).max(0.0);
    // Due piani pettorali simmetrici separati dallo sterno (`s ~ 0`).
    let pecs = front.powi(2) * (0.048 * (1.0 - (-((s * 3.8).powi(2))).exp() * 0.65));
    // Solco vertebrale centrale sulla schiena + ampiezza scapolare laterale.
    let spine_groove = back.powi(4) * (-((s * 5.0).powi(2))).exp() * 0.045;
    let lats = (s.abs() * back).powf(1.3) * 0.035;
    (1.0 + lats, 1.0 + pecs - spine_groove, pecs * 0.004)
}

/// Sezione anatomica umana del busto femminile sotto la stoffa (profilo bilaterale naturale del seno,
/// schiena anatomica con solco vertebrale e fianchi sfiancati).
fn female_chest_profile(a: f32) -> (f32, f32, f32) {
    let s = a.sin();
    let c = a.cos();
    let front = c.max(0.0);
    let back = (-c).max(0.0);
    let bust_lobes = front.powi(2)
        * ((-(((s.abs() - 0.44) * 3.6).powi(2))).exp() * 0.115
            + (1.0 - (-((s * 4.2).powi(2))).exp() * 0.42) * 0.025);
    let spine_groove = back.powi(4) * (-((s * 5.2).powi(2))).exp() * 0.048;
    (1.0, 1.0 + bust_lobes - spine_groove, bust_lobes * 0.006)
}

/// Sezione anatomica del bacino/anche con curva glutea posteriore naturale e pieghe morbide della stoffa.
fn hip_drape_profile(a: f32) -> (f32, f32, f32) {
    let c = a.cos();
    let s = a.sin();
    let back = (-c).max(0.0);
    let glute = back.powi(2) * (1.0 - (-((s * 4.0).powi(2))).exp() * 0.35) * 0.065;
    let soft_fold = 0.020 * (a * 7.0).sin() + 0.011 * (a * 12.0 + 0.6).cos();
    (
        1.0 + soft_fold * 0.7,
        1.0 + glute + soft_fold,
        -glute * 0.004,
    )
}

fn skirt_pleat_profile(a: f32) -> (f32, f32, f32) {
    let f = 1.0 + 0.036 * (a * 9.0).sin() + 0.018 * (a * 15.0 + 0.5).cos();
    (f, f, 0.0)
}

fn collar_v_profile(a: f32) -> (f32, f32, f32) {
    // Scollo a V naturale sul davanti (`cos(a) > 0.5` -> `a ~ 0`).
    let front = a.cos().max(0.0).powi(3);
    (1.0 + front * 0.04, 1.0 + front * 0.08, 0.0)
}

/// Pannello frontale (grembiule / pettorina) aderente all'arco anteriore del corpo, con
/// margine radiale costante sopra le pieghe della gonna/tunica così non compenetra mai!
fn front_apron_profile(a: f32) -> (f32, f32, f32) {
    let c = a.cos();
    if c >= -0.08 {
        let pleat = 1.0 + 0.036 * (a * 9.0).sin() + 0.018 * (a * 15.0 + 0.5).cos();
        (pleat * 1.028, pleat * 1.045, 0.011)
    } else {
        (0.32, 0.16, 0.02)
    }
}

impl SkinnedMeshBuf {
    fn add_loft(
        &mut self,
        rings: &[LoftRing],
        segs: usize,
        cap_start: bool,
        cap_end: bool,
        uv_u_scale: f32,
    ) {
        if rings.len() < 2 {
            return;
        }
        let base_v = self.pos.len();
        let stride = segs + 1;

        for ring in rings {
            for s in 0..=segs {
                let u_frac = s as f32 / segs as f32;
                let a = u_frac * TAU;
                let (mx, mz, dz) = (ring.profile)(a);
                let local_p = ring.right * (a.sin() * ring.rx * mx)
                    + ring.forward * (a.cos() * ring.rz * mz + dz);
                let p = ring.center + local_p;
                let n = (ring.right * (a.sin() / ring.rx.max(0.004))
                    + ring.forward * (a.cos() / ring.rz.max(0.004)))
                .normalize_or(Vec3::Z);
                self.pos.push(p.to_array());
                self.nor.push(n.to_array());
                self.uv.push([u_frac * uv_u_scale, ring.v_coord]);
                self.col.push(ring.color);
                self.joints.push(ring.skin.j);
                self.weights.push(ring.skin.w);
            }
        }

        for r in 0..(rings.len() - 1) {
            for s in 0..segs {
                let i0 = (base_v + r * stride + s) as u32;
                let i1 = i0 + 1;
                let u0 = i0 + stride as u32;
                let u1 = u0 + 1;
                let dir = rings[r + 1].center - rings[r].center;
                let up_orient = ring_handedness(&rings[r], dir);
                if up_orient >= 0.0 {
                    self.idx.extend_from_slice(&[i0, i1, u1, i0, u1, u0]);
                } else {
                    self.idx.extend_from_slice(&[i0, u1, i1, i0, u0, u1]);
                }
            }
        }

        if cap_start {
            let r0 = &rings[0];
            let n_dir = (rings[0].center - rings[1].center).normalize_or(Vec3::NEG_Y);
            let c_idx = self.pos.len() as u32;
            self.pos.push(r0.center.to_array());
            self.nor.push(n_dir.to_array());
            self.uv.push([0.5, r0.v_coord]);
            self.col.push(r0.color);
            self.joints.push(r0.skin.j);
            self.weights.push(r0.skin.w);
            let up_orient = ring_handedness(r0, rings[1].center - rings[0].center);
            for s in 0..segs {
                let i0 = (base_v + s) as u32;
                let i1 = i0 + 1;
                if up_orient >= 0.0 {
                    self.idx.extend_from_slice(&[c_idx, i1, i0]);
                } else {
                    self.idx.extend_from_slice(&[c_idx, i0, i1]);
                }
            }
        }

        if cap_end {
            let last = rings.len() - 1;
            let rl = &rings[last];
            let n_dir = (rings[last].center - rings[last - 1].center).normalize_or(Vec3::Y);
            let c_idx = self.pos.len() as u32;
            self.pos.push(rl.center.to_array());
            self.nor.push(n_dir.to_array());
            self.uv.push([0.5, rl.v_coord]);
            self.col.push(rl.color);
            self.joints.push(rl.skin.j);
            self.weights.push(rl.skin.w);
            let ring_start = base_v + last * stride;
            let up_orient = ring_handedness(rl, rings[last].center - rings[last - 1].center);
            for s in 0..segs {
                let i0 = (ring_start + s) as u32;
                let i1 = i0 + 1;
                if up_orient >= 0.0 {
                    self.idx.extend_from_slice(&[c_idx, i0, i1]);
                } else {
                    self.idx.extend_from_slice(&[c_idx, i1, i0]);
                }
            }
        }

        self.recompute_range_normals(base_v, segs, rings.len());
    }

    fn recompute_range_normals(&mut self, base_v: usize, segs: usize, num_rings: usize) {
        let total = self.pos.len();
        let mut accum = vec![Vec3::ZERO; total - base_v];
        for &[ia_u, ib_u, ic_u] in self.idx.as_chunks::<3>().0 {
            let (ia, ib, ic) = (ia_u as usize, ib_u as usize, ic_u as usize);
            if ia < base_v || ib < base_v || ic < base_v {
                continue;
            }
            let a = Vec3::from_array(self.pos[ia]);
            let b = Vec3::from_array(self.pos[ib]);
            let c = Vec3::from_array(self.pos[ic]);
            let fnor = (b - a).cross(c - a);
            accum[ia - base_v] += fnor;
            accum[ib - base_v] += fnor;
            accum[ic - base_v] += fnor;
        }
        let stride = segs + 1;
        for r in 0..num_rings {
            let i_first = r * stride;
            let i_last = i_first + segs;
            if i_last < accum.len() {
                let merged = accum[i_first] + accum[i_last];
                accum[i_first] = merged;
                accum[i_last] = merged;
            }
        }
        for (i, n) in accum.into_iter().enumerate() {
            self.nor[base_v + i] = n.normalize_or(Vec3::Y).to_array();
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn add_ellipsoid(
        &mut self,
        center: Vec3,
        radii: Vec3,
        rot: Quat,
        skin: SkinWeight,
        color: [f32; 4],
        lat_segs: usize,
        lon_segs: usize,
        sculpt: impl Fn(Vec3) -> Vec3,
    ) {
        self.add_ellipsoid_tinted_uv(
            center,
            radii,
            rot,
            skin,
            lat_segs,
            lon_segs,
            Vec2::ZERO,
            Vec2::ONE,
            |p| (sculpt(p), color),
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn add_ellipsoid_tinted(
        &mut self,
        center: Vec3,
        radii: Vec3,
        rot: Quat,
        skin: SkinWeight,
        lat_segs: usize,
        lon_segs: usize,
        sculpt: impl Fn(Vec3) -> (Vec3, [f32; 4]),
    ) {
        self.add_ellipsoid_tinted_uv(
            center,
            radii,
            rot,
            skin,
            lat_segs,
            lon_segs,
            Vec2::ZERO,
            Vec2::ONE,
            sculpt,
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn add_ellipsoid_tinted_uv(
        &mut self,
        center: Vec3,
        radii: Vec3,
        rot: Quat,
        skin: SkinWeight,
        lat_segs: usize,
        lon_segs: usize,
        uv_min: Vec2,
        uv_max: Vec2,
        sculpt: impl Fn(Vec3) -> (Vec3, [f32; 4]),
    ) {
        let right = rot * Vec3::X;
        let up = rot * Vec3::Y;
        let forward = rot * Vec3::Z;
        let base_v = self.pos.len();
        let stride = lon_segs + 1;

        for la in 0..=lat_segs {
            let v_frac = la as f32 / lat_segs as f32;
            let phi = (v_frac - 0.5) * PI;
            let (sp, cp) = phi.sin_cos();
            for lo in 0..=lon_segs {
                let u_frac = lo as f32 / lon_segs as f32;
                let theta = u_frac * TAU;
                let unit = Vec3::new(theta.sin() * cp, sp, theta.cos() * cp);
                let (local, vcol) = sculpt(unit * radii);
                let world_p = center + right * local.x + up * local.y + forward * local.z;
                self.pos.push(world_p.to_array());
                self.nor.push((rot * unit).normalize_or(Vec3::Z).to_array());
                let uv_u = uv_min.x + u_frac * (uv_max.x - uv_min.x);
                let uv_v = uv_min.y + (1.0 - v_frac) * (uv_max.y - uv_min.y);
                self.uv.push([uv_u, uv_v]);
                self.col.push(vcol);
                self.joints.push(skin.j);
                self.weights.push(skin.w);
            }
        }
        for la in 0..lat_segs {
            for lo in 0..lon_segs {
                let i0 = (base_v + la * stride + lo) as u32;
                let i1 = i0 + 1;
                let u0 = i0 + stride as u32;
                let u1 = u0 + 1;
                self.idx.extend_from_slice(&[i0, i1, u1, i0, u1, u0]);
            }
        }
        self.recompute_range_normals(base_v, lon_segs, lat_segs + 1);
    }
}

fn ring_handedness(ring: &LoftRing, dir: Vec3) -> f32 {
    ring.forward.cross(ring.right).dot(dir)
}

fn torso_skin_at(y: f32) -> SkinWeight {
    if y < 0.98 {
        SkinWeight::two(
            B_PELVIS,
            1.0 - ((y - 0.88) / 0.14).clamp(0.0, 0.5),
            B_SPINE1,
            ((y - 0.88) / 0.14).clamp(0.0, 0.5),
        )
    } else if y < 1.12 {
        let t = ((y - 0.98) / 0.14).clamp(0.0, 1.0);
        SkinWeight::two(B_SPINE1, 1.0 - t, B_SPINE2, t)
    } else if y < 1.28 {
        let t = ((y - 1.12) / 0.16).clamp(0.0, 1.0);
        SkinWeight::two(B_SPINE2, 1.0 - t, B_SPINE3, t)
    } else if y < 1.49 {
        SkinWeight::one(B_SPINE3)
    } else {
        let t = ((y - 1.49) / 0.08).clamp(0.0, 1.0);
        SkinWeight::two(B_SPINE3, 0.9 - t * 0.8, B_NECK, 0.1 + t * 0.8)
    }
}

/// Altezza anatomica del centro cranico sopra il pivot `Head` (`y = 1.580`):
/// pone il mento a `y = 1.505` (4.5 cm sopra le clavicole, proporzione umana reale 1:7.5!),
/// la linea degli occhi esattamente a metà altezza del capo (`y = 1.616`) e la sommità a `1.725 m`.
const HEAD_CENTER_Y: f32 = 1.612;
/// Abbassamento rispetto alla vecchia quota `1.675`, applicato a tutte le geometrie craniche/capelli/elmo.
const HEAD_DY: f32 = HEAD_CENTER_Y - 1.675; // -0.063 m

/// Coordinate oculari condivise fra apertura palpebrale continua, bulbo oculare, sopracciglia e ciglia.
fn eye_coords(spec: &CharSpec) -> (f32, f32, f32, f32) {
    let fem = if spec.female { 1.0f32 } else { 0.0f32 };
    let eye_x = 0.0315 - 0.0012 * fem;
    let eye_y = HEAD_CENTER_Y + 0.004; // 1.616 m
    let eye_z = 0.0835 - 0.0018 * fem;
    let eye_r = 0.0124;
    (eye_x, eye_y, eye_z, eye_r)
}

/// Interpolazione Hermite lineare-morbida su una tabella ordinata `(y_k, val_k)`.
fn sample_profile_curve(pts: &[(f32, f32)], y: f32) -> f32 {
    if y <= pts[0].0 {
        return pts[0].1;
    }
    let last = pts.len() - 1;
    if y >= pts[last].0 {
        return pts[last].1;
    }
    for i in 0..last {
        let (y0, v0) = pts[i];
        let (y1, v1) = pts[i + 1];
        if y <= y1 {
            let t = ((y - y0) / (y1 - y0).max(1e-5)).clamp(0.0, 1.0);
            let s = t * t * (3.0 - 2.0 * t);
            return v0 + (v1 - v0) * s;
        }
    }
    pts[last].1
}

/// Pesi scheletrici continui dal torace superiore (`B_SPINE3`) lungo il collo (`B_NECK`) fino al cranio (`B_HEAD`).
fn head_neck_skin_at(y: f32, z: f32) -> SkinWeight {
    // Il mento anteriore (`z > 0.055, y >= 1.505`) appartiene quasi interamente alla mandibola (`B_HEAD`)
    // così ruotando la testa il mento non si deforma come gomma!
    let jaw_boost = smoothstep_f(0.040, 0.075, z) * smoothstep_f(1.498, 1.522, y) * 0.025;
    let ye = y + jaw_boost;
    if ye < 1.468 {
        let t = ((ye - 1.434) / 0.034).clamp(0.0, 1.0);
        SkinWeight::two(B_SPINE3, 1.0 - t * 0.55, B_NECK, t * 0.55)
    } else if ye < 1.515 {
        let t = ((ye - 1.468) / 0.047).clamp(0.0, 1.0);
        SkinWeight::two(B_SPINE3, (1.0 - t) * 0.45, B_NECK, 0.55 + t * 0.45)
    } else if ye < 1.548 {
        let t = ((ye - 1.515) / 0.033).clamp(0.0, 1.0);
        SkinWeight::two(B_NECK, 1.0 - t * 0.92, B_HEAD, t * 0.92)
    } else {
        SkinWeight::one(B_HEAD)
    }
}

/// Busto anatomico umano UNICO e CONTINUO (`88×96` vertici saldati senza cuciture dalla base del
/// collo `y = 1.436 m` fino alla sommità del cranio `y = 1.730 m`):
/// - collo con sternocleidomastoidei, fossetta giugulare e angolo cervico-mentale reale sotto la mandibola;
/// - cranio ovoide (più largo sui parietali posteriori, tempie incavate, piani ossei facciali reali);
/// - naso integrato nella stessa superficie continua (radice, dorso, punta cartilaginea, solco alare,
///   pinne nasali, columella e cavità delle narici ombreggiate, zero tubi separati incollati!);
/// - vere aperture palpebrali a mandorla incavate con bordo interno ripiegato sul bulbo oculare 3D
///   (`part_Eyes`), piega sopratarsale, caruncola lacrimale e solco sottopalpebrale;
/// - filtro labiale, arco di Cupido, labbra 3D con commessura orale rientrante e solco mentolabiale;
/// - orecchie 3D anatomiche con elice, antelice, conca, trago e lobo.
fn build_head_mesh(spec: &CharSpec) -> SkinnedMeshBuf {
    let mut m = SkinnedMeshBuf::default();
    let fem = if spec.female { 1.0f32 } else { 0.0f32 };
    let fp = &spec.face;
    let bw = fp.build_width;
    let (eye_x, eye_y, eye_z, eye_r) = eye_coords(spec);

    let y_bot = 1.436f32;
    let y_top = 1.730f32;

    // Profili anatomici sagittali e coronali del capo umano (in metri).
    let neck_r = (0.052 - 0.0055 * fem) * bw;
    let jaw_hw = (0.066 - 0.0045 * fem) * fp.jaw_width;
    let cheek_hw = (0.0735 - 0.0025 * fem) * (0.95 + 0.05 * fp.cheek_full);
    let cranium_hw = 0.0805 - 0.0028 * fem;

    let front_z_tbl: [(f32, f32); 13] = [
        (1.436, neck_r * 1.18 + 0.004),
        (1.468, neck_r * 1.02 + 0.005),
        (1.496, neck_r * 1.00 + 0.010),
        // Sottomento morbido -> sinfisi mentoniera anatomica
        (1.508, 0.078 + fp.chin_fwd * 0.75 - 0.002 * fem),
        (1.519, 0.090 + fp.chin_fwd - 0.002 * fem),
        (1.530, 0.088 + fp.chin_fwd * 0.35 - 0.002 * fem), // solco mentolabiale
        (1.546, 0.094 - 0.002 * fem),                      // piano mascellare / bocca
        (1.572, 0.093 - 0.002 * fem),                      // base nasale / maxilla
        (1.602, 0.090 - 0.002 * fem),                      // zigomi / infraorbitale
        (1.632, 0.093 + 0.003 * (fp.brow_ridge - 1.0) - 0.002 * fem), // glabella / arcata
        (1.672, 0.088 - 0.002 * fem),                      // bozze frontali
        (1.706, 0.062),
        (1.730, 0.003),
    ];
    let back_z_tbl: [(f32, f32); 10] = [
        (1.436, -(neck_r * 1.30)),
        (1.475, -(neck_r * 1.06)),
        (1.515, -0.056), // fossetta nucale sotto l'occipite
        (1.555, -0.079),
        (1.600, -0.098 + 0.003 * fem),
        (1.635, -0.101 + 0.003 * fem), // occipite umano pieno
        (1.675, -0.092 + 0.002 * fem),
        (1.708, -0.062),
        (1.724, -0.028),
        (1.730, 0.003),
    ];
    let width_x_tbl: [(f32, f32); 13] = [
        (1.436, neck_r * 1.54), // attacco dei trapezi alla base del collo
        (1.468, neck_r * 1.10),
        (1.496, neck_r * 1.02),
        (1.509, jaw_hw * 0.56), // ovale naturale morbido del mento inferiore (niente scalino col collo!)
        (1.524, jaw_hw * 0.78),
        (1.544, jaw_hw * 0.94), // angolo mandibolare (gonion) naturale
        (1.572, cheek_hw * 0.96),
        (1.598, cheek_hw * 1.01),   // arcata zigomatica
        (1.628, cranium_hw * 0.95), // lieve rientranza temporale
        (1.652, cranium_hw * 1.00), // bozze parietali
        (1.688, cranium_hw * 0.89),
        (1.716, cranium_hw * 0.54),
        (1.730, 0.0035),
    ];

    const ROWS: usize = 88;
    const COLS: usize = 96;
    let stride = COLS + 1;
    let base_v = m.pos.len();
    let mut open_eye_depth = vec![0.0f32; (ROWS + 1) * stride];

    for r in 0..=ROWS {
        let vf = r as f32 / ROWS as f32;
        // Concentra leggermente le righe nella fascia occhi-naso-bocca (`vf ~ 0.30..0.72`).
        let y_warp = vf + 0.045 * (vf * TAU).sin() * (-((vf - 0.52) * 3.0).powi(2)).exp();
        let y = (y_bot + y_warp.clamp(0.0, 1.0) * (y_top - y_bot)).min(y_top);

        let z_front = sample_profile_curve(&front_z_tbl, y);
        let z_back = sample_profile_curve(&back_z_tbl, y);
        let z_mid = 0.5 * (z_front + z_back);
        let z_half = (0.5 * (z_front - z_back)).max(0.003);
        let rx_base = sample_profile_curve(&width_x_tbl, y);

        // Fattore "maschera facciale" (attivo sopra il collo e sotto la sommità cranica).
        let head_band = smoothstep_f(1.500, 1.522, y) * smoothstep_f(1.724, 1.692, y);

        for c in 0..=COLS {
            let uf = c as f32 / COLS as f32;
            // Cucitura UV sul retro della nuca (`uf = 0, 1 -> theta = ±PI`), densità massima sul viso (`uf = 0.5 -> theta = 0`)!
            let su = uf * 2.0 - 1.0;
            let au = su.abs();
            let theta = su.signum() * PI * (0.36 * au + 0.64 * au * au);
            let (st, ct) = theta.sin_cos();

            // Superellisse anatomica leggera: piani ossei morbidi sul viso senza squadrature dure sulla mandibola.
            let face_planar = head_band * smoothstep_f(1.535, 1.575, y) * ct.max(0.0);
            let pow_e = 1.0 - 0.065 * face_planar;
            let sx = st.signum() * st.abs().powf(pow_e);
            let sz = ct.signum() * ct.abs().powf(pow_e);
            let parietal_widen = 1.0 + head_band * (-((ct + 0.35) * 2.4).powi(2)).exp() * 0.055
                - head_band * (-((ct - 0.55) * 2.8).powi(2)).exp() * 0.035;

            let mut p = Vec3::new(sx * rx_base * parietal_widen, y, z_mid + sz * z_half);
            let mut tint = Vec3::ONE;

            // --- 1. Anatomia del collo: sternocleidomastoidei e fossetta giugulare ---
            if y < 1.525 {
                let neck_w = smoothstep_f(1.525, 1.495, y);
                // Fossetta soprasternale/giugulare alla base anteriore della gola.
                let hollow = (-((p.x / 0.015).powi(2)) - (((y - 1.446) / 0.020).powi(2))).exp()
                    * ct.max(0.0);
                p.z -= hollow * 0.0055 * neck_w;
                tint *= 1.0 - hollow * 0.08 * neck_w;

                // Fasci muscolari sternocleidomastoidei (da mediale-basso a mastoideo-laterale).
                let scm_t = ((y - 1.440) / 0.080).clamp(0.0, 1.0);
                let scm_x = 0.012 + scm_t * 0.034;
                let scm = (-(((p.x.abs() - scm_x) / 0.011).powi(2))).exp()
                    * smoothstep_f(-0.1, 0.55, ct)
                    * neck_w;
                p.z += scm * (0.0028 - 0.0008 * fem);
                p.x += p.x.signum() * scm * 0.0018;

                // Lieve pomo d'Adamo maschile.
                if !spec.female && ct > 0.4 {
                    let larynx = (-((p.x / 0.009).powi(2)) - (((y - 1.484) / 0.011).powi(2))).exp();
                    p.z += larynx * 0.0026;
                }
                // Morbida occlusione naturale sotto il mento.
                let submental_ao = smoothstep_f(1.515, 1.492, y) * ct.max(0.0);
                tint *= 1.0 - submental_ao * 0.09;
            }

            // --- 2. Scultura continua del volto umano (`ct > -0.05`) ---
            if y > 1.498 && ct > -0.10 {
                let ax = p.x.abs();
                let sx_sign = if p.x >= 0.0 { 1.0f32 } else { -1.0f32 };
                let front_mask = smoothstep_f(-0.08, 0.28, ct);

                // Zone cromatiche dermatologiche umane reali (fronte dorata, fascia malare-nasale
                // vascolarizzata calda, terzo inferiore mandibolare leggermente olivastro/follicolare)
                // + micro-occlusione ambientale anatomica nelle pieghe del viso!
                let zone_forehead = smoothstep_f(1.616, 1.665, y) * front_mask;
                let zone_midface = (-(((y - 1.592) / 0.026).powi(2))).exp() * front_mask;
                let zone_lower = smoothstep_f(1.566, 1.520, y) * front_mask;
                tint = tint.lerp(Vec3::new(1.018, 0.996, 0.960), zone_forehead * 0.32);
                tint = tint.lerp(Vec3::new(1.024, 0.952, 0.938), zone_midface * 0.24);
                tint = tint.lerp(
                    Vec3::new(0.958, 0.972, 0.984),
                    zone_lower * if spec.female { 0.10 } else { 0.24 },
                );
                // Ombra morbida retro-auricolare e all'attaccatura del cuoio capelluto/colletto.
                let retro_ear_ao = (-(((ax - 0.074) / 0.016).powi(2))
                    - (((y - 1.585) / 0.036).powi(2))
                    - (((p.z + 0.018) / 0.022).powi(2)))
                .exp();
                tint *= 1.0 - retro_ear_ao * 0.16;

                // Angolo mandibolare (gonion) e linea della mascella ben definita.
                let gonion = (-(((y - 1.536) / 0.018).powi(2)) - (((p.z - 0.018) / 0.028).powi(2)))
                    .exp()
                    * smoothstep_f(0.035, 0.058, ax);
                p.x += sx_sign * gonion * (0.0052 - 0.0018 * fem) * fp.jaw_width;

                // Zigomo (eminenza malare + arco zigomatico) e lieve incavo sub-malare delle guance.
                let malar = (-(((y - 1.598) / 0.020).powi(2)) - (((ax - 0.048) / 0.020).powi(2)))
                    .exp()
                    * front_mask;
                p.x += sx_sign * malar * 0.0045 * fp.cheek_full;
                p.z += malar * 0.0058 * fp.cheek_full;
                tint = tint.lerp(Vec3::new(1.03, 0.90, 0.88), malar * (0.20 + 0.12 * fem));

                let buccal_hollow =
                    (-(((y - 1.556) / 0.022).powi(2)) - (((ax - 0.048) / 0.017).powi(2))).exp()
                        * front_mask;
                p.x -= sx_sign * buccal_hollow * (0.0028 - 0.0010 * (fp.cheek_full - 1.0));

                // Tempie leggermente piatte/incavate dietro il bordo orbitale laterale.
                let temple = (-(((y - 1.630) / 0.022).powi(2)) - (((ax - 0.064) / 0.016).powi(2)))
                    .exp()
                    * smoothstep_f(0.0, 0.6, ct);
                p.x -= sx_sign * temple * 0.0038;

                // Arcata sopraccigliare (frontale sopraorbitale) e lieve depressione della glabella.
                let brow_arch = (-(((y - (eye_y + 0.018)) / 0.0095).powi(2))
                    - (((ax - 0.028) / 0.026).powi(2)))
                .exp()
                    * front_mask;
                let glabella_dip =
                    (-((ax / 0.009).powi(2)) - (((y - (eye_y + 0.017)) / 0.009).powi(2))).exp()
                        * front_mask;
                p.z += brow_arch * (0.0058 * fp.brow_ridge) - glabella_dip * 0.0018;

                // --- 3. Orbite oculari e VERE APERTURE PALPEBRALI A MANDORLA ---
                let dx_e = ax - eye_x;
                let dy_e = y - eye_y;
                let orb_r2 = (dx_e / 0.022).powi(2) + (dy_e / 0.014).powi(2);
                let socket = (-orb_r2).exp() * front_mask;
                // Incavo osseo orbitale di base.
                p.z -= socket * 0.0105;
                tint = tint.lerp(Vec3::new(0.93, 0.85, 0.83), socket * 0.16);

                // Geometria esatta delle palpebre superiore e inferiore appoggiate sul bulbo 3D (`part_Eyes`).
                let half_eye_w = 0.0144f32;
                let u_eye = dx_e / half_eye_w; // -1 = canto mediale (lacrimale), +1 = canto laterale
                if u_eye.abs() < 1.32 && dy_e.abs() < 0.018 && ct > 0.35 {
                    let u_cl = u_eye.clamp(-1.0, 1.0);
                    let almond = (1.0 - u_cl * u_cl).max(0.0);
                    // Inclinazione cantale umana naturale (+0.7 mm verso l'esterno) e palpebra superiore
                    // che sfiora il bordo superiore dell'iride per uno sguardo calmo e vivo (mai sbarrato!).
                    let canthal_tilt = 0.00050 * u_cl;
                    let y_up = canthal_tilt + 0.0041 * almond.powf(0.66);
                    let y_lo = canthal_tilt - 0.0035 * almond.powf(0.74);

                    // Quota Z della superficie sferica del bulbo oculare + spessore palpebrale (1.3 mm).
                    let bx = dx_e.clamp(-eye_r * 0.92, eye_r * 0.92);
                    let by = dy_e.clamp(-eye_r * 0.88, eye_r * 0.88);
                    let bz_sphere = (eye_r * eye_r - bx * bx - by * by).max(0.00001).sqrt();
                    let lid_surface_z = eye_z + bz_sphere + 0.0013;

                    // Morbido adagiamento delle palpebre sulla curvatura convessa del globo oculare.
                    let lid_wrap = (-((u_eye / 1.06).powi(4)) - ((dy_e / 0.0115).powi(4))).exp();
                    p.z = p.z + (lid_surface_z - p.z) * lid_wrap * 0.88;

                    // Piega sopratarsale (solco della palpebra superiore) 4.2 mm sopra il margine ciliare.
                    let crease_d = dy_e - (y_up + 0.0036);
                    let upper_crease = (-((crease_d / 0.0017).powi(2))).exp()
                        * smoothstep_f(1.12, 0.72, u_eye.abs());
                    p.z -= upper_crease * 0.0022;
                    tint *= 1.0 - upper_crease * 0.20;

                    // Bordo tarsale pieno della palpebra superiore e inferiore appena fuori dalla rima.
                    let up_rim = (-(((dy_e - (y_up + 0.0011)) / 0.0013).powi(2))).exp()
                        * smoothstep_f(1.06, 0.80, u_eye.abs());
                    let lo_rim = (-(((dy_e - (y_lo - 0.0010)) / 0.0013).powi(2))).exp()
                        * smoothstep_f(1.06, 0.80, u_eye.abs());
                    p.z += up_rim * 0.0012 + lo_rim * 0.0009;

                    // Solco sottopalpebrale / lacrimale (tear-trough) morbido.
                    let tear_trough = (-(((dy_e - (y_lo - 0.0046)) / 0.0022).powi(2))).exp()
                        * smoothstep_f(0.95, -0.35, u_eye)
                        * smoothstep_f(1.15, 0.75, u_eye.abs());
                    p.z -= tear_trough * (0.0008 + 0.0010 * fp.maturity);
                    tint = tint.lerp(
                        Vec3::new(0.88, 0.78, 0.77),
                        tear_trough * (0.12 + 0.14 * fp.maturity),
                    );

                    // Apertura interna della rima palpebrale: piega il bordo verso l'interno (`-Z`) fino
                    // a sfiorare il globo oculare 3D e segna i vertici interni per il ritaglio pulito!
                    if u_eye.abs() < 0.98 && dy_e < y_up && dy_e > y_lo {
                        let d_margin = (y_up - dy_e).min(dy_e - y_lo);
                        let tuck = smoothstep_f(0.0, 0.0015, d_margin);
                        let inner_z = eye_z + bz_sphere - 0.0010;
                        p.z = p.z + (inner_z - p.z) * (0.55 + 0.45 * tuck);
                        // Caruncola lacrimale rosata all'angolo mediale (`u_eye < -0.72`).
                        let caruncle = smoothstep_f(-0.68, -0.92, u_eye);
                        tint = tint.lerp(Vec3::new(0.84, 0.56, 0.55), 0.35 + 0.45 * caruncle);
                        open_eye_depth[r * stride + c] = d_margin * (1.0 - u_eye.abs());
                    }
                }

                // --- 4. NASO UMANO INTEGRATO NELLA SUPERFICIE CONTINUA ---
                let np = fp.nose_proj;
                let nw = (1.0 - 0.09 * fem) * fp.nose_width;
                if y > 1.556 && y < 1.632 && ax < 0.032 && ct > 0.42 {
                    // `nt`: 0.0 alla radice (nasion `y = 1.622`) -> 1.0 alla punta (`y = 1.576`).
                    let nt = ((1.622 - y) / (1.622 - 1.576)).clamp(-0.22, 1.45);
                    if nt > -0.20 && nt < 1.38 {
                        // Sporgenza del dorso e della punta cartilaginea + rientro morbido della columella sotto la punta.
                        let dorsum = if nt <= 1.0 {
                            let s = nt.max(0.0);
                            // Radice incavata sotto la glabella, lieve osso nasale e punta arrotondata.
                            let bridge_bump =
                                (-(((s - 0.38) / 0.22).powi(2))).exp() * (0.0014 - 0.0008 * fem);
                            let tip_swell = (-(((s - 0.96) / 0.18).powi(2))).exp() * 0.0036;
                            (0.0035 + 0.0185 * s.powf(0.86) + bridge_bump + tip_swell)
                                * smoothstep_f(-0.18, 0.05, nt)
                        } else {
                            // Sotto la punta (`1.576 -> 1.564`): piano subnasale / columella.
                            let sub = ((nt - 1.0) / 0.34).clamp(0.0, 1.0);
                            0.0245 * (1.0 - sub * sub * (3.0 - 2.0 * sub))
                        };

                        // Larghezza piramidale del dorso e della punta del naso.
                        let half_w = (0.0074 - 0.0012 * (1.0 - (nt - 0.35).abs()).max(0.0)
                            + 0.0034 * (-(((nt - 0.98) / 0.22).powi(2))).exp())
                            * nw;
                        let lat = (-((ax / half_w.max(0.003)).powi(2) * 0.88)).exp();
                        p.z += dorsum * np * lat;

                        // Pinne nasali (ali del naso) arrotondate + solco alare netto che le stacca dalla guancia!
                        let wing_y = y - 1.574;
                        let wing_cx = 0.0112 * nw;
                        let wing_r2 =
                            ((ax - wing_cx) / (0.0062 * nw)).powi(2) + (wing_y / 0.0068).powi(2);
                        let wing = (-wing_r2).exp();
                        p.z += wing * 0.0068 * np;
                        p.x += sx_sign * wing * 0.0024 * nw;

                        let alar_crease = (-(((ax - 0.0162 * nw) / 0.0026).powi(2))
                            - (((y - 1.576) / 0.0075).powi(2)))
                        .exp();
                        p.z -= alar_crease * 0.0022;
                        tint *= 1.0 - alar_crease * 0.16;

                        // Cavità delle narici incavate sotto le pinne, separate dalla columella centrale!
                        let nostril_r2 = ((ax - 0.0072 * nw) / (0.0036 * nw)).powi(2)
                            + ((y - 1.5695) / 0.0030).powi(2);
                        let nostril = (-nostril_r2).exp();
                        p.z -= nostril * 0.0042;
                        p.y += nostril * 0.0022;
                        tint *= 1.0 - nostril * 0.68;

                        // Leggero calore rosato sottocutaneo sulla punta e sulle ali del naso (SSS)
                        // + ombra ambientale morbida subnasale proiettata dalla base del naso sul labbro superiore!
                        let tip_warm =
                            (-(((y - 1.576) / 0.009).powi(2)) - ((ax / 0.015).powi(2))).exp();
                        tint = tint.lerp(Vec3::new(1.02, 0.91, 0.89), tip_warm * 0.22);
                        let subnasale_ao = (-(((y - 1.564) / 0.0055).powi(2))
                            - ((ax / (0.0135 * nw)).powi(2)))
                        .exp();
                        tint *= 1.0 - subnasale_ao * 0.22;
                    }
                }

                // --- 5. SOLCO NASOLABIALE, FILTRO, LABBRA 3D E MENTO ---
                // Solco nasolabiale realistico dall'ala del naso oltre l'angolo della bocca.
                if y > 1.525 && y < 1.580 {
                    let nl_t = ((1.576 - y) / 0.044).clamp(0.0, 1.0);
                    let nl_x = (0.0155 * nw) + nl_t * 0.0145;
                    let nasolabial = (-(((ax - nl_x) / 0.0038).powi(2))).exp()
                        * smoothstep_f(1.526, 1.540, y)
                        * smoothstep_f(1.580, 1.570, y);
                    p.z -= nasolabial * (0.0012 + 0.0020 * fp.maturity);
                    tint *= 1.0 - nasolabial * (0.05 + 0.08 * fp.maturity);
                }

                // Filtro labiale (fossetta centrale + due creste filtrali verso l'arco di Cupido).
                if y > 1.548 && y < 1.570 && ax < 0.016 && ct > 0.5 {
                    let ph_y = (-(((y - 1.559) / 0.0075).powi(2))).exp();
                    let ph_groove = (-((ax / 0.0036).powi(2))).exp() * ph_y;
                    let ph_ridge = (-(((ax - 0.0048) / 0.0024).powi(2))).exp() * ph_y;
                    p.z += ph_ridge * 0.0013 - ph_groove * 0.0014;
                }

                // Bocca e labbra umane 3D (`stomion` a `y = 1.5455 m`, larghezza `±0.0230 m`).
                let mouth_hw = 0.0230 - 0.0012 * fem;
                if y > 1.526 && y < 1.562 && ax < 0.034 && ct > 0.45 {
                    let mx = (ax / mouth_hw).clamp(0.0, 1.4);
                    let m_env = (1.0 - (mx * 0.96).powi(2)).max(0.0);
                    // Arco di Cupido sul bordo superiore del vermiglio + tubercolo centrale.
                    let cupid_drop = (-((ax / 0.0032).powi(2))).exp() * 0.0013;
                    let up_center_y = 1.5495 - cupid_drop;
                    let lo_center_y = 1.5408;
                    let seam_y = 1.5453 - 0.0006 * mx * mx;

                    let upper_lip =
                        (-(((y - up_center_y) / 0.0040).powi(2))).exp() * m_env.powf(0.65);
                    let tubercle =
                        (-((ax / 0.0055).powi(2)) - (((y - 1.5475) / 0.0032).powi(2))).exp();
                    let lower_lip = (-(((y - lo_center_y) / 0.0045).powi(2))).exp()
                        * m_env.powf(0.75)
                        * (1.0 - (-((ax / 0.0035).powi(2))).exp() * 0.10);
                    let lip_cleft =
                        (-(((y - seam_y) / 0.0015).powi(2))).exp() * smoothstep_f(1.08, 0.82, mx);
                    let corner_tuck = (-(((ax - mouth_hw) / 0.0042).powi(2))
                        - (((y - seam_y) / 0.0036).powi(2)))
                    .exp();

                    p.z += upper_lip * (0.0068 + 0.0010 * fem)
                        + tubercle * 0.0014
                        + lower_lip * (0.0074 + 0.0012 * fem)
                        - lip_cleft * 0.0044
                        - corner_tuck * 0.0032;

                    let vermilion = (upper_lip * 1.12 + lower_lip * 1.08).clamp(0.0, 1.0)
                        * smoothstep_f(1.05, 0.82, mx);
                    let lip_col = if spec.female {
                        Vec3::new(0.80, 0.50, 0.49)
                    } else {
                        Vec3::new(0.78, 0.58, 0.56)
                    };
                    tint = tint.lerp(lip_col, vermilion * 0.82);
                    let mentolabial_ao =
                        (-(((y - 1.531) / 0.0050).powi(2)) - ((ax / 0.016).powi(2))).exp();
                    tint *= 1.0 - lip_cleft * 0.46 - corner_tuck * 0.28 - mentolabial_ao * 0.16;
                }

                // Ombra leggera di barba di due giorni sul protagonista maschile.
                if matches!(spec.name, "giocatore") && y < 1.564 && y > 1.504 {
                    let beard_zone = smoothstep_f(1.564, 1.540, y)
                        * smoothstep_f(0.10, 0.55, ct)
                        * (1.0
                            - (-((ax / 0.021).powi(2)) - (((y - 1.545) / 0.008).powi(2))).exp()
                                * 0.85);
                    tint = tint.lerp(Vec3::new(0.75, 0.73, 0.72), beard_zone * 0.34);
                }
            }

            let sk = head_neck_skin_at(p.y, p.z);
            m.pos.push(p.to_array());
            m.nor.push([0.0, 0.0, 1.0]);
            m.uv.push([uf * 2.0, (1.0 - vf) * 2.0]);
            m.col.push([tint.x, tint.y, tint.z, 1.0]);
            m.joints.push(sk.j);
            m.weights.push(sk.w);
        }
    }

    // Triangolazione della superficie continua testa+collo, omettendo SOLO i triangoli interni
    // alla fessura palpebrale aperta così il bulbo oculare 3D lucido (`part_Eyes`) appare incassato
    // dietro vere palpebre continue senza tubi incollati!
    for r in 0..ROWS {
        for c in 0..COLS {
            let i0 = base_v + r * stride + c;
            let i1 = i0 + 1;
            let u0 = i0 + stride;
            let u1 = u0 + 1;
            let min_open = open_eye_depth[i0 - base_v]
                .min(open_eye_depth[i1 - base_v])
                .min(open_eye_depth[u0 - base_v])
                .min(open_eye_depth[u1 - base_v]);
            if min_open > 0.00055 {
                continue;
            }
            m.idx.extend_from_slice(&[
                i0 as u32, i1 as u32, u1 as u32, i0 as u32, u1 as u32, u0 as u32,
            ]);
        }
    }
    m.recompute_range_normals(base_v, COLS, ROWS + 1);

    // Orecchie 3D anatomiche (elice ripiegato, antelice, conca incavata, trago e lobo morbido)
    // allineate tra il sopracciglio (`1.633`) e la base del naso (`1.572`), aderenti a ~15°.
    for side in [-1.0f32, 1.0] {
        m.add_ellipsoid_tinted(
            Vec3::new(side * (0.0785 - 0.0028 * fem), 1.603, -0.004),
            Vec3::new(0.0095, 0.0285, 0.0165),
            Quat::from_rotation_y(side * 0.24) * Quat::from_rotation_x(-0.10),
            SkinWeight::one(B_HEAD),
            16,
            20,
            |mut p| {
                let ny = p.y / 0.0285;
                let nz = p.z / 0.0165;
                let outer = p.x * side > 0.0;
                // Sagoma umana dell'orecchio: più ampia in alto sull'elice, più stretta verso il lobo inferiore.
                p.z *= 0.88 + 0.16 * smoothstep_f(-0.8, 0.5, ny);
                let r_ear = (ny * ny * 0.85 + nz * nz).sqrt();
                let concha = (-((ny + 0.05) * 2.5).powi(2) - ((nz + 0.10) * 2.6).powi(2)).exp();
                let helix_rim =
                    (-(((r_ear - 0.82) / 0.16).powi(2))).exp() * smoothstep_f(-0.55, -0.15, ny);
                if outer {
                    p.x += side * (helix_rim * 0.0024 - concha * 0.0058);
                }
                let shade = if outer {
                    1.0 - concha * 0.26 + helix_rim * 0.04
                } else {
                    0.93
                };
                (p, [0.99 * shade, 0.90 * shade, 0.88 * shade, 1.0])
            },
        );
    }

    m
}

fn build_eyes_mesh(spec: &CharSpec) -> SkinnedMeshBuf {
    let mut m = SkinnedMeshBuf::default();
    let (eye_x, eye_y, eye_z, eye_r) = eye_coords(spec);
    let q = spec.face.iris_quadrant.min(3);
    let qx = (q % 2) as f32 * 0.5;
    let qy = (q / 2) as f32 * 0.5;
    // Margine interno per evitare bleed fra quadranti dell'atlante 2×2.
    let uv_min = Vec2::new(qx + 0.004, qy + 0.004);
    let uv_max = Vec2::new(qx + 0.496, qy + 0.496);

    for side in [-1.0f32, 1.0] {
        // Leggera convergenza fisiologica dello sguardo in avanti (`1.5°`) e prominenza corneale realistica!
        m.add_ellipsoid_tinted_uv(
            Vec3::new(side * eye_x, eye_y, eye_z),
            Vec3::splat(eye_r),
            Quat::from_rotation_y(PI - side * 0.025),
            SkinWeight::one(B_HEAD),
            16,
            24,
            uv_min,
            uv_max,
            |mut p| {
                // Cupola corneale anteriore leggermente più curva (`p.z < 0` prima della rotazione `PI`).
                let front = (-p.z / eye_r).max(0.0);
                if front > 0.86 {
                    let bulge = ((front - 0.86) / 0.14).powi(2);
                    p.z -= bulge * 0.0007;
                }
                (p, [1.0, 1.0, 1.0, 1.0])
            },
        );
    }
    m
}

fn build_eyebrows_mesh(spec: &CharSpec) -> SkinnedMeshBuf {
    let mut m = SkinnedMeshBuf::default();
    let fem = if spec.female { 1.0f32 } else { 0.0f32 };
    let thick = if spec.female { 0.0029 } else { 0.0043 };
    let (ex, ey, ez, er) = eye_coords(spec);
    let brow_fwd = 0.0025 * (spec.face.brow_ridge - 1.0);

    for side in [-1.0f32, 1.0] {
        let brow_pts = [
            (
                0.013,
                ey + 0.0145,
                0.0955 + brow_fwd - 0.002 * fem,
                thick * 0.84,
            ),
            (
                0.025,
                ey + 0.0185,
                0.0965 + brow_fwd - 0.002 * fem,
                thick * 1.00,
            ),
            (
                0.039,
                ey + 0.0188,
                0.0930 + brow_fwd - 0.002 * fem,
                thick * 0.84,
            ),
            (
                0.051,
                ey + 0.0138,
                0.0835 + brow_fwd - 0.002 * fem,
                thick * 0.42,
            ),
        ];
        let rings: Vec<LoftRing> = brow_pts
            .iter()
            .enumerate()
            .map(|(i, &(bx, by, bz, r))| LoftRing {
                center: Vec3::new(side * bx, by, bz),
                right: Vec3::Y,
                forward: Vec3::Z,
                rx: r,
                rz: 0.0034,
                skin: SkinWeight::one(B_HEAD),
                color: [0.80, 0.78, 0.78, 1.0],
                v_coord: i as f32 / 3.0,
                profile: plain_profile,
            })
            .collect();
        m.add_loft(&rings, 6, true, true, 0.8);

        // Ciglia superiori contenute entro i canti dell'occhio (`0.0120 m`) e rastremate a zero agli estremi.
        let lash_r = if spec.female { 0.00105 } else { 0.00068 };
        let lash_fwd = if spec.female { 0.0012 } else { 0.0006 };
        let mut lash_rings = Vec::with_capacity(9);
        for i in 0..9 {
            let t = i as f32 / 8.0;
            let u_cl = (t * 2.0 - 1.0) * 0.88;
            let almond = (1.0 - u_cl * u_cl).max(0.0);
            let taper = (1.0 - (t * 2.0 - 1.0).powi(2)).max(0.08).powf(0.65);
            let dx = u_cl * 0.0138;
            let dy = 0.00050 * u_cl + 0.0041 * almond.powf(0.66);
            let bz = (er * er - dx * dx - dy * dy).max(0.00001).sqrt();
            let lx = side * (ex + dx);
            let ly = ey + dy + 0.0002;
            let lz = ez + bz + 0.0010 + lash_fwd * almond.sqrt();
            lash_rings.push(LoftRing {
                center: Vec3::new(lx, ly, lz),
                right: Vec3::Y,
                forward: Vec3::Z,
                rx: lash_r * taper,
                rz: (lash_r * 1.35) * taper,
                skin: SkinWeight::one(B_HEAD),
                color: [0.18, 0.14, 0.13, 1.0],
                v_coord: t,
                profile: plain_profile,
            });
        }
        m.add_loft(&lash_rings, 6, true, true, 0.5);
    }
    m
}

/// Helper per ciocche di capelli 3D rastremate e stratificate (ciuffi frontali, tempie, trecce).
fn add_hair_lock(m: &mut SkinnedMeshBuf, pts: &[(Vec3, f32, f32, SkinWeight)], tint: f32) {
    let n = pts.len().max(2) as f32;
    let rings: Vec<LoftRing> = pts
        .iter()
        .enumerate()
        .map(|(i, &(c, rx, rz, sk))| {
            let shade = tint * (0.90 + 0.14 * ((i as f32 / n) * PI).sin());
            LoftRing {
                center: c,
                right: Vec3::X,
                forward: Vec3::Z,
                rx,
                rz,
                skin: sk,
                color: [shade, shade, shade, 1.0],
                v_coord: i as f32 / (n - 1.0),
                profile: fold_profile,
            }
        })
        .collect();
    m.add_loft(&rings, 10, true, true, 1.0);
}

fn shift_hair_y(mut buf: SkinnedMeshBuf, dy: f32) -> SkinnedMeshBuf {
    for p in &mut buf.pos {
        let w = ((p[1] - 1.36) / 0.16).clamp(0.0, 1.0);
        p[1] += dy * w;
    }
    buf
}

fn build_hair_mesh(spec: &CharSpec) -> SkinnedMeshBuf {
    shift_hair_y(build_hair_mesh_unshifted(spec), HEAD_DY)
}

fn add_sculpted_beard(m: &mut SkinnedMeshBuf, spec: &CharSpec, y_bot_len: f32, width_k: f32) {
    let b_cy = 1.584 - (y_bot_len - 0.050).max(0.0) * 0.45;
    let b_cz = 0.050;
    let b_rz = 0.058 + (y_bot_len - 0.050).max(0.0) * 0.12;
    m.add_ellipsoid_tinted(
        Vec3::new(0.0, b_cy, b_cz),
        Vec3::new(0.065 * spec.face.jaw_width * width_k, y_bot_len, b_rz),
        Quat::from_rotation_x(0.05),
        SkinWeight::two(B_HEAD, 0.88, B_NECK, 0.12),
        18,
        26,
        |mut p| {
            let locks = 1.0 + 0.032 * (p.x * 95.0).sin() * (p.y * 65.0).cos();
            p.x *= locks;
            p.z *= locks;
            if p.y < 0.0 {
                let taper = (-p.y / y_bot_len.max(0.03)).clamp(0.0, 1.0);
                p.x *= 1.0 - taper * 0.28;
                p.z += taper * 0.008;
            }
            let mouth_dy = (1.613 - b_cy) - p.y;
            let mouth_open = (-((p.x / 0.024).powi(2)) - ((mouth_dy / 0.0105).powi(2))).exp();
            if p.z > 0.0 {
                p.z -= mouth_open * 0.036;
            }
            let sh = 0.88 + 0.12 * (p.z / b_rz).clamp(0.0, 1.0);
            (p, [sh, sh, sh, 1.0])
        },
    );
    for side in [-1.0f32, 1.0] {
        m.add_ellipsoid(
            Vec3::new(side * 0.014, 1.619, 0.097),
            Vec3::new(0.0165, 0.0055, 0.0088),
            Quat::from_rotation_z(-side * 0.25),
            SkinWeight::one(B_HEAD),
            [0.94, 0.94, 0.94, 1.0],
            8,
            10,
            |p| p,
        );
    }
}

fn build_hair_mesh_unshifted(spec: &CharSpec) -> SkinnedMeshBuf {
    let mut m = SkinnedMeshBuf::default();
    if matches!(spec.hair_style, HairStyle::RogueHood) {
        // Il cappuccio in stoffa del ladro vive su `garment_accent`; qui scolpiamo solo il pizzetto sul mento!
        m.add_ellipsoid(
            Vec3::new(0.0, 1.580, 0.098),
            Vec3::new(0.018, 0.019, 0.015),
            Quat::IDENTITY,
            SkinWeight::one(B_HEAD),
            [0.9, 0.9, 0.9, 1.0],
            8,
            10,
            |p| p,
        );
        return m;
    }
    if matches!(spec.hair_style, HairStyle::RogueHoodBeard) {
        add_sculpted_beard(&mut m, spec, 0.064, 1.02);
        return m;
    }
    if matches!(spec.hair_style, HairStyle::GuardHelmClean) {
        return m;
    }
    if matches!(spec.hair_style, HairStyle::GuardHelmBeard) {
        add_sculpted_beard(&mut m, spec, 0.056, 1.00);
        return m;
    }
    if matches!(spec.hair_style, HairStyle::GuardHelm) {
        // Baffi curati sopra il labbro superiore (`y_world = 1.556`) sotto l'elmo della guardia.
        for side in [-1.0f32, 1.0] {
            m.add_ellipsoid(
                Vec3::new(side * 0.013, 1.619, 0.097),
                Vec3::new(0.015, 0.0052, 0.0085),
                Quat::from_rotation_z(-side * 0.24),
                SkinWeight::one(B_HEAD),
                [0.95, 0.95, 0.95, 1.0],
                8,
                10,
                |p| p,
            );
        }
        return m;
    }

    let fem = if spec.female { 1.0f32 } else { 0.0f32 };
    let under_hat = spec.has_covering_hat();
    let balding = matches!(spec.hair_style, HairStyle::ElderLongBeard);
    // Calotta centrata sull'occipite reale (`z = -0.008`, `rz = 0.118`): se il personaggio indossa
    // un cappello/berretta/cuffia/fazzoletto, la sommità resta contenuta sotto la stoffa mentre le
    // ciocche incorniciano tempie e nuca senza mai bucare il copricapo!
    let head_c = Vec3::new(0.0, if under_hat { 1.674 } else { 1.682 }, -0.008);
    let r_base = if under_hat {
        Vec3::new(0.091 - 0.002 * fem, 0.104, 0.109)
    } else {
        Vec3::new(0.096 - 0.003 * fem, 0.122, 0.118)
    };

    if !balding {
        // Calotta organica scolpita a solchi di ciocche con scriminatura naturale (mai un casco liscio!).
        let part_x = if spec.female { -0.18 } else { -0.26 };
        m.add_ellipsoid_tinted(
            head_c,
            r_base,
            Quat::IDENTITY,
            SkinWeight::one(B_HEAD),
            24,
            32,
            |mut p| {
                let ny = p.y / r_base.y;
                let nz = p.z / r_base.z;
                let nx = p.x / r_base.x;
                let part_groove =
                    (-((nx - part_x) * 9.0).powi(2)).exp() * smoothstep_f(0.35, 0.85, ny);
                let locks = 1.0
                    + 0.032 * (nx * 15.0 + ny * 5.0).sin()
                    + 0.018 * (nz * 13.0 - ny * 7.0).cos()
                    - part_groove * 0.038;
                p.x *= locks;
                p.z *= locks;
                p.y *= 1.0 - part_groove * 0.030;

                // Lascia completamente liberi fronte, tempie anteriori, occhi e zigomi (`world_z > 0.018`).
                if nz > 0.22 && ny < 0.50 {
                    let face_mask =
                        ((nz - 0.22) / 0.78).clamp(0.0, 1.0) * ((0.50 - ny) / 0.68).clamp(0.0, 1.0);
                    p.z -= face_mask * 0.078;
                    p.x *= 1.0 - face_mask * 0.28;
                }
                if under_hat && ny > 0.15 {
                    p.y *= 0.82;
                    p.x *= 0.94;
                    p.z *= 0.94;
                }
                if ny < -0.60 && nz > -0.05 {
                    p.y = -0.60 * r_base.y;
                }
                let root_ao = 0.86 + 0.14 * smoothstep_f(-0.4, 0.6, ny) - part_groove * 0.18;
                (p, [root_ao, root_ao, root_ao, 1.0])
            },
        );
    } else {
        // Corona calva dell'anziano saggio: folta corona argentea solo su parietali, tempie e nuca!
        for side in [-1.0f32, 1.0] {
            add_hair_lock(
                &mut m,
                &[
                    (
                        Vec3::new(side * 0.078, 1.712, 0.025),
                        0.019,
                        0.024,
                        SkinWeight::one(B_HEAD),
                    ),
                    (
                        Vec3::new(side * 0.085, 1.678, -0.032),
                        0.022,
                        0.032,
                        SkinWeight::one(B_HEAD),
                    ),
                    (
                        Vec3::new(side * 0.062, 1.640, -0.092),
                        0.024,
                        0.026,
                        SkinWeight::one(B_HEAD),
                    ),
                    (
                        Vec3::new(0.0, 1.630, -0.110),
                        0.032,
                        0.022,
                        SkinWeight::one(B_HEAD),
                    ),
                ],
                1.0,
            );
        }
    }

    match spec.hair_style {
        HairStyle::ProtagonistHalfBraid => {
            // Protagonista donna (`giocatrice`): onde morbide asimmetriche che incorniciano le tempie
            // + ciocche raccolte dietro la nuca in una treccia dinamica d'avventuriera!
            for (side, x_bias, z_fwd) in [(-1.0f32, 0.040f32, 0.074f32), (1.0, 0.046, 0.068)] {
                add_hair_lock(
                    &mut m,
                    &[
                        (
                            Vec3::new(side * 0.018, 1.772, 0.056),
                            0.026,
                            0.020,
                            SkinWeight::one(B_HEAD),
                        ),
                        (
                            Vec3::new(side * x_bias, 1.742, z_fwd),
                            0.024,
                            0.018,
                            SkinWeight::one(B_HEAD),
                        ),
                        (
                            Vec3::new(side * 0.072, 1.690, 0.052),
                            0.018,
                            0.016,
                            SkinWeight::one(B_HEAD),
                        ),
                        (
                            Vec3::new(side * 0.076, 1.622, 0.026),
                            0.014,
                            0.014,
                            SkinWeight::two(B_HEAD, 0.8, B_NECK, 0.2),
                        ),
                        (
                            Vec3::new(side * 0.068, 1.560, 0.012),
                            0.008,
                            0.009,
                            SkinWeight::two(B_HEAD, 0.4, B_NECK, 0.6),
                        ),
                    ],
                    1.02,
                );
            }
            // Ciocche laterali raccolte all'indietro verso il nodo della treccia.
            for side in [-1.0f32, 1.0] {
                add_hair_lock(
                    &mut m,
                    &[
                        (
                            Vec3::new(side * 0.078, 1.695, 0.010),
                            0.018,
                            0.022,
                            SkinWeight::one(B_HEAD),
                        ),
                        (
                            Vec3::new(side * 0.052, 1.652, -0.068),
                            0.018,
                            0.020,
                            SkinWeight::one(B_HEAD),
                        ),
                        (
                            Vec3::new(0.0, 1.628, -0.100),
                            0.022,
                            0.020,
                            SkinWeight::one(B_HEAD),
                        ),
                    ],
                    0.96,
                );
            }
            // Treccia principale articolata lungo nuca e schiena fuori dalla calotta occipitale.
            add_hair_lock(
                &mut m,
                &[
                    (
                        Vec3::new(0.0, 1.635, -0.114),
                        0.030,
                        0.025,
                        SkinWeight::one(B_HEAD),
                    ),
                    (
                        Vec3::new(0.0, 1.565, -0.124),
                        0.025,
                        0.022,
                        SkinWeight::two(B_HEAD, 0.6, B_NECK, 0.4),
                    ),
                    (
                        Vec3::new(0.004, 1.485, -0.130),
                        0.021,
                        0.018,
                        SkinWeight::two(B_NECK, 0.45, B_SPINE3, 0.55),
                    ),
                    (
                        Vec3::new(-0.003, 1.405, -0.133),
                        0.016,
                        0.015,
                        SkinWeight::one(B_SPINE3),
                    ),
                    (
                        Vec3::new(0.0, 1.340, -0.128),
                        0.009,
                        0.009,
                        SkinWeight::one(B_SPINE3),
                    ),
                ],
                1.0,
            );
        }
        HairStyle::AdventurerParted | HairStyle::VillagerWavy => {
            for (side, lift, zf) in [(-1.0f32, 0.007f32, 0.074f32), (1.0, 0.002, 0.070)] {
                add_hair_lock(
                    &mut m,
                    &[
                        (
                            Vec3::new(side * 0.016, 1.775 + lift, 0.055),
                            0.028,
                            0.022,
                            SkinWeight::one(B_HEAD),
                        ),
                        (
                            Vec3::new(side * 0.052, 1.746 + lift, zf),
                            0.026,
                            0.020,
                            SkinWeight::one(B_HEAD),
                        ),
                        (
                            Vec3::new(side * 0.078, 1.696, 0.042),
                            0.018,
                            0.018,
                            SkinWeight::one(B_HEAD),
                        ),
                    ],
                    1.02,
                );
            }
        }
        HairStyle::WayfarerBeard
        | HairStyle::PriestShortBeard
        | HairStyle::VillagerCroppedBeard => {
            let full = matches!(spec.hair_style, HairStyle::WayfarerBeard);
            let cropped = matches!(spec.hair_style, HairStyle::VillagerCroppedBeard);
            let b_cy = if full { 1.576 } else { 1.588 };
            let b_cz = if full { 0.050 } else { 0.049 };
            let b_rz = if full {
                0.060
            } else if cropped {
                0.055
            } else {
                0.057
            };
            // Barba anatomica scolpita a filo della mandibola e del mento (copre anche il mento
            // anteriore sotto il labbro inferiore senza lasciare buchi, aprendosi solo sulle labbra!).
            m.add_ellipsoid_tinted(
                Vec3::new(0.0, b_cy, b_cz),
                Vec3::new(
                    (if cropped { 0.062 } else { 0.066 }) * spec.face.jaw_width,
                    if full {
                        0.066
                    } else if cropped {
                        0.044
                    } else {
                        0.052
                    },
                    b_rz,
                ),
                Quat::from_rotation_x(0.05),
                SkinWeight::two(B_HEAD, 0.92, B_NECK, 0.08),
                18,
                26,
                |mut p| {
                    let locks = 1.0 + 0.028 * (p.x * 95.0).sin() * (p.y * 65.0).cos();
                    p.x *= locks;
                    p.z *= locks;
                    let mouth_dy = (1.613 - b_cy) - p.y;
                    let mouth_open =
                        (-((p.x / 0.024).powi(2)) - ((mouth_dy / 0.0105).powi(2))).exp();
                    if p.z > 0.0 {
                        p.z -= mouth_open * 0.036;
                    }
                    let sh = 0.88 + 0.12 * (p.z / b_rz).clamp(0.0, 1.0);
                    (p, [sh, sh, sh, 1.0])
                },
            );
            for side in [-1.0f32, 1.0] {
                m.add_ellipsoid(
                    Vec3::new(side * 0.013, 1.619, 0.097),
                    Vec3::new(0.016, 0.0052, 0.0085),
                    Quat::from_rotation_z(-side * 0.25),
                    SkinWeight::one(B_HEAD),
                    [0.94, 0.94, 0.94, 1.0],
                    8,
                    10,
                    |p| p,
                );
            }
        }
        HairStyle::RangerBraid => {
            for side in [-1.0f32, 1.0] {
                add_hair_lock(
                    &mut m,
                    &[
                        (
                            Vec3::new(side * 0.022, 1.768, 0.056),
                            0.024,
                            0.018,
                            SkinWeight::one(B_HEAD),
                        ),
                        (
                            Vec3::new(side * 0.068, 1.712, 0.054),
                            0.018,
                            0.015,
                            SkinWeight::one(B_HEAD),
                        ),
                        (
                            Vec3::new(side * 0.074, 1.645, 0.024),
                            0.011,
                            0.011,
                            SkinWeight::one(B_HEAD),
                        ),
                    ],
                    1.02,
                );
            }
            add_hair_lock(
                &mut m,
                &[
                    (
                        Vec3::new(0.0, 1.632, -0.095),
                        0.027,
                        0.024,
                        SkinWeight::one(B_HEAD),
                    ),
                    (
                        Vec3::new(0.0, 1.552, -0.109),
                        0.023,
                        0.020,
                        SkinWeight::two(B_HEAD, 0.5, B_NECK, 0.5),
                    ),
                    (
                        Vec3::new(0.0, 1.462, -0.118),
                        0.019,
                        0.017,
                        SkinWeight::two(B_NECK, 0.4, B_SPINE3, 0.6),
                    ),
                    (
                        Vec3::new(0.0, 1.370, -0.122),
                        0.012,
                        0.011,
                        SkinWeight::one(B_SPINE3),
                    ),
                ],
                1.0,
            );
        }
        HairStyle::LongWaves => {
            for side in [-1.0f32, 1.0] {
                add_hair_lock(
                    &mut m,
                    &[
                        (
                            Vec3::new(side * 0.028, 1.766, 0.052),
                            0.026,
                            0.020,
                            SkinWeight::one(B_HEAD),
                        ),
                        (
                            Vec3::new(side * 0.074, 1.695, 0.042),
                            0.022,
                            0.019,
                            SkinWeight::one(B_HEAD),
                        ),
                        (
                            Vec3::new(side * 0.082, 1.595, 0.012),
                            0.020,
                            0.018,
                            SkinWeight::two(B_HEAD, 0.5, B_NECK, 0.5),
                        ),
                        (
                            Vec3::new(side * 0.086, 1.495, -0.010),
                            0.015,
                            0.014,
                            SkinWeight::two(B_NECK, 0.3, B_SPINE3, 0.7),
                        ),
                    ],
                    1.0,
                );
            }
            let wave_rings = [
                (
                    Vec3::new(0.0, 1.66, -0.032),
                    0.092,
                    0.088,
                    SkinWeight::one(B_HEAD),
                ),
                (
                    Vec3::new(0.0, 1.565, -0.052),
                    0.098,
                    0.076,
                    SkinWeight::two(B_HEAD, 0.6, B_NECK, 0.4),
                ),
                (
                    Vec3::new(0.0, 1.470, -0.076),
                    0.102,
                    0.064,
                    SkinWeight::two(B_NECK, 0.3, B_SPINE3, 0.7),
                ),
                (
                    Vec3::new(0.0, 1.385, -0.092),
                    0.082,
                    0.046,
                    SkinWeight::one(B_SPINE3),
                ),
            ];
            let rings: Vec<LoftRing> = wave_rings
                .iter()
                .enumerate()
                .map(|(i, &(c, rx, rz, sk))| LoftRing {
                    center: c,
                    right: Vec3::X,
                    forward: Vec3::Z,
                    rx,
                    rz,
                    skin: sk,
                    color: [0.96, 0.96, 0.96, 1.0],
                    v_coord: i as f32 * 0.33,
                    profile: skirt_pleat_profile,
                })
                .collect();
            m.add_loft(&rings, 18, false, true, 1.2);
        }
        HairStyle::GatheredBun => {
            // Bande morbide raccolte sulle tempie + chignon intrecciato dietro la nuca.
            for side in [-1.0f32, 1.0] {
                add_hair_lock(
                    &mut m,
                    &[
                        (
                            Vec3::new(side * 0.020, 1.770, 0.054),
                            0.026,
                            0.020,
                            SkinWeight::one(B_HEAD),
                        ),
                        (
                            Vec3::new(side * 0.072, 1.706, 0.046),
                            0.022,
                            0.018,
                            SkinWeight::one(B_HEAD),
                        ),
                        (
                            Vec3::new(side * 0.066, 1.652, -0.055),
                            0.020,
                            0.018,
                            SkinWeight::one(B_HEAD),
                        ),
                    ],
                    1.0,
                );
            }
            m.add_ellipsoid(
                Vec3::new(0.0, 1.648, -0.126),
                Vec3::new(0.048, 0.045, 0.042),
                Quat::IDENTITY,
                SkinWeight::one(B_HEAD),
                [0.95, 0.95, 0.95, 1.0],
                14,
                16,
                |mut p| {
                    let twist = 1.0 + 0.06 * ((p.x * 80.0 + p.y * 80.0).sin());
                    p.x *= twist;
                    p.y *= twist;
                    p
                },
            );
        }
        HairStyle::TousledYouth => {
            // Ciuffi sbarazzini mossi sulla fronte alta e sulle tempie per i ragazzi del paese.
            for &(x0, x1, z1, y1) in &[
                (-0.034f32, -0.058f32, 0.082f32, 1.744f32),
                (-0.008, -0.022, 0.092, 1.748),
                (0.020, 0.036, 0.088, 1.746),
                (0.044, 0.068, 0.072, 1.732),
            ] {
                add_hair_lock(
                    &mut m,
                    &[
                        (
                            Vec3::new(x0, 1.782, 0.042),
                            0.022,
                            0.019,
                            SkinWeight::one(B_HEAD),
                        ),
                        (Vec3::new(x1, y1, z1), 0.017, 0.015, SkinWeight::one(B_HEAD)),
                    ],
                    1.03,
                );
            }
        }
        HairStyle::ThickMustache => {
            // Baffi folti spioventi da contadino / mugnaio.
            for side in [-1.0f32, 1.0] {
                m.add_ellipsoid(
                    Vec3::new(side * 0.016, 1.617, 0.098),
                    Vec3::new(0.021, 0.0068, 0.0105),
                    Quat::from_rotation_z(-side * 0.34),
                    SkinWeight::one(B_HEAD),
                    [0.95, 0.95, 0.95, 1.0],
                    10,
                    12,
                    |p| p,
                );
            }
        }
        HairStyle::SailorFullBeard => {
            add_sculpted_beard(&mut m, spec, 0.068, 1.04);
        }
        HairStyle::ElderLongBeard => {
            // Lunga barba da anziano saggio / eremita che scende morbida sul petto.
            add_sculpted_beard(&mut m, spec, 0.086, 1.02);
            add_hair_lock(
                &mut m,
                &[
                    (
                        Vec3::new(0.0, 1.545, 0.076),
                        0.038,
                        0.026,
                        SkinWeight::two(B_HEAD, 0.75, B_NECK, 0.25),
                    ),
                    (
                        Vec3::new(0.0, 1.485, 0.084),
                        0.029,
                        0.022,
                        SkinWeight::two(B_NECK, 0.55, B_SPINE3, 0.45),
                    ),
                    (
                        Vec3::new(0.0, 1.425, 0.092),
                        0.017,
                        0.014,
                        SkinWeight::one(B_SPINE3),
                    ),
                ],
                0.98,
            );
        }
        HairStyle::CrownBraids => {
            // Trecce laterali intrecciate a corona attorno alle tempie e raccolte sulla nuca.
            for side in [-1.0f32, 1.0] {
                add_hair_lock(
                    &mut m,
                    &[
                        (
                            Vec3::new(side * 0.018, 1.778, 0.056),
                            0.025,
                            0.020,
                            SkinWeight::one(B_HEAD),
                        ),
                        (
                            Vec3::new(side * 0.076, 1.732, 0.040),
                            0.024,
                            0.021,
                            SkinWeight::one(B_HEAD),
                        ),
                        (
                            Vec3::new(side * 0.086, 1.675, -0.022),
                            0.023,
                            0.022,
                            SkinWeight::one(B_HEAD),
                        ),
                        (
                            Vec3::new(side * 0.054, 1.642, -0.098),
                            0.024,
                            0.022,
                            SkinWeight::one(B_HEAD),
                        ),
                        (
                            Vec3::new(0.0, 1.638, -0.122),
                            0.028,
                            0.024,
                            SkinWeight::one(B_HEAD),
                        ),
                    ],
                    1.02,
                );
            }
        }
        HairStyle::RogueHood
        | HairStyle::RogueHoodBeard
        | HairStyle::GuardHelm
        | HairStyle::GuardHelmBeard
        | HairStyle::GuardHelmClean => {}
    }

    m
}

/// Pelle degli arti superiori: avambracci anatomici muscolosi (per chi porta le maniche rimboccate)
/// e mani umane rilassate semi-pronate (~26°) con eminenza tenar e 5 dita progressivamente flesse.
/// (Il collo è già fuso senza cuciture con il volto in `build_head_mesh`).
fn build_body_skin_mesh(spec: &CharSpec) -> SkinnedMeshBuf {
    let mut m = SkinnedMeshBuf::default();
    let fem = if spec.female { 1.0f32 } else { 0.0f32 };
    let bw = spec.face.build_width;

    // Avambracci anatomici scoperti per chi lavora con le maniche di lino rimboccate al gomito:
    // ventre muscolare del brachioradiale sotto il gomito e polso umano ovale (non cilindrico!).
    let arm_scale = (1.0 - 0.11 * fem) * bw;
    if spec.has_bare_forearms() {
        for (side, b_uarm, b_larm, b_hand) in [
            (1.0f32, B_UARM_L, B_LARM_L, B_HAND_L),
            (-1.0f32, B_UARM_R, B_LARM_R, B_HAND_R),
        ] {
            let ax = side * ARM_PIVOT_X;
            let wrist_right = Quat::from_rotation_y(-side * 0.45) * Vec3::X;
            let wrist_fwd = Quat::from_rotation_y(-side * 0.45) * Vec3::Z;
            let forearm = [
                (
                    1.000,
                    0.025 * arm_scale,
                    0.032 * arm_scale,
                    wrist_right,
                    wrist_fwd,
                    SkinWeight::two(b_larm, 0.72, b_hand, 0.28),
                ),
                (
                    1.065,
                    0.032 * arm_scale,
                    0.036 * arm_scale,
                    Vec3::X,
                    Vec3::Z,
                    SkinWeight::one(b_larm),
                ),
                (
                    1.135,
                    0.041 * arm_scale,
                    0.043 * arm_scale,
                    Vec3::X,
                    Vec3::Z,
                    SkinWeight::one(b_larm),
                ),
                (
                    1.188,
                    0.039 * arm_scale,
                    0.042 * arm_scale,
                    Vec3::X,
                    Vec3::Z,
                    SkinWeight::two(b_uarm, 0.30, b_larm, 0.70),
                ),
            ];
            let rings: Vec<LoftRing> = forearm
                .iter()
                .enumerate()
                .map(|(i, &(y, rx, rz, r_ax, f_ax, sk))| LoftRing {
                    center: Vec3::new(ax, y, 0.0),
                    right: r_ax,
                    forward: f_ax,
                    rx,
                    rz,
                    skin: sk,
                    color: [1.0, 0.99, 0.98, 1.0],
                    v_coord: i as f32 * 0.33,
                    profile: plain_profile,
                })
                .collect();
            m.add_loft(&rings, 16, false, true, 1.0);
        }
    }

    // Mani sinistra (+X) e destra (-X): orientamento umano semi-pronato naturale (~26°, dorso della
    // mano rivolto di tre quarti verso l'esterno-avanti, palmo rivolto verso la coscia) e curvatura
    // progressiva naturale delle 4 dita (dall'indice al mignolo) + pollice rilassato!
    for (side, b_larm, b_hand, b_mid) in [
        (1.0f32, B_LARM_L, B_HAND_L, B_MID_L),
        (-1.0f32, B_LARM_R, B_HAND_R, B_MID_R),
    ] {
        let ax = side * ARM_PIVOT_X;
        let scale = 1.0 - 0.09 * fem;
        // Rotazione di pronazione naturale attorno all'asse longitudinale Y dell'avambraccio:
        // `palm_in` punta verso il corpo/indietro, `palm_across` scorre dall'indice (+Z/+X) al mignolo (-Z).
        let pron = Quat::from_rotation_y(-side * 0.44);
        let p_thick = pron * Vec3::X; // asse dorso-palmare (`+side` = dorso esterno, `-side` = incavo del palmo)
        let p_across = pron * Vec3::Z; // asse radio-ulnare (da lato pollice/indice `+` a mignolo `-`)

        let palm_rings = [
            LoftRing {
                center: Vec3::new(ax, 1.005, 0.0),
                right: p_thick,
                forward: p_across,
                rx: 0.024 * scale,
                rz: 0.031 * scale,
                skin: SkinWeight::two(b_larm, 0.65, b_hand, 0.35),
                color: [1.0, 1.0, 1.0, 1.0],
                v_coord: 0.0,
                profile: plain_profile,
            },
            LoftRing {
                center: Vec3::new(ax, 0.958, 0.0) + p_across * (0.002 * scale),
                right: p_thick,
                forward: p_across,
                rx: 0.0175 * scale,
                rz: 0.040 * scale,
                skin: SkinWeight::one(b_hand),
                color: [1.0, 0.99, 0.98, 1.0],
                v_coord: 0.48,
                profile: plain_profile,
            },
            LoftRing {
                center: Vec3::new(ax, 0.913, 0.0) + p_across * (0.003 * scale)
                    - p_thick * (side * 0.002 * scale),
                right: p_thick,
                forward: p_across,
                rx: 0.0155 * scale,
                rz: 0.041 * scale,
                skin: SkinWeight::one(b_hand),
                color: [0.99, 0.95, 0.94, 1.0],
                v_coord: 0.88,
                profile: plain_profile,
            },
        ];
        m.add_loft(&palm_rings, 14, true, true, 1.0);

        // 4 dita a 3 falangi con flessione progressiva naturale a riposo (indice più disteso, mignolo più raccolto).
        for (across_off, f_len, f_rad, curl) in [
            (0.028f32, 0.067f32, 0.0079f32, 0.012f32),
            (0.009, 0.075, 0.0083, 0.016),
            (-0.010, 0.070, 0.0078, 0.019),
            (-0.027, 0.055, 0.0068, 0.022),
        ] {
            let base_c = Vec3::new(ax, 0.915, 0.0) + p_across * ((0.003 + across_off) * scale)
                - p_thick * (side * 0.002 * scale);
            let len = f_len * scale;
            let r0 = f_rad * scale;
            let inward = -p_thick * side;
            let f_rings = [
                LoftRing {
                    center: base_c,
                    right: p_thick,
                    forward: p_across,
                    rx: r0 * 0.94,
                    rz: r0,
                    skin: SkinWeight::two(b_hand, 0.78, b_mid, 0.22),
                    color: [0.99, 0.95, 0.94, 1.0],
                    v_coord: 0.0,
                    profile: plain_profile,
                },
                LoftRing {
                    center: base_c
                        + Vec3::new(0.0, -len * 0.36, 0.0)
                        + inward * (curl * 0.28 * scale),
                    right: p_thick,
                    forward: p_across,
                    rx: r0 * 0.86,
                    rz: r0 * 0.90,
                    skin: SkinWeight::two(b_hand, 0.40, b_mid, 0.60),
                    color: [0.98, 0.94, 0.92, 1.0],
                    v_coord: 0.36,
                    profile: plain_profile,
                },
                LoftRing {
                    center: base_c
                        + Vec3::new(0.0, -len * 0.70, 0.0)
                        + inward * (curl * 0.68 * scale),
                    right: p_thick,
                    forward: p_across,
                    rx: r0 * 0.76,
                    rz: r0 * 0.80,
                    skin: SkinWeight::one(b_mid),
                    color: [0.97, 0.92, 0.90, 1.0],
                    v_coord: 0.70,
                    profile: plain_profile,
                },
                LoftRing {
                    center: base_c
                        + Vec3::new(0.0, -len * 0.98, 0.0)
                        + inward * (curl * 1.08 * scale),
                    right: p_thick,
                    forward: p_across,
                    rx: r0 * 0.60,
                    rz: r0 * 0.64,
                    skin: SkinWeight::one(b_mid),
                    color: [0.96, 0.89, 0.87, 1.0],
                    v_coord: 1.0,
                    profile: plain_profile,
                },
            ];
            m.add_loft(&f_rings, 8, true, true, 0.6);
        }

        // Eminenza tenar e pollice opponibile rilassato davanti all'indice.
        let inward = -p_thick * side;
        let th_base =
            Vec3::new(ax, 0.962, 0.0) + p_across * (0.026 * scale) + inward * (0.005 * scale);
        let th_rings = [
            LoftRing {
                center: th_base,
                right: p_thick,
                forward: p_across,
                rx: 0.0125 * scale,
                rz: 0.0135 * scale,
                skin: SkinWeight::one(b_hand),
                color: [0.99, 0.96, 0.95, 1.0],
                v_coord: 0.0,
                profile: plain_profile,
            },
            LoftRing {
                center: th_base
                    + Vec3::new(0.0, -0.028 * scale, 0.0)
                    + p_across * (0.016 * scale)
                    + inward * (0.007 * scale),
                right: p_thick,
                forward: p_across,
                rx: 0.0098 * scale,
                rz: 0.0104 * scale,
                skin: SkinWeight::one(b_hand),
                color: [0.98, 0.93, 0.91, 1.0],
                v_coord: 0.55,
                profile: plain_profile,
            },
            LoftRing {
                center: th_base
                    + Vec3::new(0.0, -0.054 * scale, 0.0)
                    + p_across * (0.022 * scale)
                    + inward * (0.011 * scale),
                right: p_thick,
                forward: p_across,
                rx: 0.0075 * scale,
                rz: 0.0080 * scale,
                skin: SkinWeight::two(b_hand, 0.65, b_mid, 0.35),
                color: [0.96, 0.90, 0.88, 1.0],
                v_coord: 1.0,
                profile: plain_profile,
            },
        ];
        m.add_loft(&th_rings, 8, true, true, 0.6);
    }

    m
}

/// Strato sartoriale interno in lino/cotone naturale (`cloth_linen_mat`):
/// colletto della camicia sotto la tunica, maniche rimboccate con risvolto al gomito per gli artigiani,
/// maniche intere in lino dell'arciera/gambeson e balza della sottoveste femminile.
fn build_linen_mesh(spec: &CharSpec) -> SkinnedMeshBuf {
    let mut m = SkinnedMeshBuf::default();
    let fem = if spec.female { 1.0f32 } else { 0.0f32 };
    let bw = spec.face.build_width;

    // 1. Colletto interno della camicia di lino attorno alla base del collo (`y = 1.462..1.518`),
    // che elimina l'aspetto da manichino col collo nudo innestato su un cilindro!
    let collar_rings = [
        LoftRing {
            center: Vec3::new(0.0, 1.456, 0.005),
            right: Vec3::X,
            forward: Vec3::Z,
            rx: (0.098 - 0.009 * fem) * bw,
            rz: 0.088 - 0.006 * fem,
            skin: SkinWeight::two(B_SPINE3, 0.8, B_NECK, 0.2),
            color: [0.92, 0.90, 0.88, 1.0],
            v_coord: 0.0,
            profile: collar_v_profile,
        },
        LoftRing {
            center: Vec3::new(0.0, 1.492, 0.006),
            right: Vec3::X,
            forward: Vec3::Z,
            rx: (0.076 - 0.007 * fem) * bw,
            rz: 0.073 - 0.005 * fem,
            skin: SkinWeight::two(B_SPINE3, 0.45, B_NECK, 0.55),
            color: [1.0, 0.99, 0.98, 1.0],
            v_coord: 0.45,
            profile: collar_v_profile,
        },
        LoftRing {
            center: Vec3::new(0.0, 1.500, 0.007),
            right: Vec3::X,
            forward: Vec3::Z,
            rx: (0.071 - 0.006 * fem) * bw,
            rz: 0.068 - 0.005 * fem,
            skin: SkinWeight::two(B_SPINE3, 0.25, B_NECK, 0.75),
            color: [1.02, 1.01, 1.0, 1.0],
            v_coord: 0.8,
            profile: collar_v_profile,
        },
    ];
    m.add_loft(&collar_rings, 20, false, false, 1.6);

    // 2. Maniche della camicia di lino:
    // - `has_bare_forearms()` (oste, fabbro, fornaia): maniche morbide in lino dalla spalla fino al
    //   risvolto arrotolato sotto il gomito (`y = 1.155`)!
    // - `RangerDoublet` (arciera) e `TownGuardArmor` (gambeson): manica lunga in lino fino al polso (`y = 0.99`)!
    // - Protagonisti (`giocatrice`, `giocatore`) e costiero: polsini di camicia in lino ai polsi!
    let arm_scale = (1.0 - 0.11 * fem) * bw;
    for (side, b_clav, b_uarm, b_larm) in [
        (1.0f32, B_CLAV_L, B_UARM_L, B_LARM_L),
        (-1.0f32, B_CLAV_R, B_UARM_R, B_LARM_R),
    ] {
        let ax = side * ARM_PIVOT_X;
        if spec.has_bare_forearms() {
            // Manica in lino dalla spalla interna (`0.58 * ax`) fino al gomito con risvolto rimboccato!
            let rolled = [
                (
                    ax,
                    1.152,
                    0.051 * arm_scale,
                    SkinWeight::two(b_uarm, 0.20, b_larm, 0.80),
                    1.04,
                ),
                (
                    ax,
                    1.188,
                    0.054 * arm_scale,
                    SkinWeight::two(b_uarm, 0.40, b_larm, 0.60),
                    1.02,
                ),
                (
                    ax,
                    1.215,
                    0.049 * arm_scale,
                    SkinWeight::two(b_uarm, 0.65, b_larm, 0.35),
                    0.95,
                ),
                (
                    ax * 0.98,
                    1.355,
                    0.054 * arm_scale,
                    SkinWeight::one(b_uarm),
                    0.99,
                ),
                (
                    ax * 0.82,
                    1.425,
                    0.056 * arm_scale,
                    SkinWeight::two(b_clav, 0.50, b_uarm, 0.50),
                    1.00,
                ),
                (
                    ax * 0.56,
                    1.440,
                    0.050 * arm_scale,
                    SkinWeight::two(B_SPINE3, 0.55, b_clav, 0.45),
                    0.96,
                ),
            ];
            let rings: Vec<LoftRing> = rolled
                .iter()
                .map(|&(cx, y, r, sk, sh)| LoftRing {
                    center: Vec3::new(cx, y, 0.0),
                    right: Vec3::X,
                    forward: Vec3::Z,
                    rx: r,
                    rz: r * 1.04,
                    skin: sk,
                    color: [sh, sh, sh, 1.0],
                    v_coord: (1.46 - y) * 2.2,
                    profile: fold_profile,
                })
                .collect();
            m.add_loft(&rings, 16, true, true, 1.3);
        } else if matches!(
            spec.outfit,
            OutfitStyle::RangerDoublet | OutfitStyle::TownGuardArmor
        ) {
            let full_linen = [
                (ax, 0.990, 0.039 * arm_scale, SkinWeight::one(b_larm)),
                (ax, 1.070, 0.044 * arm_scale, SkinWeight::one(b_larm)),
                (
                    ax,
                    1.165,
                    0.048 * arm_scale,
                    SkinWeight::two(b_uarm, 0.25, b_larm, 0.75),
                ),
                (
                    ax,
                    1.230,
                    0.051 * arm_scale,
                    SkinWeight::two(b_uarm, 0.65, b_larm, 0.35),
                ),
                (ax * 0.98, 1.360, 0.055 * arm_scale, SkinWeight::one(b_uarm)),
                (
                    ax * 0.82,
                    1.425,
                    0.056 * arm_scale,
                    SkinWeight::two(b_clav, 0.50, b_uarm, 0.50),
                ),
                (
                    ax * 0.56,
                    1.440,
                    0.050 * arm_scale,
                    SkinWeight::two(B_SPINE3, 0.55, b_clav, 0.45),
                ),
            ];
            let rings: Vec<LoftRing> = full_linen
                .iter()
                .map(|&(cx, y, r, sk)| LoftRing {
                    center: Vec3::new(cx, y, 0.0),
                    right: Vec3::X,
                    forward: Vec3::Z,
                    rx: r,
                    rz: r * 1.04,
                    skin: sk,
                    color: [1.0, 1.0, 1.0, 1.0],
                    v_coord: (1.46 - y) * 2.0,
                    profile: fold_profile,
                })
                .collect();
            m.add_loft(&rings, 16, true, true, 1.3);
        } else {
            // Polsini della camicia di lino che spuntano elegantemente sotto la manica/bracciale (`y = 0.982..1.012`).
            let cuff = [
                LoftRing {
                    center: Vec3::new(ax, 0.984, 0.0),
                    right: Vec3::X,
                    forward: Vec3::Z,
                    rx: 0.036 * arm_scale,
                    rz: 0.038 * arm_scale,
                    skin: SkinWeight::one(b_larm),
                    color: [0.98, 0.97, 0.95, 1.0],
                    v_coord: 0.0,
                    profile: fold_profile,
                },
                LoftRing {
                    center: Vec3::new(ax, 1.014, 0.0),
                    right: Vec3::X,
                    forward: Vec3::Z,
                    rx: 0.039 * arm_scale,
                    rz: 0.041 * arm_scale,
                    skin: SkinWeight::one(b_larm),
                    color: [0.94, 0.93, 0.91, 1.0],
                    v_coord: 0.2,
                    profile: fold_profile,
                },
            ];
            m.add_loft(&cuff, 12, true, true, 1.0);
        }
    }

    // 3. Balza della sottoveste in lino naturale che spunta sotto l'orlo delle vesti femminili.
    if spec.female && spec.has_long_skirt_or_robe() {
        let petticoat = [
            LoftRing {
                center: Vec3::new(0.0, 0.20, 0.0),
                right: Vec3::X,
                forward: Vec3::Z,
                rx: 0.242,
                rz: 0.205,
                skin: SkinWeight::two(B_CALF_L, 0.5, B_CALF_R, 0.5),
                color: [0.94, 0.92, 0.89, 1.0],
                v_coord: 0.0,
                profile: skirt_pleat_profile,
            },
            LoftRing {
                center: Vec3::new(0.0, 0.275, 0.0),
                right: Vec3::X,
                forward: Vec3::Z,
                rx: 0.228,
                rz: 0.192,
                skin: SkinWeight::two(B_CALF_L, 0.5, B_CALF_R, 0.5),
                color: [0.88, 0.86, 0.83, 1.0],
                v_coord: 0.3,
                profile: skirt_pleat_profile,
            },
        ];
        m.add_loft(&petticoat, 24, true, true, 2.2);
    }

    // 4. Copricapi in lino naturale (`MillerCoif` da fornaia/mugnaio ed `ElderKerchief` fazzoletto da capo).
    match spec.headgear {
        Headgear::MillerCoif => {
            m.add_ellipsoid(
                Vec3::new(0.0, HEAD_CENTER_Y + 0.070, -0.008),
                Vec3::new(0.110, 0.086, 0.124),
                Quat::from_rotation_x(-0.09),
                SkinWeight::one(B_HEAD),
                [1.0, 1.0, 0.99, 1.0],
                16,
                22,
                |mut p| {
                    let puff = 1.0
                        + 0.045
                            * ((p.x * 58.0).sin() + (p.z * 52.0).cos())
                            * (p.y / 0.086).max(0.0);
                    p.x *= puff;
                    p.z *= puff;
                    if p.y < -0.020 {
                        p.x *= 0.91;
                        p.z *= 0.92;
                        p.y = p.y.max(-0.036);
                    }
                    p
                },
            );
        }
        Headgear::ElderKerchief => {
            m.add_ellipsoid(
                Vec3::new(0.0, HEAD_CENTER_Y + 0.048, -0.014),
                Vec3::new(0.104, 0.104, 0.124),
                Quat::from_rotation_x(-0.05),
                SkinWeight::two(B_HEAD, 0.88, B_NECK, 0.12),
                [0.98, 0.97, 0.95, 1.0],
                18,
                24,
                |mut p| {
                    let nz = p.z / 0.124;
                    let ny = p.y / 0.104;
                    // Lascia il viso aperto sul davanti, avvolgendo tempie, orecchie e nuca a fazzoletto triangolare.
                    if nz > 0.22 && ny < 0.36 {
                        p.z = 0.027;
                        p.x *= 0.96;
                    }
                    if nz < -0.35 && ny < -0.10 {
                        p.z -= 0.028 * (-ny);
                        p.x *= 1.0 - (-ny) * 0.25;
                    }
                    p
                },
            );
        }
        _ => {}
    }

    m
}

/// Tunica / farsetto / corpetto / veste principale (`cloth_tunic_mat`, Charlie sheen).
fn build_tunic_mesh(spec: &CharSpec) -> SkinnedMeshBuf {
    let mut m = SkinnedMeshBuf::default();
    let fem = if spec.female { 1.0f32 } else { 0.0f32 };
    let bw = spec.face.build_width;

    let mut slices: Vec<(f32, f32, f32, f32)> = Vec::new();
    if spec.has_long_skirt_or_robe() {
        slices.extend_from_slice(&[
            (0.245, 0.232, 0.198, 0.000),
            (0.450, 0.210, 0.178, 0.000),
            (0.670, 0.188, 0.158, 0.000),
            (0.860, (0.170 - 0.004 * fem) * bw, 0.140, -0.002),
        ]);
    } else {
        // Casacca / farsetto a falde sopra le brache (più corto per panciotto d'oste/fabbro, a mezza coscia per avventurieri).
        let hem_y = if matches!(
            spec.outfit,
            OutfitStyle::MerchantWaistcoat | OutfitStyle::ArtisanApron
        ) {
            0.84
        } else {
            0.73
        };
        slices.extend_from_slice(&[
            (
                hem_y,
                (0.184 - 0.010 * fem) * bw,
                0.140 - 0.004 * fem,
                -0.001,
            ),
            (
                0.88,
                (0.168 - 0.008 * fem) * bw,
                0.132 - 0.004 * fem,
                -0.002,
            ),
        ]);
    }

    // Silhouette anatomica umana del tronco: punto vita sfiancato (`y = 1.05`), pettorali/seno e
    // scapole con solco vertebrale (`y = 1.20..1.35`) e spalle ampie raccordate alle maniche!
    slices.extend_from_slice(&[
        (0.97, (0.152 - 0.016 * fem) * bw, 0.118 - 0.008 * fem, 0.002),
        (1.06, (0.142 - 0.022 * fem) * bw, 0.110 - 0.011 * fem, 0.004),
        (1.18, (0.160 - 0.018 * fem) * bw, 0.122 + 0.004 * fem, 0.008),
        (1.29, (0.176 - 0.018 * fem) * bw, 0.130 + 0.006 * fem, 0.011),
        (
            1.388,
            (0.192 - 0.020 * fem) * bw,
            0.122 - 0.004 * fem,
            0.006,
        ),
        (
            1.440,
            (0.160 - 0.016 * fem) * bw,
            0.104 - 0.005 * fem,
            0.004,
        ),
        (
            1.474,
            (0.096 - 0.009 * fem) * bw,
            0.085 - 0.005 * fem,
            0.003,
        ),
    ]);

    let chest_prof: fn(f32) -> (f32, f32, f32) = if spec.female {
        female_chest_profile
    } else {
        male_chest_profile
    };

    let rings: Vec<LoftRing> = slices
        .iter()
        .map(|&(y, rx, rz, dz)| {
            let sk = if y < 0.84 {
                if y < 0.48 {
                    SkinWeight::two(B_CALF_L, 0.5, B_CALF_R, 0.5)
                } else {
                    SkinWeight::two(B_THIGH_L, 0.5, B_THIGH_R, 0.5)
                }
            } else {
                torso_skin_at(y)
            };
            let prof: fn(f32) -> (f32, f32, f32) = if y < 0.72 && spec.has_long_skirt_or_robe() {
                skirt_pleat_profile
            } else if y < 0.98 {
                hip_drape_profile
            } else if (1.16..=1.40).contains(&y) {
                chest_prof
            } else {
                fold_profile
            };
            // Occlusione ambientale sartoriale: punto vita sotto la cintura (`y ~ 1.01`), piega
            // ascellare/sottospalla (`y ~ 1.38`) e patina naturale d'orlo vicino a terra (`y < 0.36`).
            let waist_ao = 1.0
                - (-((y - 1.01) * 16.0).powi(2)).exp() * 0.15
                - (-((y - 1.37) * 14.0).powi(2)).exp() * 0.07;
            let hem_patina = if spec.has_long_skirt_or_robe() {
                1.0 - smoothstep_f(0.38, 0.22, y) * 0.12
            } else {
                1.0
            };
            let ring_sh = waist_ao * hem_patina;
            LoftRing {
                center: Vec3::new(0.0, y, dz),
                right: Vec3::X,
                forward: Vec3::Z,
                rx,
                rz,
                skin: sk,
                color: [ring_sh, ring_sh * 0.995, ring_sh * 0.985, 1.0],
                v_coord: (1.50 - y) * 1.6,
                profile: prof,
            }
        })
        .collect();
    m.add_loft(&rings, 28, true, true, 2.2);

    // Maniche esterne nella stoffa della tunica SOLO per i costumi a manica lunga
    // (panciotto d'oste, fabbro, fornaia, arciera e guardia mostrano le maniche della camicia/gambeson in lino!).
    let has_outer_sleeves = !spec.has_bare_forearms()
        && !matches!(
            spec.outfit,
            OutfitStyle::RangerDoublet | OutfitStyle::TownGuardArmor
        );

    let arm_scale = (1.0 - 0.11 * fem) * bw;
    for (side, b_clav, b_uarm, b_larm) in [
        (1.0f32, B_CLAV_L, B_UARM_L, B_LARM_L),
        (-1.0f32, B_CLAV_R, B_UARM_R, B_LARM_R),
    ] {
        let ax = side * ARM_PIVOT_X;
        if has_outer_sleeves {
            // Radice profonda nella spalla (`0.54 * ax`) così deltoide e torace si fondono senza l'effetto "palloncino"!
            let sleeve = [
                (ax, 1.000, 0.040 * arm_scale, SkinWeight::one(b_larm)),
                (ax, 1.075, 0.045 * arm_scale, SkinWeight::one(b_larm)),
                (
                    ax,
                    1.165,
                    0.049 * arm_scale,
                    SkinWeight::two(b_uarm, 0.25, b_larm, 0.75),
                ),
                (
                    ax,
                    1.235,
                    0.052 * arm_scale,
                    SkinWeight::two(b_uarm, 0.65, b_larm, 0.35),
                ),
                (ax * 0.98, 1.362, 0.056 * arm_scale, SkinWeight::one(b_uarm)),
                (
                    ax * 0.82,
                    1.422,
                    0.058 * arm_scale,
                    SkinWeight::two(b_clav, 0.45, b_uarm, 0.55),
                ),
                (
                    ax * 0.54,
                    1.438,
                    0.052 * arm_scale,
                    SkinWeight::two(B_SPINE3, 0.55, b_clav, 0.45),
                ),
            ];
            let s_rings: Vec<LoftRing> = sleeve
                .iter()
                .map(|&(cx, y, r, sk)| LoftRing {
                    center: Vec3::new(cx, y, 0.0),
                    right: Vec3::X,
                    forward: Vec3::Z,
                    rx: r,
                    rz: r * 1.04,
                    skin: sk,
                    color: [1.0, 1.0, 1.0, 1.0],
                    v_coord: (1.48 - y) * 2.0,
                    profile: fold_profile,
                })
                .collect();
            m.add_loft(&s_rings, 16, true, true, 1.3);
        } else {
            let cap_rings = [
                LoftRing {
                    center: Vec3::new(ax * 0.78, 1.424, 0.0),
                    right: Vec3::X,
                    forward: Vec3::Z,
                    rx: 0.066 * arm_scale,
                    rz: 0.068 * arm_scale,
                    skin: SkinWeight::two(b_clav, 0.50, b_uarm, 0.50),
                    color: [0.96, 0.96, 0.96, 1.0],
                    v_coord: 0.0,
                    profile: fold_profile,
                },
                LoftRing {
                    center: Vec3::new(ax * 0.44, 1.448, 0.002),
                    right: Vec3::X,
                    forward: Vec3::Z,
                    rx: 0.064 * arm_scale,
                    rz: 0.072 * arm_scale,
                    skin: SkinWeight::two(B_SPINE3, 0.70, b_clav, 0.30),
                    color: [1.0, 1.0, 1.0, 1.0],
                    v_coord: 0.3,
                    profile: fold_profile,
                },
            ];
            m.add_loft(&cap_rings, 16, false, false, 1.0);
        }
    }

    m
}

/// Strato sartoriale esterno caratterizzante (`cloth_accent_mat`, `accent_rgb`):
/// spallaccio trapuntato degli avventurieri, mantello del viandante, cappuccio e sciarpa del ladro,
/// scapolare del prete, grembiuli dell'oste/fabbro/fornaia, scialle dell'erborista, fascia marinara!
fn build_accent_cloth_mesh(spec: &CharSpec) -> SkinnedMeshBuf {
    let mut m = SkinnedMeshBuf::default();
    let fem = if spec.female { 1.0f32 } else { 0.0f32 };
    let bw = spec.face.build_width;

    match spec.outfit {
        OutfitStyle::AdventurerBrigandine => {
            let yoke_prof: fn(f32) -> (f32, f32, f32) = if spec.female {
                female_chest_profile
            } else {
                male_chest_profile
            };
            let yoke = [
                LoftRing {
                    center: Vec3::new(0.0, 1.335, 0.012),
                    right: Vec3::X,
                    forward: Vec3::Z,
                    rx: (0.194 - 0.018 * fem) * bw,
                    rz: 0.148 + 0.008 * fem,
                    skin: SkinWeight::one(B_SPINE3),
                    color: [0.95, 0.94, 0.93, 1.0],
                    v_coord: 0.0,
                    profile: yoke_prof,
                },
                LoftRing {
                    center: Vec3::new(0.0, 1.422, 0.006),
                    right: Vec3::X,
                    forward: Vec3::Z,
                    rx: (0.198 - 0.018 * fem) * bw,
                    rz: 0.130,
                    skin: SkinWeight::one(B_SPINE3),
                    color: [1.0, 1.0, 1.0, 1.0],
                    v_coord: 0.45,
                    profile: fold_profile,
                },
                LoftRing {
                    center: Vec3::new(0.0, 1.474, 0.004),
                    right: Vec3::X,
                    forward: Vec3::Z,
                    rx: (0.106 - 0.010 * fem) * bw,
                    rz: 0.092,
                    skin: SkinWeight::two(B_SPINE3, 0.65, B_NECK, 0.35),
                    color: [1.02, 1.01, 1.0, 1.0],
                    v_coord: 0.85,
                    profile: collar_v_profile,
                },
            ];
            m.add_loft(&yoke, 28, false, false, 2.0);
        }
        OutfitStyle::WayfarerCloak => {
            let cloak = [
                LoftRing {
                    center: Vec3::new(0.0, 0.98, -0.028),
                    right: Vec3::X,
                    forward: Vec3::Z,
                    rx: 0.258,
                    rz: 0.168,
                    skin: SkinWeight::two(B_SPINE1, 0.6, B_SPINE2, 0.4),
                    color: [0.90, 0.89, 0.87, 1.0],
                    v_coord: 0.0,
                    profile: skirt_pleat_profile,
                },
                LoftRing {
                    center: Vec3::new(0.0, 1.22, -0.014),
                    right: Vec3::X,
                    forward: Vec3::Z,
                    rx: 0.256,
                    rz: 0.178,
                    skin: SkinWeight::two(B_SPINE2, 0.4, B_SPINE3, 0.6),
                    color: [0.96, 0.95, 0.94, 1.0],
                    v_coord: 0.4,
                    profile: skirt_pleat_profile,
                },
                LoftRing {
                    center: Vec3::new(0.0, 1.40, -0.004),
                    right: Vec3::X,
                    forward: Vec3::Z,
                    rx: 0.242,
                    rz: 0.158,
                    skin: SkinWeight::one(B_SPINE3),
                    color: [1.0, 1.0, 1.0, 1.0],
                    v_coord: 0.75,
                    profile: fold_profile,
                },
                LoftRing {
                    center: Vec3::new(0.0, 1.488, 0.003),
                    right: Vec3::X,
                    forward: Vec3::Z,
                    rx: 0.102,
                    rz: 0.095,
                    skin: SkinWeight::two(B_SPINE3, 0.5, B_NECK, 0.5),
                    color: [1.02, 1.02, 1.0, 1.0],
                    v_coord: 1.0,
                    profile: plain_profile,
                },
            ];
            m.add_loft(&cloak, 26, false, true, 2.2);
        }
        OutfitStyle::RogueCowl => {
            m.add_ellipsoid(
                Vec3::new(0.0, HEAD_CENTER_Y + 0.009, -0.005),
                Vec3::new(0.106, 0.130, 0.124),
                Quat::IDENTITY,
                SkinWeight::two(B_HEAD, 0.84, B_NECK, 0.16),
                [1.0, 1.0, 1.0, 1.0],
                18,
                22,
                |mut p| {
                    let nz = p.z / 0.124;
                    let ny = p.y / 0.130;
                    if nz > 0.20 && ny < 0.46 && ny > -0.66 {
                        p.z = 0.024;
                        p.x *= 1.07;
                    }
                    if nz < -0.45 && ny < 0.15 {
                        p.z -= 0.042 * (1.0 - ny.abs());
                    }
                    p
                },
            );
            let cowl = [
                LoftRing {
                    center: Vec3::new(0.0, 1.29, 0.002),
                    right: Vec3::X,
                    forward: Vec3::Z,
                    rx: 0.236,
                    rz: 0.164,
                    skin: SkinWeight::two(B_SPINE2, 0.35, B_SPINE3, 0.65),
                    color: [0.92, 0.90, 0.90, 1.0],
                    v_coord: 0.0,
                    profile: fold_profile,
                },
                LoftRing {
                    center: Vec3::new(0.0, 1.43, 0.002),
                    right: Vec3::X,
                    forward: Vec3::Z,
                    rx: 0.214,
                    rz: 0.144,
                    skin: SkinWeight::one(B_SPINE3),
                    color: [0.98, 0.97, 0.97, 1.0],
                    v_coord: 0.55,
                    profile: fold_profile,
                },
                LoftRing {
                    center: Vec3::new(0.0, 1.505, 0.002),
                    right: Vec3::X,
                    forward: Vec3::Z,
                    rx: 0.098,
                    rz: 0.096,
                    skin: SkinWeight::two(B_NECK, 0.7, B_HEAD, 0.3),
                    color: [1.0, 1.0, 1.0, 1.0],
                    v_coord: 1.0,
                    profile: plain_profile,
                },
            ];
            m.add_loft(&cowl, 22, false, false, 1.8);
        }
        OutfitStyle::ClericCassock => {
            let stole = [
                (0.42, 0.068, 0.218, 0.000),
                (0.72, 0.064, 0.184, 0.001),
                (1.02, 0.060, 0.136, 0.005),
                (1.29, 0.066, 0.156, 0.013),
                (1.46, 0.084, 0.114, 0.004),
            ];
            let rings: Vec<LoftRing> = stole
                .iter()
                .map(|&(y, rx, rz, dz)| {
                    let sk = if y < 0.84 {
                        if y < 0.50 {
                            SkinWeight::two(B_CALF_L, 0.5, B_CALF_R, 0.5)
                        } else {
                            SkinWeight::two(B_THIGH_L, 0.5, B_THIGH_R, 0.5)
                        }
                    } else {
                        torso_skin_at(y)
                    };
                    LoftRing {
                        center: Vec3::new(0.0, y, dz),
                        right: Vec3::X,
                        forward: Vec3::Z,
                        rx,
                        rz,
                        skin: sk,
                        color: [1.0, 1.0, 1.0, 1.0],
                        v_coord: (1.48 - y) * 1.5,
                        profile: fold_profile,
                    }
                })
                .collect();
            m.add_loft(&rings, 18, true, true, 1.2);
        }
        OutfitStyle::MerchantWaistcoat | OutfitStyle::VillagerBodiceApron => {
            let bot_y = if spec.female { 0.34 } else { 0.62 };
            let apron_slices = [
                (
                    bot_y,
                    if spec.female { 0.222 } else { 0.188 },
                    if spec.female { 0.194 } else { 0.154 },
                ),
                (
                    0.68,
                    if spec.female { 0.196 } else { 0.182 },
                    if spec.female { 0.166 } else { 0.150 },
                ),
                (0.86, 0.176 - 0.004 * fem, 0.148),
                (1.015, 0.150 - 0.018 * fem, 0.122 - 0.008 * fem),
            ];
            let rings: Vec<LoftRing> = apron_slices
                .iter()
                .map(|&(y, rx, rz)| {
                    let sk = if y < 0.84 {
                        if y < 0.50 {
                            SkinWeight::two(B_CALF_L, 0.5, B_CALF_R, 0.5)
                        } else {
                            SkinWeight::two(B_THIGH_L, 0.5, B_THIGH_R, 0.5)
                        }
                    } else {
                        torso_skin_at(y)
                    };
                    LoftRing {
                        center: Vec3::new(0.0, y, 0.004),
                        right: Vec3::X,
                        forward: Vec3::Z,
                        rx,
                        rz,
                        skin: sk,
                        color: [1.0, 0.99, 0.98, 1.0],
                        v_coord: (1.04 - y) * 1.8,
                        profile: front_apron_profile,
                    }
                })
                .collect();
            m.add_loft(&rings, 26, true, true, 1.4);
        }
        OutfitStyle::ArtisanApron => {
            let bib_slices = [
                (0.56, 0.192 * bw, 0.156, 0.002),
                (0.84, 0.184 * bw, 0.146, 0.002),
                (1.02, 0.162 * bw, 0.126, 0.005),
                (1.20, 0.136 * bw, 0.138, 0.012),
                (1.34, 0.116 * bw, 0.144, 0.014),
            ];
            let rings: Vec<LoftRing> = bib_slices
                .iter()
                .map(|&(y, rx, rz, dz)| {
                    let sk = if y < 0.84 {
                        SkinWeight::two(B_THIGH_L, 0.5, B_THIGH_R, 0.5)
                    } else {
                        torso_skin_at(y)
                    };
                    LoftRing {
                        center: Vec3::new(0.0, y, dz),
                        right: Vec3::X,
                        forward: Vec3::Z,
                        rx,
                        rz,
                        skin: sk,
                        color: [0.98, 0.96, 0.94, 1.0],
                        v_coord: (1.36 - y) * 1.6,
                        profile: front_apron_profile,
                    }
                })
                .collect();
            m.add_loft(&rings, 26, true, true, 1.4);
        }
        OutfitStyle::RangerDoublet | OutfitStyle::CoastalTunic => {
            // Pellegrina corta / fascia da spalla costiera o da cacciatrice (segue il profilo pettorale/seno con margine netto!).
            let wrap_prof: fn(f32) -> (f32, f32, f32) = if spec.female {
                female_chest_profile
            } else {
                male_chest_profile
            };
            let wrap = [
                LoftRing {
                    center: Vec3::new(0.0, 1.32, 0.009),
                    right: Vec3::X,
                    forward: Vec3::Z,
                    rx: (0.214 - 0.016 * fem) * bw,
                    rz: 0.146 + 0.006 * fem,
                    skin: SkinWeight::one(B_SPINE3),
                    color: [0.95, 0.94, 0.93, 1.0],
                    v_coord: 0.0,
                    profile: wrap_prof,
                },
                LoftRing {
                    center: Vec3::new(0.0, 1.43, 0.004),
                    right: Vec3::X,
                    forward: Vec3::Z,
                    rx: (0.198 - 0.016 * fem) * bw,
                    rz: 0.128,
                    skin: SkinWeight::one(B_SPINE3),
                    color: [1.0, 1.0, 1.0, 1.0],
                    v_coord: 0.55,
                    profile: fold_profile,
                },
                LoftRing {
                    center: Vec3::new(0.0, 1.495, 0.004),
                    right: Vec3::X,
                    forward: Vec3::Z,
                    rx: 0.094,
                    rz: 0.089,
                    skin: SkinWeight::two(B_SPINE3, 0.5, B_NECK, 0.5),
                    color: [1.02, 1.02, 1.0, 1.0],
                    v_coord: 1.0,
                    profile: collar_v_profile,
                },
            ];
            m.add_loft(&wrap, 28, false, false, 1.8);
        }
        OutfitStyle::HerbalistShawlGown => {
            // Ampio scialle di lana naturale avvolto sulle spalle e sul busto (`y = 1.13..1.49`) senza compenetrazione!
            let shawl = [
                LoftRing {
                    center: Vec3::new(0.0, 1.13, 0.004),
                    right: Vec3::X,
                    forward: Vec3::Z,
                    rx: 0.184,
                    rz: 0.146,
                    skin: SkinWeight::two(B_SPINE1, 0.3, B_SPINE2, 0.7),
                    color: [0.93, 0.92, 0.90, 1.0],
                    v_coord: 0.0,
                    profile: skirt_pleat_profile,
                },
                LoftRing {
                    center: Vec3::new(0.0, 1.29, 0.012),
                    right: Vec3::X,
                    forward: Vec3::Z,
                    rx: 0.218,
                    rz: 0.156,
                    skin: SkinWeight::one(B_SPINE3),
                    color: [0.98, 0.97, 0.96, 1.0],
                    v_coord: 0.5,
                    profile: female_chest_profile,
                },
                LoftRing {
                    center: Vec3::new(0.0, 1.425, 0.002),
                    right: Vec3::X,
                    forward: Vec3::Z,
                    rx: 0.204,
                    rz: 0.132,
                    skin: SkinWeight::one(B_SPINE3),
                    color: [1.0, 1.0, 1.0, 1.0],
                    v_coord: 0.8,
                    profile: fold_profile,
                },
                LoftRing {
                    center: Vec3::new(0.0, 1.488, 0.004),
                    right: Vec3::X,
                    forward: Vec3::Z,
                    rx: 0.092,
                    rz: 0.086,
                    skin: SkinWeight::two(B_SPINE3, 0.55, B_NECK, 0.45),
                    color: [1.02, 1.02, 1.0, 1.0],
                    v_coord: 1.0,
                    profile: collar_v_profile,
                },
            ];
            m.add_loft(&shawl, 24, false, false, 2.0);
        }
        OutfitStyle::TownGuardArmor => {}
    }

    // Copricapi sartoriali in panno/paglia intrecciata (`PeasantBrimHat`, `MerchantBeret`).
    match spec.headgear {
        Headgear::PeasantBrimHat => {
            m.add_ellipsoid(
                Vec3::new(0.0, HEAD_CENTER_Y + 0.068, -0.006),
                Vec3::new(0.102, 0.084, 0.118),
                Quat::from_rotation_x(-0.08),
                SkinWeight::one(B_HEAD),
                [1.0, 0.98, 0.94, 1.0],
                18,
                28,
                |mut p| {
                    if p.y < -0.012 {
                        let brim = ((-p.y - 0.012) / 0.056).clamp(0.0, 1.0);
                        let wave = 0.006 * (p.x * 26.0).cos();
                        p.x *= 1.0 + brim * 0.68;
                        p.z *= 1.0 + brim * 0.58;
                        p.y = -0.024 + wave * brim;
                    }
                    p
                },
            );
        }
        Headgear::MerchantBeret => {
            m.add_ellipsoid(
                Vec3::new(0.006, HEAD_CENTER_Y + 0.072, -0.006),
                Vec3::new(0.122, 0.070, 0.128),
                Quat::from_rotation_z(0.11) * Quat::from_rotation_x(-0.08),
                SkinWeight::one(B_HEAD),
                [1.0, 0.99, 0.98, 1.0],
                16,
                24,
                |mut p| {
                    let pleat =
                        1.0 + 0.038 * (p.x * 52.0 + p.z * 48.0).sin() * (p.y / 0.070).max(0.0);
                    p.x *= pleat;
                    p.z *= pleat;
                    if p.y < -0.014 {
                        p.x *= 0.84;
                        p.z *= 0.88;
                        p.y = p.y.max(-0.030);
                    }
                    p
                },
            );
        }
        _ => {}
    }

    m
}

/// Brache / pantaloni articolati sulle cosce e sui polpacci fino al bordo degli stivali.
fn build_trousers_mesh(spec: &CharSpec) -> SkinnedMeshBuf {
    let mut m = SkinnedMeshBuf::default();
    let fem = if spec.female { 1.0f32 } else { 0.0f32 };
    let leg_scale = (1.0 - 0.08 * fem) * spec.face.build_width.sqrt();

    for (side, b_thigh, b_calf) in [
        (1.0f32, B_THIGH_L, B_CALF_L),
        (-1.0f32, B_THIGH_R, B_CALF_R),
    ] {
        let lx = side * 0.092;
        let slices = [
            (
                0.27,
                0.053 * leg_scale,
                0.057 * leg_scale,
                0.002,
                SkinWeight::one(b_calf),
            ),
            (
                0.39,
                0.063 * leg_scale,
                0.067 * leg_scale,
                -0.004,
                SkinWeight::one(b_calf),
            ),
            (
                0.47,
                0.061 * leg_scale,
                0.064 * leg_scale,
                0.010,
                SkinWeight::two(b_thigh, 0.35, b_calf, 0.65),
            ),
            (
                0.53,
                0.065 * leg_scale,
                0.068 * leg_scale,
                0.008,
                SkinWeight::two(b_thigh, 0.70, b_calf, 0.30),
            ),
            (
                0.70,
                0.077 * leg_scale,
                0.081 * leg_scale,
                0.002,
                SkinWeight::one(b_thigh),
            ),
            (
                0.89,
                0.086 * leg_scale,
                0.092 * leg_scale,
                0.000,
                SkinWeight::two(B_PELVIS, 0.35, b_thigh, 0.65),
            ),
        ];
        let rings: Vec<LoftRing> = slices
            .iter()
            .map(|&(y, rx, rz, dz, sk)| LoftRing {
                center: Vec3::new(lx, y, dz),
                right: Vec3::X,
                forward: Vec3::Z,
                rx,
                rz,
                skin: sk,
                color: [1.0, 1.0, 1.0, 1.0],
                v_coord: y * 2.0,
                profile: fold_profile,
            })
            .collect();
        m.add_loft(&rings, 16, true, true, 1.2);
    }

    // Berretto di lana marina a coste (`SailorWatchCap`) nel panno scuro di lana.
    if matches!(spec.headgear, Headgear::SailorWatchCap) {
        m.add_ellipsoid(
            Vec3::new(0.0, HEAD_CENTER_Y + 0.064, -0.007),
            Vec3::new(0.100, 0.084, 0.118),
            Quat::from_rotation_x(-0.08),
            SkinWeight::one(B_HEAD),
            [1.02, 1.02, 1.04, 1.0],
            16,
            24,
            |mut p| {
                let rib = 1.0 + 0.018 * (p.x * 90.0 + p.z * 90.0).sin();
                let cuff = if p.y < -0.004 && p.y > -0.036 {
                    1.045
                } else {
                    1.0
                };
                p.x *= rib * cuff;
                p.z *= rib * cuff;
                if p.y < -0.034 {
                    p.y = -0.034;
                }
                p
            },
        );
    }

    m
}

/// Buffetteria in vero cuoio pieno fiore (`leather_mat`, `metallic = 0.04`):
/// cintura, linguetta pendente, bandoliera diagonale sul petto, scarselle/borse, bracciali e stivali con guardolo!
fn build_leather_gear_mesh(spec: &CharSpec) -> SkinnedMeshBuf {
    let mut m = SkinnedMeshBuf::default();
    let fem = if spec.female { 1.0f32 } else { 0.0f32 };
    let bw = spec.face.build_width;

    // 1. Cintura in cuoio scolpita in vita (`y = 0.995..1.045`).
    let belt_rx = (0.158 - 0.020 * fem) * bw;
    let belt_rz = 0.123 - 0.010 * fem;
    let belt_rings = [
        LoftRing {
            center: Vec3::new(0.0, 0.996, 0.005),
            right: Vec3::X,
            forward: Vec3::Z,
            rx: belt_rx,
            rz: belt_rz,
            skin: torso_skin_at(1.00),
            color: [0.96, 0.95, 0.94, 1.0],
            v_coord: 0.0,
            profile: plain_profile,
        },
        LoftRing {
            center: Vec3::new(0.0, 1.044, 0.006),
            right: Vec3::X,
            forward: Vec3::Z,
            rx: belt_rx * 0.985,
            rz: belt_rz * 0.985,
            skin: torso_skin_at(1.04),
            color: [1.0, 1.0, 1.0, 1.0],
            v_coord: 0.25,
            profile: plain_profile,
        },
    ];
    m.add_loft(&belt_rings, 22, true, true, 2.2);

    // Linguetta pendente della cintura annodata accanto alla fibbia.
    let strap_tail = [
        LoftRing {
            center: Vec3::new(-0.024, 1.002, belt_rz + 0.008),
            right: Vec3::X,
            forward: Vec3::Z,
            rx: 0.013,
            rz: 0.005,
            skin: torso_skin_at(1.00),
            color: [0.94, 0.92, 0.90, 1.0],
            v_coord: 0.0,
            profile: plain_profile,
        },
        LoftRing {
            center: Vec3::new(-0.030, 0.875, belt_rz + 0.016),
            right: Vec3::X,
            forward: Vec3::Z,
            rx: 0.011,
            rz: 0.004,
            skin: SkinWeight::two(B_PELVIS, 0.7, B_THIGH_R, 0.3),
            color: [0.88, 0.86, 0.84, 1.0],
            v_coord: 0.6,
            profile: plain_profile,
        },
    ];
    m.add_loft(&strap_tail, 8, true, true, 0.4);

    // 2. Bandoliera diagonale a tracolla sul torace e sulla schiena per protagonisti, viandante, arciera e ladro!
    if matches!(
        spec.outfit,
        OutfitStyle::AdventurerBrigandine
            | OutfitStyle::WayfarerCloak
            | OutfitStyle::RangerDoublet
            | OutfitStyle::RogueCowl
    ) {
        let sh_x = (0.118 - 0.012 * fem) * bw;
        let hip_x = -belt_rx * 0.95;
        let cz = 0.138 + 0.011 * fem;
        let bz = -0.130;
        let baldric_pts = [
            Vec3::new(sh_x, 1.452, 0.010),
            Vec3::new(sh_x * 0.45, 1.320, cz),
            Vec3::new(-sh_x * 0.25, 1.165, cz * 0.93),
            Vec3::new(hip_x, 1.022, 0.012),
            Vec3::new(-sh_x * 0.20, 1.175, bz * 0.94),
            Vec3::new(sh_x * 0.48, 1.335, bz),
            Vec3::new(sh_x, 1.452, 0.010),
        ];
        let b_rings: Vec<LoftRing> = baldric_pts
            .iter()
            .enumerate()
            .map(|(i, &c)| LoftRing {
                center: c,
                right: Vec3::new(0.7, 0.7, 0.0).normalize(),
                forward: Vec3::Z,
                rx: 0.018,
                rz: 0.0065,
                skin: torso_skin_at(c.y),
                color: [0.96, 0.94, 0.92, 1.0],
                v_coord: i as f32 * 0.35,
                profile: plain_profile,
            })
            .collect();
        m.add_loft(&b_rings, 8, false, false, 0.6);
    }

    // 3. Scarsella / borsa da viaggio sul fianco sinistro (+ eventuale tasca portapozioni destra per erborista/ladro/viandante).
    m.add_ellipsoid(
        Vec3::new(belt_rx + 0.014, 0.958, 0.024),
        Vec3::new(0.026, 0.050, 0.044),
        Quat::from_rotation_z(-0.14),
        SkinWeight::two(B_PELVIS, 0.6, B_SPINE1, 0.4),
        [0.92, 0.88, 0.84, 1.0],
        10,
        14,
        |mut p| {
            // Patta superiore sovrapposta della scarsella.
            if p.y > 0.010 {
                p.x += 0.003;
            }
            p
        },
    );
    if matches!(
        spec.outfit,
        OutfitStyle::HerbalistShawlGown | OutfitStyle::RogueCowl | OutfitStyle::WayfarerCloak
    ) {
        m.add_ellipsoid(
            Vec3::new(-belt_rx - 0.012, 0.968, 0.032),
            Vec3::new(0.022, 0.042, 0.034),
            Quat::from_rotation_z(0.14),
            SkinWeight::two(B_PELVIS, 0.6, B_SPINE1, 0.4),
            [0.88, 0.84, 0.80, 1.0],
            10,
            12,
            |p| p,
        );
    }

    // 4. Bracciali sagomati in cuoio allacciato sugli avambracci (avventurieri, guardia, arciera, ladro, viandante).
    if matches!(
        spec.outfit,
        OutfitStyle::AdventurerBrigandine
            | OutfitStyle::TownGuardArmor
            | OutfitStyle::RangerDoublet
            | OutfitStyle::RogueCowl
            | OutfitStyle::WayfarerCloak
    ) {
        let arm_scale = (1.0 - 0.11 * fem) * bw;
        for (side, b_larm) in [(1.0f32, B_LARM_L), (-1.0f32, B_LARM_R)] {
            let ax = side * ARM_PIVOT_X;
            let bracer = [
                LoftRing {
                    center: Vec3::new(ax, 1.010, 0.0),
                    right: Vec3::X,
                    forward: Vec3::Z,
                    rx: 0.043 * arm_scale,
                    rz: 0.045 * arm_scale,
                    skin: SkinWeight::one(b_larm),
                    color: [0.94, 0.92, 0.90, 1.0],
                    v_coord: 0.0,
                    profile: plain_profile,
                },
                LoftRing {
                    center: Vec3::new(ax, 1.125, 0.0),
                    right: Vec3::X,
                    forward: Vec3::Z,
                    rx: 0.049 * arm_scale,
                    rz: 0.051 * arm_scale,
                    skin: SkinWeight::one(b_larm),
                    color: [1.0, 0.98, 0.96, 1.0],
                    v_coord: 0.45,
                    profile: plain_profile,
                },
            ];
            m.add_loft(&bracer, 14, true, true, 1.0);
        }
    }

    // 5. Stivali medievali in vero cuoio con risvolto superiore ripiegato, caviglia sagomata e suola appoggiata a `Y = 0.0`!
    let tall_boot = matches!(
        spec.outfit,
        OutfitStyle::AdventurerBrigandine
            | OutfitStyle::RangerDoublet
            | OutfitStyle::TownGuardArmor
            | OutfitStyle::WayfarerCloak
    );
    let top_y = if tall_boot { 0.32 } else { 0.25 };
    for (side, b_calf, b_foot, b_ball) in [
        (1.0f32, B_CALF_L, B_FOOT_L, B_BALL_L),
        (-1.0f32, B_CALF_R, B_FOOT_R, B_BALL_R),
    ] {
        let lx = side * 0.092;
        let bs = 1.0 - 0.06 * fem;
        let shank_rings = [
            LoftRing {
                center: Vec3::new(lx, 0.082, 0.005),
                right: Vec3::X,
                forward: Vec3::Z,
                rx: 0.046 * bs,
                rz: 0.055 * bs,
                skin: SkinWeight::two(b_calf, 0.35, b_foot, 0.65),
                color: [0.92, 0.90, 0.88, 1.0],
                v_coord: 0.0,
                profile: plain_profile,
            },
            LoftRing {
                center: Vec3::new(lx, 0.185, 0.002),
                right: Vec3::X,
                forward: Vec3::Z,
                rx: 0.054 * bs,
                rz: 0.059 * bs,
                skin: SkinWeight::one(b_calf),
                color: [0.98, 0.97, 0.96, 1.0],
                v_coord: 0.4,
                profile: fold_profile,
            },
            LoftRing {
                center: Vec3::new(lx, top_y - 0.032, 0.002),
                right: Vec3::X,
                forward: Vec3::Z,
                rx: 0.061 * bs,
                rz: 0.066 * bs,
                skin: SkinWeight::one(b_calf),
                color: [1.0, 1.0, 1.0, 1.0],
                v_coord: 0.75,
                profile: plain_profile,
            },
            // Risvolto superiore in cuoio dello stivale!
            LoftRing {
                center: Vec3::new(lx, top_y, 0.003),
                right: Vec3::X,
                forward: Vec3::Z,
                rx: 0.066 * bs,
                rz: 0.071 * bs,
                skin: SkinWeight::one(b_calf),
                color: [1.06, 1.04, 1.02, 1.0],
                v_coord: 0.95,
                profile: plain_profile,
            },
        ];
        m.add_loft(&shank_rings, 16, true, true, 1.2);

        let foot_slices = [
            (
                -0.055,
                0.041 * bs,
                0.042,
                0.042,
                SkinWeight::one(b_foot),
                0.88,
            ),
            (
                0.012,
                0.047 * bs,
                0.048,
                0.048,
                SkinWeight::one(b_foot),
                0.96,
            ),
            (
                0.086,
                0.049 * bs,
                0.036,
                0.036,
                SkinWeight::two(b_foot, 0.45, b_ball, 0.55),
                0.98,
            ),
            (
                0.145,
                0.044 * bs,
                0.028,
                0.028,
                SkinWeight::one(b_ball),
                0.95,
            ),
            (
                0.185,
                0.026 * bs,
                0.018,
                0.020,
                SkinWeight::one(b_ball),
                0.90,
            ),
        ];
        let foot_rings: Vec<LoftRing> = foot_slices
            .iter()
            .map(|&(z, rx, ry, yc, sk, sh)| LoftRing {
                center: Vec3::new(lx, yc, z),
                right: Vec3::X,
                forward: Vec3::Y,
                rx,
                rz: ry,
                skin: sk,
                color: [sh, sh * 0.98, sh * 0.96, 1.0],
                v_coord: (z + 0.06) * 3.0,
                profile: |a: f32| {
                    if a.cos() < 0.0 {
                        (1.05, 0.98, 0.0)
                    } else {
                        (1.0, 1.0, 0.0)
                    }
                },
            })
            .collect();
        m.add_loft(&foot_rings, 16, true, true, 1.0);
    }

    // Fascia da lavoro in cuoio annodata sulla fronte (`ArtisanHeadband`) per carpentieri, carbonai e predoni.
    if matches!(spec.headgear, Headgear::ArtisanHeadband) {
        m.add_ellipsoid(
            Vec3::new(0.0, HEAD_CENTER_Y + 0.044, -0.006),
            Vec3::new(0.098, 0.018, 0.118),
            Quat::from_rotation_x(-0.05),
            SkinWeight::one(B_HEAD),
            [1.0, 0.98, 0.95, 1.0],
            10,
            22,
            |p| p,
        );
        // Nodo posteriore in cuoio dietro la nuca.
        m.add_ellipsoid(
            Vec3::new(0.0, HEAD_CENTER_Y + 0.038, -0.124),
            Vec3::new(0.018, 0.016, 0.014),
            Quat::IDENTITY,
            SkinWeight::one(B_HEAD),
            [0.95, 0.93, 0.90, 1.0],
            8,
            10,
            |p| p,
        );
    }

    m
}

/// Minuteria metallica forgiata (fibbie, fermagli, borchie) e armatura completa in vero acciaio brunito (`armor_metal_mat`).
fn build_metal_gear_mesh(spec: &CharSpec) -> SkinnedMeshBuf {
    let mut m = SkinnedMeshBuf::default();
    let fem = if spec.female { 1.0f32 } else { 0.0f32 };
    let bw = spec.face.build_width;
    let belt_rz = 0.123 - 0.010 * fem;

    // 1. Fibbia metallica forgiata 3D sulla cintura di ogni personaggio.
    m.add_ellipsoid(
        Vec3::new(0.0, 1.020, belt_rz + 0.009),
        Vec3::new(0.024, 0.027, 0.008),
        Quat::IDENTITY,
        torso_skin_at(1.02),
        [1.0, 1.0, 1.0, 1.0],
        8,
        12,
        |mut p| {
            let hole = (-((p.x / 0.011).powi(2)) - ((p.y / 0.013).powi(2))).exp();
            p.z -= hole * 0.006;
            p
        },
    );

    // 2. Fermaglio anulare sul petto per il mantello del viandante, lo scialle dell'erborista o la bandoliera degli avventurieri.
    if matches!(
        spec.outfit,
        OutfitStyle::WayfarerCloak
            | OutfitStyle::HerbalistShawlGown
            | OutfitStyle::AdventurerBrigandine
            | OutfitStyle::RangerDoublet
    ) {
        let brooch_pos = if matches!(
            spec.outfit,
            OutfitStyle::AdventurerBrigandine | OutfitStyle::RangerDoublet
        ) {
            Vec3::new(0.036 * bw, 1.285, 0.140 + 0.010 * fem)
        } else {
            Vec3::new(0.0, 1.438, 0.108)
        };
        m.add_ellipsoid(
            brooch_pos,
            Vec3::new(0.020, 0.020, 0.007),
            Quat::from_rotation_x(-0.18),
            SkinWeight::one(B_SPINE3),
            [1.05, 1.02, 0.98, 1.0],
            8,
            12,
            |mut p| {
                let hole = (-((p.x / 0.009).powi(2)) - ((p.y / 0.009).powi(2))).exp();
                p.z -= hole * 0.005;
                p
            },
        );
    }

    // 3. Armatura completa in acciaio forgiato della guardia cittadina (elmo a cappello d'arme,
    // pettorale costolato, spallacci articolati e scarselle cosciali rivettate!).
    if matches!(spec.outfit, OutfitStyle::TownGuardArmor) {
        for (side, b_uarm) in [(1.0f32, B_UARM_L), (-1.0f32, B_UARM_R)] {
            m.add_ellipsoid(
                Vec3::new(side * (ARM_PIVOT_X + 0.016), 1.455, 0.0),
                Vec3::new(0.074, 0.058, 0.076),
                Quat::from_rotation_z(-side * 0.30),
                SkinWeight::two(B_SPINE3, 0.4, b_uarm, 0.6),
                [1.0, 1.0, 1.02, 1.0],
                12,
                16,
                |mut p| {
                    if p.y < 0.0 {
                        p.y *= 0.35;
                    }
                    p
                },
            );
            // Scarselle d'acciaio (tassets) a protezione dell'anca/coscia sotto la corazza.
            m.add_ellipsoid(
                Vec3::new(side * 0.105, 0.945, 0.118),
                Vec3::new(0.058, 0.074, 0.016),
                Quat::from_rotation_x(-0.14) * Quat::from_rotation_y(side * 0.22),
                SkinWeight::two(
                    B_PELVIS,
                    0.55,
                    if side > 0.0 { B_THIGH_L } else { B_THIGH_R },
                    0.45,
                ),
                [0.95, 0.96, 0.98, 1.0],
                8,
                12,
                |p| p,
            );
        }

        // Elmo a cappello d'arme ("kettle-helm") per le guardie con elmo (il Capitano è a capo scoperto!).
        if spec.has_steel_helm() {
            m.add_ellipsoid(
                Vec3::new(0.0, HEAD_CENTER_Y + 0.064, -0.005),
                Vec3::new(0.104, 0.092, 0.122),
                Quat::from_rotation_x(-0.08),
                SkinWeight::one(B_HEAD),
                [1.0, 1.0, 1.02, 1.0],
                18,
                24,
                |mut p| {
                    let crest = (-((p.x / 0.013).powi(2))).exp() * (p.y / 0.092).max(0.0);
                    p.y += crest * 0.013;
                    if p.y < -0.016 {
                        let brim = ((-p.y - 0.016) / 0.058).clamp(0.0, 1.0);
                        p.x *= 1.0 + brim * 0.26;
                        p.z *= 1.0 + brim * 0.22;
                        p.y = -0.028;
                    }
                    p
                },
            );
        }

        let cuirass_profile: fn(f32) -> (f32, f32, f32) = |a: f32| {
            let keel = a.cos().max(0.0).powi(6) * 0.06;
            let wave = 1.0 + 0.032 * (a * 7.0).sin() + 0.018 * (a * 11.0 + 0.8).cos();
            (wave, wave + keel, 0.0)
        };
        let cuirass = [
            LoftRing {
                center: Vec3::new(0.0, 1.065, 0.006),
                right: Vec3::X,
                forward: Vec3::Z,
                rx: 0.166 * bw,
                rz: 0.132,
                skin: torso_skin_at(1.07),
                color: [0.94, 0.95, 0.98, 1.0],
                v_coord: 0.0,
                profile: cuirass_profile,
            },
            LoftRing {
                center: Vec3::new(0.0, 1.280, 0.014),
                right: Vec3::X,
                forward: Vec3::Z,
                rx: 0.196 * bw,
                rz: 0.156,
                skin: torso_skin_at(1.28),
                color: [1.0, 1.0, 1.03, 1.0],
                v_coord: 0.5,
                profile: cuirass_profile,
            },
            LoftRing {
                center: Vec3::new(0.0, 1.425, 0.007),
                right: Vec3::X,
                forward: Vec3::Z,
                rx: 0.172 * bw,
                rz: 0.128,
                skin: torso_skin_at(1.43),
                color: [0.96, 0.97, 1.0, 1.0],
                v_coord: 1.0,
                profile: collar_v_profile,
            },
        ];
        m.add_loft(&cuirass, 26, true, true, 1.8);
    }

    m
}

// ---------------------------------------------------------------------------------------------
// Texture PBR 1024×1024 ad alta definizione per iride/sclera 4-colori, stoffa, cuoio, capelli e pelle
// ---------------------------------------------------------------------------------------------

#[inline]
fn smoothstep_f(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[inline]
fn tex_hash(ix: i32, iy: i32, period: i32, seed: u32) -> f32 {
    let wx = ix.rem_euclid(period) as u32;
    let wy = iy.rem_euclid(period) as u32;
    let mut x = wx
        .wrapping_mul(374_761_393)
        .wrapping_add(wy.wrapping_mul(668_265_263))
        .wrapping_add(seed.wrapping_mul(2_246_822_519));
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^= x >> 16;
    (x & 0x00ff_ffff) as f32 / 16_777_215.0
}

fn tex_noise(u: f32, v: f32, px: i32, py: i32, seed: u32) -> f32 {
    let x = u * px as f32;
    let y = v * py as f32;
    let x0 = x.floor() as i32;
    let y0 = y.floor() as i32;
    let fx = x - x0 as f32;
    let fy = y - y0 as f32;
    let ux = fx * fx * (3.0 - 2.0 * fx);
    let uy = fy * fy * (3.0 - 2.0 * fy);
    let c00 = tex_hash(x0, y0, px.max(py), seed);
    let c10 = tex_hash(x0 + 1, y0, px.max(py), seed);
    let c01 = tex_hash(x0, y0 + 1, px.max(py), seed);
    let c11 = tex_hash(x0 + 1, y0 + 1, px.max(py), seed);
    let nx0 = c00 + (c10 - c00) * ux;
    let nx1 = c01 + (c11 - c01) * ux;
    nx0 + (nx1 - nx0) * uy
}

fn generate_character_textures(tex_dir: &Path) -> Result<(), String> {
    fs::create_dir_all(tex_dir).map_err(|e| e.to_string())?;
    const SZ: usize = 1024;
    const HALF: usize = SZ / 2;

    // 1. Atlante oculare 1024×1024 a 4 quadranti (`eye_iris.png`) con proiezione sferica 3D esatta:
    //    iride perfettamente circolare sul bulbo 3D (`r_3d = 0.475`, 11.8 mm su globo da 24.8 mm)
    //    circondata da sclera bianco-avorio nitida e visibile ai lati!
    //    Q0: Verde-nocciola (`giocatrice`, `arciera`)
    //    Q1: Ambra-miele (`civile-f-rosa`, `civile-m-ocra`, `civile-m-rosso`)
    //    Q2: Azzurro-acciaio (`giocatore`, `viandante`, `guardia`)
    //    Q3: Castano profondo (`civile-f-viola`, `prete`, `ladro`, `civile-m-verde`)
    let palettes: [(Vec3, Vec3, Vec3); 4] = [
        (
            Vec3::new(0.46, 0.34, 0.16),
            Vec3::new(0.18, 0.36, 0.24),
            Vec3::new(0.22, 0.16, 0.06),
        ),
        (
            Vec3::new(0.56, 0.35, 0.14),
            Vec3::new(0.32, 0.20, 0.10),
            Vec3::new(0.20, 0.12, 0.04),
        ),
        (
            Vec3::new(0.36, 0.44, 0.48),
            Vec3::new(0.18, 0.30, 0.44),
            Vec3::new(0.14, 0.16, 0.18),
        ),
        (
            Vec3::new(0.34, 0.20, 0.11),
            Vec3::new(0.20, 0.12, 0.07),
            Vec3::new(0.14, 0.08, 0.03),
        ),
    ];

    let mut eye = RgbaImage::new(SZ as u32, SZ as u32);
    for y in 0..SZ {
        let qy = y / HALF;
        let lv = ((y % HALF) as f32 + 0.5) / HALF as f32; // 0 = top (+Y), 1 = bottom (-Y)
        let phi = (0.5 - lv) * PI;
        let (sp, cp) = phi.sin_cos();
        for x in 0..SZ {
            let qx = x / HALF;
            let q_idx = qy * 2 + qx;
            let (inner_c, outer_c, crypt_c) = palettes[q_idx];
            let lu = ((x % HALF) as f32 + 0.5) / HALF as f32;
            let d_theta = (lu - 0.5) * TAU;
            // Punto 3D esatto sulla sfera unitaria dell'occhio orientata verso `+Z`!
            let sx = d_theta.sin() * cp;
            let sy = sp;
            let sz = d_theta.cos() * cp;
            let r_3d = if sz > 0.0 {
                (sx * sx + sy * sy).sqrt()
            } else {
                1.0 + (-sz) * 0.5
            };
            let ang = sy.atan2(sx);
            // Ombra soffusa della palpebra superiore sulla parte alta della cornea/sclera.
            let lid_ao = 1.0 - smoothstep_f(0.10, 0.46, sy) * 0.22;

            let col = if r_3d < 0.210 {
                // Pupilla nera profonda con micro-sfumatura pigmentata sul margine pupillare.
                let edge = smoothstep_f(0.182, 0.210, r_3d);
                Vec3::new(0.012, 0.012, 0.018).lerp(crypt_c * 0.48, edge)
            } else if r_3d < 0.562 {
                // Iride fotografica multistrato: cripte del Fuchs vicino al collaretto, fibre stromali
                // radiali intrecciate, solchi concentrici di contrazione e anello limbico morbido.
                let t = (r_3d - 0.210) / (0.562 - 0.210);
                let wobble = (ang * 11.0).sin() * 0.025 + (ang * 19.0 + 0.7).cos() * 0.018;
                let collar_pos = 0.33 + wobble;
                let f1 = (ang * 42.0 + (r_3d * 28.0).sin() * 0.42).sin() * 0.5 + 0.5;
                let f2 = (ang * 88.0 - (r_3d * 36.0).cos() * 0.32).cos() * 0.5 + 0.5;
                let f3 = (ang * 154.0 + r_3d * 14.0).sin() * 0.5 + 0.5;
                let fibers = f1 * 0.46 + f2 * 0.34 + f3 * 0.20;
                // Cripte romboidali scure attorno alla zona pupillare/collaretto.
                let crypt_wave = ((ang * 17.0 + r_3d * 22.0).sin()
                    * (ang * 23.0 - r_3d * 19.0).cos())
                .max(0.0)
                .powi(2);
                let crypt_mask = crypt_wave * (-(((t - collar_pos) / 0.18).powi(2))).exp();
                let collarette = (-(((t - collar_pos) / 0.075).powi(2))).exp();
                let furrows =
                    1.0 - ((t * 19.0).sin().abs().powf(8.0)) * smoothstep_f(0.45, 0.90, t) * 0.12;
                let limbal = 1.0 - smoothstep_f(0.70, 1.0, t) * 0.82;
                let caustic = smoothstep_f(0.0, 0.40, -sy) * 0.18;
                let base_iris = inner_c.lerp(outer_c, smoothstep_f(0.18, 0.92, t));
                ((base_iris * (0.68 + 0.52 * fibers + caustic) + inner_c * collarette * 0.34)
                    .lerp(crypt_c * 0.55, crypt_mask * 0.58))
                    * furrows
                    * limbal
                    * lid_ao
            } else {
                // Sclera umana caldo-avorio con micro-capillari periferici sottili e caruncola morbida.
                let limbus_soft = smoothstep_f(0.562, 0.596, r_3d);
                let edge = ((r_3d - 0.562) / 0.46).clamp(0.0, 1.0);
                let v1 = ((ang * 21.0 + (r_3d * 24.0).sin() * 1.4).sin().abs()).powf(18.0);
                let v2 = ((ang * 37.0 - (r_3d * 19.0).cos() * 1.1).cos().abs()).powf(22.0);
                let vein = (v1 * 0.65 + v2 * 0.35) * edge.powf(1.2) * 0.18;
                let sclera = Vec3::new(0.95, 0.93, 0.90)
                    .lerp(Vec3::new(0.86, 0.78, 0.76), edge * 0.50)
                    .lerp(Vec3::new(0.78, 0.42, 0.40), vein);
                (outer_c * 0.18).lerp(sclera, limbus_soft) * lid_ao
            };
            eye.put_pixel(
                x as u32,
                y as u32,
                Rgba([
                    (col.x.clamp(0.0, 1.0) * 255.0) as u8,
                    (col.y.clamp(0.0, 1.0) * 255.0) as u8,
                    (col.z.clamp(0.0, 1.0) * 255.0) as u8,
                    255,
                ]),
            );
        }
    }
    eye.save(tex_dir.join("eye_iris.png"))
        .map_err(|e| e.to_string())?;

    // 2. Micro-trama tessile storica in lana/lino (`cloth_weave.png` + `cloth_weave_nor.png`, 1024×1024):
    //    armatura saia/spina con torsione a 2 capi dei singoli filati, fiammature e morbida peluria.
    let mut cloth = RgbaImage::new(SZ as u32, SZ as u32);
    let mut cloth_nor = RgbaImage::new(SZ as u32, SZ as u32);
    let mut h_grid = vec![0.0f32; SZ * SZ];
    for y in 0..SZ {
        let v = y as f32 / SZ as f32;
        for x in 0..SZ {
            let u = x as f32 / SZ as f32;
            let wu = (u * 192.0 * TAU).cos() * 0.5 + 0.5;
            let wv = (v * 192.0 * TAU).cos() * 0.5 + 0.5;
            let ply_twist = ((u * 576.0 + v * 576.0) * TAU).sin() * 0.08;
            let twill = ((x / 2 + y / 2) % 4) < 2;
            let th = if twill {
                (wu * 0.74 + wv * 0.26) + ply_twist * wu
            } else {
                (wv * 0.74 + wu * 0.26) - ply_twist * wv
            };
            let slub_x = tex_noise(u, v, 14, 180, 701) - 0.5;
            let slub_y = tex_noise(u, v, 180, 14, 733) - 0.5;
            let drape = (tex_noise(u, v, 7, 7, 761) - 0.5) * 0.15;
            let micro_crease =
                (1.0 - (tex_noise(u + 0.23, v + 0.41, 22, 22, 773) * 2.0 - 1.0).abs()).powi(3)
                    * 0.10;
            let fuzz = (tex_noise(u, v, 320, 320, 787) - 0.5) * 0.09;
            let h = th * 0.52 + (slub_x + slub_y) * 0.20 + drape - micro_crease + fuzz;
            h_grid[y * SZ + x] = h;
            let shade = (0.84 + 0.17 * th + (slub_x + slub_y) * 0.09 + drape * 0.72
                - micro_crease * 0.45
                + fuzz * 0.5)
                .clamp(0.68, 1.0);
            let b = (shade * 255.0) as u8;
            cloth.put_pixel(
                x as u32,
                y as u32,
                Rgba([b, b, (b as f32 * 0.985) as u8, 255]),
            );
        }
    }
    write_normal_from_heights(&h_grid, SZ, 3.6, &mut cloth_nor);
    cloth
        .save(tex_dir.join("cloth_weave.png"))
        .map_err(|e| e.to_string())?;
    cloth_nor
        .save(tex_dir.join("cloth_weave_nor.png"))
        .map_err(|e| e.to_string())?;

    // 3. Fibre cheratiniche anisotrope multi-scala dei capelli (`hair_strands.png` + `hair_strands_nor.png`, 1024×1024).
    let mut hair = RgbaImage::new(SZ as u32, SZ as u32);
    let mut hair_nor = RgbaImage::new(SZ as u32, SZ as u32);
    for y in 0..SZ {
        let v = y as f32 / SZ as f32;
        for x in 0..SZ {
            let u = x as f32 / SZ as f32;
            let wave = (v * 2.0 * TAU).sin() * 0.015 + (v * 5.0 * TAU).cos() * 0.004;
            let clump = tex_noise(u + wave, v, 28, 4, 811);
            let mid_strand = tex_noise(u + wave * 0.75, v, 128, 8, 829);
            let fine_hair = tex_noise(u + wave * 0.45, v, 448, 16, 853);
            let micro_cuticle = ((u + wave * 0.3) * 512.0 * TAU).sin() * 0.5 + 0.5;
            let h = clump * 0.30 + mid_strand * 0.36 + fine_hair * 0.24 + micro_cuticle * 0.10;
            h_grid[y * SZ + x] = h;
            let root_tip = 0.84 + 0.18 * (v * PI).sin();
            let b = (((0.70 + 0.38 * h) * root_tip).clamp(0.0, 1.0) * 255.0) as u8;
            hair.put_pixel(x as u32, y as u32, Rgba([b, b, b, 255]));
        }
    }
    write_normal_from_heights(&h_grid, SZ, 3.6, &mut hair_nor);
    hair.save(tex_dir.join("hair_strands.png"))
        .map_err(|e| e.to_string())?;
    hair_nor
        .save(tex_dir.join("hair_strands_nor.png"))
        .map_err(|e| e.to_string())?;

    // 4. Cuoio conciato al vegetale pieno fiore (`leather_grain.png` + `leather_grain_nor.png`, 1024×1024):
    //    reticolo di grinze dermiche incrociate, micro-pori follicolari e patina cerata "pull-up".
    let mut leather_alb = RgbaImage::new(SZ as u32, SZ as u32);
    let mut leather_nor = RgbaImage::new(SZ as u32, SZ as u32);
    for y in 0..SZ {
        let v = y as f32 / SZ as f32;
        for x in 0..SZ {
            let u = x as f32 / SZ as f32;
            let wu = u + (tex_noise(u, v, 16, 16, 901) - 0.5) * 0.025;
            let wv = v + (tex_noise(u, v, 16, 16, 905) - 0.5) * 0.025;
            let pullup = tex_noise(u, v, 10, 10, 907);
            let crinkle_a = (1.0 - (tex_noise(wu, wv, 56, 56, 919) * 2.0 - 1.0).abs()).powi(2);
            let crinkle_b =
                (1.0 - (tex_noise(wu + 0.17, wv + 0.31, 112, 112, 937) * 2.0 - 1.0).abs()).powi(2);
            let follicle_raw = tex_noise(u, v, 288, 288, 953);
            let follicle_pit = smoothstep_f(0.80, 0.96, follicle_raw) * 0.35;
            let h = (1.0 - crinkle_a * 0.42 - crinkle_b * 0.28) * 0.76 + follicle_raw * 0.16
                - follicle_pit;
            h_grid[y * SZ + x] = h;
            let tone = (0.82 + 0.20 * pullup) * (0.85 + 0.18 * h);
            let r = (tone * 1.025).clamp(0.0, 1.0);
            let g = (tone * 0.990).clamp(0.0, 1.0);
            let b = (tone * 0.950).clamp(0.0, 1.0);
            leather_alb.put_pixel(
                x as u32,
                y as u32,
                Rgba([(r * 255.0) as u8, (g * 255.0) as u8, (b * 255.0) as u8, 255]),
            );
        }
    }
    write_normal_from_heights(&h_grid, SZ, 3.0, &mut leather_nor);
    leather_alb
        .save(tex_dir.join("leather_grain.png"))
        .map_err(|e| e.to_string())?;
    leather_nor
        .save(tex_dir.join("leather_grain_nor.png"))
        .map_err(|e| e.to_string())?;

    // 5. Micro-rilievo dermatoglifico umano autentico (`skin_pore.png` + `skin_pore_nor.png`, 1024×1024):
    //    micro-solchi cutanei triangolari incrociati (linee di Langer), pori follicolari e sottile
    //    variazione cromofora emoglobina/melanina che elimina ogni effetto plastica/cera!
    let mut skin_alb = RgbaImage::new(SZ as u32, SZ as u32);
    let mut skin_nor = RgbaImage::new(SZ as u32, SZ as u32);
    for y in 0..SZ {
        let v = y as f32 / SZ as u32 as f32;
        for x in 0..SZ {
            let u = x as f32 / SZ as u32 as f32;
            let wx = (tex_noise(u, v, 32, 32, 1009) - 0.5) * 0.014;
            let wy = (tex_noise(u, v, 32, 32, 1011) - 0.5) * 0.014;
            // Reticolo di micro-solchi epidermici a 3 orientamenti + pori follicolari puntiformi.
            let sulci_a =
                (1.0 - (tex_noise(u + wx, v + wy, 192, 192, 1013) * 2.0 - 1.0).abs()).powi(3);
            let sulci_b = (1.0
                - (tex_noise(
                    u * 0.8 + v * 0.6 + wx,
                    v * 0.8 - u * 0.6 + wy,
                    224,
                    224,
                    1021,
                ) * 2.0
                    - 1.0)
                    .abs())
            .powi(3);
            let micro = tex_noise(u, v, 384, 384, 1031);
            let pore_pit = smoothstep_f(0.83, 0.97, tex_noise(u + wx, v + wy, 256, 256, 1039));
            let melanin = tex_noise(u, v, 20, 20, 1049);
            let freckle_hint = smoothstep_f(0.76, 0.95, tex_noise(u, v, 72, 72, 1061));
            let vascular = tex_noise(u + 0.3, v + 0.2, 28, 28, 1069);

            let skin_h =
                1.0 - sulci_a * 0.24 - sulci_b * 0.18 - pore_pit * 0.42 + (micro - 0.5) * 0.16;
            h_grid[y * SZ + x] = skin_h;

            let pore_ao = 1.0 - pore_pit * 0.045 - (sulci_a + sulci_b) * 0.012;
            let r = (0.972 + 0.030 * vascular - 0.018 * freckle_hint) * pore_ao;
            let g = (0.964 + 0.024 * melanin - 0.026 * freckle_hint) * pore_ao;
            let b = (0.958 + 0.026 * melanin - 0.030 * freckle_hint) * pore_ao;
            skin_alb.put_pixel(
                x as u32,
                y as u32,
                Rgba([
                    (r.clamp(0.0, 1.0) * 255.0) as u8,
                    (g.clamp(0.0, 1.0) * 255.0) as u8,
                    (b.clamp(0.0, 1.0) * 255.0) as u8,
                    255,
                ]),
            );
        }
    }
    write_normal_from_heights(&h_grid, SZ, 1.55, &mut skin_nor);
    skin_alb
        .save(tex_dir.join("skin_pore.png"))
        .map_err(|e| e.to_string())?;
    skin_nor
        .save(tex_dir.join("skin_pore_nor.png"))
        .map_err(|e| e.to_string())?;

    Ok(())
}

fn write_normal_from_heights(h: &[f32], n: usize, strength: f32, out: &mut RgbaImage) {
    for y in 0..n {
        let ym = (y + n - 1) % n;
        let yp = (y + 1) % n;
        for x in 0..n {
            let xm = (x + n - 1) % n;
            let xp = (x + 1) % n;
            let dx = (h[y * n + xp] - h[y * n + xm]) * strength;
            let dy = (h[yp * n + x] - h[ym * n + x]) * strength;
            let v = Vec3::new(-dx, dy, 1.0).normalize();
            out.put_pixel(
                x as u32,
                y as u32,
                Rgba([
                    ((v.x * 0.5 + 0.5) * 255.0) as u8,
                    ((v.y * 0.5 + 0.5) * 255.0) as u8,
                    ((v.z * 0.5 + 0.5) * 255.0) as u8,
                    255,
                ]),
            );
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Scrittura binaria glTF 2.0 per ciascun personaggio
// ---------------------------------------------------------------------------------------------

struct BinBuilder {
    bytes: Vec<u8>,
    views: Vec<Value>,
    accessors: Vec<Value>,
}

impl BinBuilder {
    fn new() -> Self {
        Self {
            bytes: Vec::new(),
            views: Vec::new(),
            accessors: Vec::new(),
        }
    }

    fn pad4(&mut self) {
        while !self.bytes.len().is_multiple_of(4) {
            self.bytes.push(0);
        }
    }

    fn push_raw_view(&mut self, data: &[u8], target: Option<u32>) -> usize {
        self.pad4();
        let offset = self.bytes.len();
        self.bytes.extend_from_slice(data);
        let idx = self.views.len();
        let mut v = json!({
            "buffer": 0,
            "byteOffset": offset,
            "byteLength": data.len(),
        });
        if let Some(t) = target {
            v["target"] = json!(t);
        }
        self.views.push(v);
        idx
    }

    fn push_f32_scalar(&mut self, vals: &[f32]) -> usize {
        let mut raw = Vec::with_capacity(vals.len() * 4);
        let (mut lo, mut hi) = (f32::INFINITY, f32::NEG_INFINITY);
        for &x in vals {
            lo = lo.min(x);
            hi = hi.max(x);
            raw.extend_from_slice(&x.to_le_bytes());
        }
        let bv = self.push_raw_view(&raw, None);
        let acc = self.accessors.len();
        self.accessors.push(json!({
            "bufferView": bv,
            "componentType": 5126,
            "count": vals.len(),
            "type": "SCALAR",
            "min": [lo],
            "max": [hi],
        }));
        acc
    }

    fn push_vec3(&mut self, vals: &[[f32; 3]], target: Option<u32>, with_bounds: bool) -> usize {
        let mut raw = Vec::with_capacity(vals.len() * 12);
        let mut lo = Vec3::INFINITY;
        let mut hi = Vec3::NEG_INFINITY;
        for v in vals {
            let p = Vec3::from_array(*v);
            lo = lo.min(p);
            hi = hi.max(p);
            for c in v {
                raw.extend_from_slice(&c.to_le_bytes());
            }
        }
        let bv = self.push_raw_view(&raw, target);
        let acc = self.accessors.len();
        let mut obj = json!({
            "bufferView": bv,
            "componentType": 5126,
            "count": vals.len(),
            "type": "VEC3",
        });
        if with_bounds && !vals.is_empty() {
            obj["min"] = json!([lo.x, lo.y, lo.z]);
            obj["max"] = json!([hi.x, hi.y, hi.z]);
        }
        self.accessors.push(obj);
        acc
    }

    fn push_vec2(&mut self, vals: &[[f32; 2]], target: Option<u32>) -> usize {
        let mut raw = Vec::with_capacity(vals.len() * 8);
        for v in vals {
            for c in v {
                raw.extend_from_slice(&c.to_le_bytes());
            }
        }
        let bv = self.push_raw_view(&raw, target);
        let acc = self.accessors.len();
        self.accessors.push(json!({
            "bufferView": bv,
            "componentType": 5126,
            "count": vals.len(),
            "type": "VEC2",
        }));
        acc
    }

    fn push_vec4(&mut self, vals: &[[f32; 4]], target: Option<u32>) -> usize {
        let mut raw = Vec::with_capacity(vals.len() * 16);
        for v in vals {
            for c in v {
                raw.extend_from_slice(&c.to_le_bytes());
            }
        }
        let bv = self.push_raw_view(&raw, target);
        let acc = self.accessors.len();
        self.accessors.push(json!({
            "bufferView": bv,
            "componentType": 5126,
            "count": vals.len(),
            "type": "VEC4",
        }));
        acc
    }

    fn push_joints_u16(&mut self, vals: &[[u16; 4]]) -> usize {
        let mut raw = Vec::with_capacity(vals.len() * 8);
        for v in vals {
            for c in v {
                raw.extend_from_slice(&c.to_le_bytes());
            }
        }
        let bv = self.push_raw_view(&raw, Some(34962));
        let acc = self.accessors.len();
        self.accessors.push(json!({
            "bufferView": bv,
            "componentType": 5123,
            "count": vals.len(),
            "type": "VEC4",
        }));
        acc
    }

    fn push_indices_u32(&mut self, vals: &[u32]) -> usize {
        let mut raw = Vec::with_capacity(vals.len() * 4);
        for &i in vals {
            raw.extend_from_slice(&i.to_le_bytes());
        }
        let bv = self.push_raw_view(&raw, Some(34963));
        let acc = self.accessors.len();
        self.accessors.push(json!({
            "bufferView": bv,
            "componentType": 5125,
            "count": vals.len(),
            "type": "SCALAR",
        }));
        acc
    }

    fn push_mat4(&mut self, mats: &[Mat4]) -> usize {
        let mut raw = Vec::with_capacity(mats.len() * 64);
        for m in mats {
            for c in m.to_cols_array() {
                raw.extend_from_slice(&c.to_le_bytes());
            }
        }
        let bv = self.push_raw_view(&raw, None);
        let acc = self.accessors.len();
        self.accessors.push(json!({
            "bufferView": bv,
            "componentType": 5126,
            "count": mats.len(),
            "type": "MAT4",
        }));
        acc
    }

    fn push_mesh(&mut self, m: &SkinnedMeshBuf, mat_idx: usize) -> Value {
        let pos_acc = self.push_vec3(&m.pos, Some(34962), true);
        let nor_acc = self.push_vec3(&m.nor, Some(34962), false);
        let uv_acc = self.push_vec2(&m.uv, Some(34962));
        let col_acc = self.push_vec4(&m.col, Some(34962));
        let jnt_acc = self.push_joints_u16(&m.joints);
        let wgt_acc = self.push_vec4(&m.weights, Some(34962));
        let idx_acc = self.push_indices_u32(&m.idx);
        json!({
            "primitives": [{
                "attributes": {
                    "POSITION": pos_acc,
                    "NORMAL": nor_acc,
                    "TEXCOORD_0": uv_acc,
                    "COLOR_0": col_acc,
                    "JOINTS_0": jnt_acc,
                    "WEIGHTS_0": wgt_acc,
                },
                "indices": idx_acc,
                "material": mat_idx,
                "mode": 4
            }]
        })
    }
}

fn export_character(out_dir: &Path, spec: &CharSpec) -> Result<(), String> {
    let skeleton = build_skeleton();
    let bind_world = compute_bind_matrices(&skeleton);
    let ibms: Vec<Mat4> = bind_world.iter().map(|m| m.inverse()).collect();

    let mut bin = BinBuilder::new();
    let ibm_acc = bin.push_mat4(&ibms);

    // 9 materiali calibrati per i ShadingDomain PBR di OneEngine:
    // 0: skin_mat (ShadingDomain::Skin -> doppio lobo speculare + SSS + micro-pori)
    // 1: eye_mat (ShadingDomain::Eye -> clearcoat corneale + atlante 4 iridi)
    // 2: hair_mat (ShadingDomain::Hair -> doppia banda anisotropa Kajiya-Kay)
    // 3: cloth_tunic_mat (ShadingDomain::Cloth -> Charlie sheen, tunica/farsetto/veste)
    // 4: cloth_linen_mat (ShadingDomain::Cloth -> Charlie sheen, camicia interna in lino/gambeson)
    // 5: cloth_accent_mat (ShadingDomain::Cloth -> Charlie sheen, mantello/scialle/grembiule/cappuccio/stola)
    // 6: cloth_trousers_mat (ShadingDomain::Cloth -> Charlie sheen, brache/pantaloni)
    // 7: leather_mat (ShadingDomain::Standard -> vero cuoio pieno fiore, non metallico!)
    // 8: armor_metal_mat (ShadingDomain::Standard -> acciaio/bronzo forgiato per fibbie, fermagli ed elmo/corazza)
    let parts: [(&str, SkinnedMeshBuf, usize); 10] = [
        ("part_Head", build_head_mesh(spec), 0),
        ("part_Eyes", build_eyes_mesh(spec), 1),
        ("part_Eyebrows", build_eyebrows_mesh(spec), 2),
        ("part_Hair", build_hair_mesh(spec), 2),
        ("body_skin", build_body_skin_mesh(spec), 0),
        ("garment_linen", build_linen_mesh(spec), 4),
        ("garment_tunic", build_tunic_mesh(spec), 3),
        ("garment_accent", build_accent_cloth_mesh(spec), 5),
        ("garment_trousers", build_trousers_mesh(spec), 6),
        ("gear_leather", build_leather_gear_mesh(spec), 7),
    ];
    let metal_buf = build_metal_gear_mesh(spec);

    let mut gltf_meshes = Vec::new();
    let mut part_mesh_indices = Vec::new();
    for (part_name, buf, mat_idx) in &parts {
        if buf.idx.is_empty() {
            continue;
        }
        let m_idx = gltf_meshes.len();
        let mut m_val = bin.push_mesh(buf, *mat_idx);
        m_val["name"] = json!(part_name);
        gltf_meshes.push(m_val);
        part_mesh_indices.push((*part_name, m_idx));
    }
    if !metal_buf.idx.is_empty() {
        let m_idx = gltf_meshes.len();
        let mut m_val = bin.push_mesh(&metal_buf, 8);
        m_val["name"] = json!("gear_metal");
        gltf_meshes.push(m_val);
        part_mesh_indices.push(("gear_metal", m_idx));
    }

    let joint_offset = 1usize;
    let mut child_lists: Vec<Vec<usize>> = vec![Vec::new(); skeleton.len()];
    for (i, j) in skeleton.iter().enumerate() {
        if let Some(p) = j.parent {
            child_lists[p].push(joint_offset + i);
        }
    }

    let mut armature_children = vec![joint_offset];
    let first_mesh_node = joint_offset + skeleton.len();
    for k in 0..part_mesh_indices.len() {
        armature_children.push(first_mesh_node + k);
    }

    let mut nodes = Vec::new();
    nodes.push(json!({
        "name": "Armature",
        "children": armature_children,
    }));

    for (i, j) in skeleton.iter().enumerate() {
        let mut n = json!({
            "name": j.name,
            "translation": [j.translation.x, j.translation.y, j.translation.z],
            "rotation": [j.rotation.x, j.rotation.y, j.rotation.z, j.rotation.w],
        });
        if !child_lists[i].is_empty() {
            n["children"] = json!(child_lists[i]);
        }
        nodes.push(n);
    }

    for &(part_name, m_idx) in &part_mesh_indices {
        nodes.push(json!({
            "name": part_name,
            "mesh": m_idx,
            "skin": 0,
        }));
    }

    let joint_node_ids: Vec<usize> = (0..skeleton.len()).map(|i| joint_offset + i).collect();
    let bin_filename = format!("{}.bin", spec.name);
    bin.pad4();

    let images = json!([
        { "uri": "textures/eye_iris.png" },
        { "uri": "textures/cloth_weave.png" },
        { "uri": "textures/cloth_weave_nor.png" },
        { "uri": "textures/hair_strands.png" },
        { "uri": "textures/hair_strands_nor.png" },
        { "uri": "textures/leather_grain.png" },
        { "uri": "textures/leather_grain_nor.png" },
        { "uri": "textures/skin_pore.png" },
        { "uri": "textures/skin_pore_nor.png" }
    ]);
    let textures = json!([
        { "source": 0 },
        { "source": 1 },
        { "source": 2 },
        { "source": 3 },
        { "source": 4 },
        { "source": 5 },
        { "source": 6 },
        { "source": 7 },
        { "source": 8 }
    ]);

    let s = spec.skin_rgb;
    let h = spec.hair_rgb;
    let t1 = spec.tunic_rgb;
    let ln = spec.linen_rgb;
    let ac = spec.accent_rgb;
    let tr = spec.trousers_rgb;
    let lt = spec.leather_rgb;
    let mt = spec.metal_rgb;

    let materials = json!([
        {
            "name": "skin_mat",
            "pbrMetallicRoughness": {
                "baseColorFactor": [s[0], s[1], s[2], 1.0],
                "baseColorTexture": { "index": 7 },
                "metallicFactor": 0.0,
                "roughnessFactor": 0.46
            },
            "normalTexture": { "index": 8 }
        },
        {
            "name": "eye_mat",
            "pbrMetallicRoughness": {
                "baseColorFactor": [1.0, 1.0, 1.0, 1.0],
                "baseColorTexture": { "index": 0 },
                "metallicFactor": 0.0,
                "roughnessFactor": 0.06
            }
        },
        {
            "name": "hair_mat",
            "pbrMetallicRoughness": {
                "baseColorFactor": [h[0], h[1], h[2], 1.0],
                "baseColorTexture": { "index": 3 },
                "metallicFactor": 0.0,
                "roughnessFactor": 0.45
            },
            "normalTexture": { "index": 4 }
        },
        {
            "name": "cloth_tunic_mat",
            "doubleSided": true,
            "pbrMetallicRoughness": {
                "baseColorFactor": [t1[0], t1[1], t1[2], 1.0],
                "baseColorTexture": { "index": 1 },
                "metallicFactor": 0.0,
                "roughnessFactor": 0.85
            },
            "normalTexture": { "index": 2 }
        },
        {
            "name": "cloth_linen_mat",
            "doubleSided": true,
            "pbrMetallicRoughness": {
                "baseColorFactor": [ln[0], ln[1], ln[2], 1.0],
                "baseColorTexture": { "index": 1 },
                "metallicFactor": 0.0,
                "roughnessFactor": 0.88
            },
            "normalTexture": { "index": 2 }
        },
        {
            "name": "cloth_accent_mat",
            "doubleSided": true,
            "pbrMetallicRoughness": {
                "baseColorFactor": [ac[0], ac[1], ac[2], 1.0],
                "baseColorTexture": { "index": 1 },
                "metallicFactor": 0.0,
                "roughnessFactor": 0.84
            },
            "normalTexture": { "index": 2 }
        },
        {
            "name": "cloth_trousers_mat",
            "doubleSided": true,
            "pbrMetallicRoughness": {
                "baseColorFactor": [tr[0], tr[1], tr[2], 1.0],
                "baseColorTexture": { "index": 1 },
                "metallicFactor": 0.0,
                "roughnessFactor": 0.88
            },
            "normalTexture": { "index": 2 }
        },
        {
            "name": "leather_mat",
            "pbrMetallicRoughness": {
                "baseColorFactor": [lt[0], lt[1], lt[2], 1.0],
                "baseColorTexture": { "index": 5 },
                "metallicFactor": 0.04,
                "roughnessFactor": 0.56
            },
            "normalTexture": { "index": 6 }
        },
        {
            "name": "armor_metal_mat",
            "pbrMetallicRoughness": {
                "baseColorFactor": [mt[0], mt[1], mt[2], 1.0],
                "metallicFactor": 0.88,
                "roughnessFactor": 0.28
            },
            "normalTexture": { "index": 6 }
        }
    ]);

    let doc = json!({
        "asset": {
            "version": "2.0",
            "generator": "Planet One Asset Forge (GPLv3)"
        },
        "scene": 0,
        "scenes": [{ "nodes": [0] }],
        "nodes": nodes,
        "meshes": gltf_meshes,
        "skins": [{
            "inverseBindMatrices": ibm_acc,
            "skeleton": joint_offset,
            "joints": joint_node_ids
        }],
        "images": images,
        "textures": textures,
        "materials": materials,
        "buffers": [{
            "uri": bin_filename,
            "byteLength": bin.bytes.len()
        }],
        "bufferViews": bin.views,
        "accessors": bin.accessors
    });

    fs::write(out_dir.join(&bin_filename), &bin.bytes).map_err(|e| e.to_string())?;
    let compact = serde_json::to_string(&doc).map_err(|e| e.to_string())?;
    fs::write(out_dir.join(format!("{}.gltf", spec.name)), compact).map_err(|e| e.to_string())
}

// ---------------------------------------------------------------------------------------------
// Sintesi biomeccanica delle 16 clip d'animazione (`animations.gltf` + `animations.bin`)
// ---------------------------------------------------------------------------------------------

#[derive(Clone)]
struct PoseFrame {
    pelvis_offset: Vec3,
    rot_delta: [Quat; NUM_JOINTS],
}

impl Default for PoseFrame {
    fn default() -> Self {
        Self {
            pelvis_offset: Vec3::ZERO,
            rot_delta: [Quat::IDENTITY; NUM_JOINTS],
        }
    }
}

fn eul(rx: f32, ry: f32, rz: f32) -> Quat {
    Quat::from_euler(glam::EulerRot::XYZ, rx, ry, rz)
}

#[allow(clippy::too_many_arguments)]
fn sample_gait_pose(
    phase01: f32,
    hip_amp: f32,
    stance_knee: f32,
    swing_knee: f32,
    bob_amp: f32,
    lean_fwd: f32,
    arm_amp: f32,
    elbow_base: f32,
    elbow_amp: f32,
    hip_sway: f32,
) -> PoseFrame {
    let mut f = PoseFrame::default();
    let a = phase01 * TAU;

    let bob = -(a * 2.0).cos() * bob_amp;
    let lat = a.sin() * hip_sway;
    f.pelvis_offset = Vec3::new(lat, bob - stance_knee * 0.03, 0.0);

    let pelvis_yaw = -a.cos() * 0.08;
    let pelvis_roll = a.sin() * 0.045;
    f.rot_delta[B_PELVIS] = eul(lean_fwd * 0.35, pelvis_yaw, pelvis_roll);
    f.rot_delta[B_SPINE1] = eul(lean_fwd * 0.30, -pelvis_yaw * 0.65, -pelvis_roll * 0.5);
    f.rot_delta[B_SPINE2] = eul(lean_fwd * 0.25, -pelvis_yaw * 0.75, -pelvis_roll * 0.4);
    f.rot_delta[B_SPINE3] = eul(lean_fwd * 0.15, -pelvis_yaw * 0.80, 0.0);
    f.rot_delta[B_NECK] = eul(-lean_fwd * 0.55, pelvis_yaw * 0.35, 0.0);
    f.rot_delta[B_HEAD] = eul(-lean_fwd * 0.35, pelvis_yaw * 0.25, 0.0);

    for (is_left, b_thigh, b_calf, b_foot, b_uarm, b_larm) in [
        (true, B_THIGH_L, B_CALF_L, B_FOOT_L, B_UARM_L, B_LARM_L),
        (false, B_THIGH_R, B_CALF_R, B_FOOT_R, B_UARM_R, B_LARM_R),
    ] {
        let p = if is_left {
            phase01
        } else {
            (phase01 + 0.5).fract()
        };
        let pa = p * TAU;
        let side = if is_left { 1.0f32 } else { -1.0f32 };

        let (hip_rx, knee_rx, ankle_rx) = if p < 0.5 {
            let s = p * 2.0;
            let lin = -1.0 + 2.0 * s;
            let smooth = -(s * PI).cos();
            let sweep = lin * 0.72 + smooth * 0.28;
            let knee = stance_knee * (s * PI).sin();
            let push_off = if s > 0.72 {
                -((s - 0.72) / 0.28) * 0.32
            } else {
                (1.0 - s * 2.5).max(0.0) * 0.14
            };
            (
                sweep * hip_amp + knee * 0.42,
                -knee,
                push_off - sweep * 0.20,
            )
        } else {
            let s = (p - 0.5) * 2.0;
            let sweep = (s * PI).cos();
            let lift = (s * PI).sin();
            let knee = swing_knee * lift.powf(0.85);
            (sweep * hip_amp - lift * 0.18, -knee, lift * 0.22)
        };

        f.rot_delta[b_thigh] = eul(hip_rx, 0.0, side * 0.025);
        f.rot_delta[b_calf] = eul(knee_rx, 0.0, 0.0);
        f.rot_delta[b_foot] = eul(ankle_rx, 0.0, 0.0);

        let arm_swing = pa.cos() * arm_amp;
        let elbow = elbow_base + (-pa.cos()).max(0.0) * elbow_amp;
        // Con `upperarm` orientato da `Rz(PI)`, `rz = +side * theta` abduce il braccio VERSO L'ESTERNO
        // (`+X` a sinistra, `-X` a destra), lasciando spazio naturale tra braccia, fianchi e vesti!
        f.rot_delta[b_uarm] = eul(arm_swing, -side * 0.06, side * 0.155);
        f.rot_delta[b_larm] = eul(elbow, 0.0, -side * 0.025);
    }

    f
}

fn sample_clip_pose(clip_name: &str, u: f32) -> PoseFrame {
    let mut f = PoseFrame::default();
    let a = u * TAU;
    match clip_name {
        "Idle_Loop" => {
            let breath = a.sin();
            let sway = (a * 1.0).cos();
            f.pelvis_offset = Vec3::new(sway * 0.008, breath * 0.006, 0.0);
            f.rot_delta[B_PELVIS] = eul(0.0, sway * 0.02, sway * 0.015);
            f.rot_delta[B_SPINE1] = eul(0.015 + breath * 0.012, -sway * 0.015, 0.0);
            f.rot_delta[B_SPINE2] = eul(breath * 0.016, 0.0, 0.0);
            f.rot_delta[B_NECK] = eul(-breath * 0.015, sway * 0.025, 0.0);
            f.rot_delta[B_CLAV_L] = eul(0.0, 0.0, 0.025 + breath * 0.008);
            f.rot_delta[B_CLAV_R] = eul(0.0, 0.0, -0.025 - breath * 0.008);
            // Abduzione naturale verso l'esterno (`+0.165` per L, `-0.165` per R) così le braccia non
            // sono mai incollate al busto o sepolte nelle vesti!
            f.rot_delta[B_UARM_L] = eul(0.03 + breath * 0.015, -0.07, 0.165 + breath * 0.012);
            f.rot_delta[B_UARM_R] = eul(0.02 - breath * 0.015, 0.07, -0.165 - breath * 0.012);
            f.rot_delta[B_LARM_L] = eul(0.19 + breath * 0.02, 0.0, -0.03);
            f.rot_delta[B_LARM_R] = eul(0.19 + breath * 0.02, 0.0, 0.03);
            f.rot_delta[B_THIGH_L] = eul(-0.03, 0.0, 0.02);
            f.rot_delta[B_THIGH_R] = eul(0.02, 0.0, -0.02);
            f.rot_delta[B_CALF_L] = eul(-0.05, 0.0, 0.0);
            f.rot_delta[B_CALF_R] = eul(-0.03, 0.0, 0.0);
        }
        "Walk_Loop" => {
            f = sample_gait_pose(u, 0.355, 0.16, 0.56, 0.018, 0.04, 0.28, 0.22, 0.18, 0.018);
        }
        "Jog_Fwd_Loop" => {
            f = sample_gait_pose(u, 0.72, 0.26, 1.08, 0.042, 0.14, 0.58, 0.85, 0.35, 0.014);
        }
        "Sprint_Loop" => {
            f = sample_gait_pose(u, 0.90, 0.30, 1.32, 0.052, 0.24, 0.82, 1.10, 0.42, 0.012);
        }
        "Jump_Start" => {
            let crouch = (1.0 - (u * 2.2).clamp(0.0, 1.0)) * (u * 6.0).clamp(0.0, 1.0);
            let push = ((u - 0.35) / 0.65).clamp(0.0, 1.0);
            f.pelvis_offset = Vec3::new(0.0, -0.18 * crouch + 0.08 * push, 0.0);
            f.rot_delta[B_SPINE1] = eul(0.24 * crouch - 0.08 * push, 0.0, 0.0);
            for (b_t, b_c, b_f) in [
                (B_THIGH_L, B_CALF_L, B_FOOT_L),
                (B_THIGH_R, B_CALF_R, B_FOOT_R),
            ] {
                f.rot_delta[b_t] = eul(-0.65 * crouch + 0.12 * push, 0.0, 0.0);
                f.rot_delta[b_c] = eul(-1.10 * crouch - 0.15 * push, 0.0, 0.0);
                f.rot_delta[b_f] = eul(0.40 * crouch - 0.35 * push, 0.0, 0.0);
            }
            f.rot_delta[B_UARM_L] = eul(0.40 * crouch - 0.85 * push, 0.0, 0.22);
            f.rot_delta[B_UARM_R] = eul(0.40 * crouch - 0.85 * push, 0.0, -0.22);
            f.rot_delta[B_LARM_L] = eul(0.65, 0.0, 0.0);
            f.rot_delta[B_LARM_R] = eul(0.65, 0.0, 0.0);
        }
        "Jump_Loop" => {
            let fl = a.sin() * 0.06;
            f.rot_delta[B_SPINE1] = eul(0.08, 0.0, 0.0);
            f.rot_delta[B_THIGH_L] = eul(-0.42 + fl, 0.0, 0.05);
            f.rot_delta[B_THIGH_R] = eul(-0.24 - fl, 0.0, -0.05);
            f.rot_delta[B_CALF_L] = eul(-0.75, 0.0, 0.0);
            f.rot_delta[B_CALF_R] = eul(-0.52, 0.0, 0.0);
            f.rot_delta[B_UARM_L] = eul(-0.55 + fl, 0.0, 0.34);
            f.rot_delta[B_UARM_R] = eul(-0.55 - fl, 0.0, -0.34);
            f.rot_delta[B_LARM_L] = eul(0.75, 0.0, 0.0);
            f.rot_delta[B_LARM_R] = eul(0.75, 0.0, 0.0);
        }
        "Jump_Land" => {
            let absorb = (u * PI).sin().powf(0.8);
            f.pelvis_offset = Vec3::new(0.0, -0.22 * absorb, 0.0);
            f.rot_delta[B_SPINE1] = eul(0.26 * absorb, 0.0, 0.0);
            for (b_t, b_c, b_f) in [
                (B_THIGH_L, B_CALF_L, B_FOOT_L),
                (B_THIGH_R, B_CALF_R, B_FOOT_R),
            ] {
                f.rot_delta[b_t] = eul(-0.70 * absorb, 0.0, 0.0);
                f.rot_delta[b_c] = eul(-1.18 * absorb, 0.0, 0.0);
                f.rot_delta[b_f] = eul(0.46 * absorb, 0.0, 0.0);
            }
            f.rot_delta[B_UARM_L] = eul(-0.30 * absorb, 0.0, 0.24 * absorb + 0.14);
            f.rot_delta[B_UARM_R] = eul(-0.30 * absorb, 0.0, -0.24 * absorb - 0.14);
            f.rot_delta[B_LARM_L] = eul(0.50 * absorb + 0.16, 0.0, 0.0);
            f.rot_delta[B_LARM_R] = eul(0.50 * absorb + 0.16, 0.0, 0.0);
        }
        "Sword_Idle" => {
            let b = a.sin();
            f.pelvis_offset = Vec3::new(0.0, -0.04 + b * 0.008, 0.0);
            f.rot_delta[B_PELVIS] = eul(0.05, -0.28, 0.0);
            f.rot_delta[B_SPINE1] = eul(0.06, 0.14, 0.0);
            f.rot_delta[B_SPINE3] = eul(0.04, 0.14, 0.0);
            f.rot_delta[B_THIGH_L] = eul(-0.22, 0.0, 0.06);
            f.rot_delta[B_CALF_L] = eul(-0.32, 0.0, 0.0);
            f.rot_delta[B_THIGH_R] = eul(0.14, 0.0, -0.06);
            f.rot_delta[B_CALF_R] = eul(-0.24, 0.0, 0.0);
            f.rot_delta[B_UARM_R] = eul(-0.42 + b * 0.03, -0.16, -0.22);
            f.rot_delta[B_LARM_R] = eul(1.05 + b * 0.04, 0.0, 0.0);
            f.rot_delta[B_UARM_L] = eul(-0.38 - b * 0.03, 0.18, 0.22);
            f.rot_delta[B_LARM_L] = eul(1.10, 0.0, 0.0);
        }
        "Sword_Attack" => {
            let windup = if u < 0.32 {
                (u / 0.32 * FRAC_PI_2).sin()
            } else {
                0.0
            };
            let slash = if (0.32..0.68).contains(&u) {
                ((u - 0.32) / 0.36 * FRAC_PI_2).sin()
            } else if u >= 0.68 {
                1.0 - ((u - 0.68) / 0.32).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let w = windup * (1.0 - slash);
            f.pelvis_offset = Vec3::new(0.0, -0.06 * (w + slash), 0.06 * slash);
            f.rot_delta[B_PELVIS] = eul(0.08 * slash, -0.32 * w + 0.36 * slash, 0.0);
            f.rot_delta[B_SPINE2] = eul(0.14 * slash - 0.08 * w, -0.24 * w + 0.38 * slash, 0.0);
            f.rot_delta[B_UARM_R] = eul(
                -1.45 * w - 0.35 * slash,
                -0.35 * w + 0.65 * slash,
                -0.32 * w + 0.18 * slash,
            );
            f.rot_delta[B_LARM_R] = eul(1.30 * w + 0.35 * slash + 0.2, 0.0, 0.0);
            f.rot_delta[B_HAND_R] = eul(-0.35 * slash, 0.0, 0.0);
            f.rot_delta[B_UARM_L] = eul(-0.35 + 0.30 * slash, 0.20, 0.24);
            f.rot_delta[B_LARM_L] = eul(0.95, 0.0, 0.0);
            f.rot_delta[B_THIGH_L] = eul(-0.28 * (w + slash), 0.0, 0.05);
            f.rot_delta[B_CALF_L] = eul(-0.38 * (w + slash), 0.0, 0.0);
        }
        "Punch_Jab" => {
            let ext = if u < 0.32 {
                (u / 0.32 * FRAC_PI_2).sin()
            } else {
                (1.0 - (u - 0.32) / 0.68).clamp(0.0, 1.0).powf(1.3)
            };
            f.rot_delta[B_SPINE2] = eul(0.10 * ext, -0.38 * ext, 0.0);
            f.rot_delta[B_SPINE3] = eul(0.06 * ext, -0.28 * ext, 0.0);
            f.rot_delta[B_UARM_L] = eul(
                -1.42 * ext - 0.35 * (1.0 - ext),
                -0.18 * ext,
                0.16 * (1.0 - ext),
            );
            f.rot_delta[B_LARM_L] = eul(0.15 * ext + 1.45 * (1.0 - ext), 0.0, 0.0);
            f.rot_delta[B_UARM_R] = eul(-0.42, 0.15, -0.18);
            f.rot_delta[B_LARM_R] = eul(1.50, 0.0, 0.0);
        }
        "Punch_Jab_R" => {
            let ext = if u < 0.32 {
                (u / 0.32 * FRAC_PI_2).sin()
            } else {
                (1.0 - (u - 0.32) / 0.68).clamp(0.0, 1.0).powf(1.3)
            };
            f.rot_delta[B_SPINE2] = eul(0.10 * ext, 0.38 * ext, 0.0);
            f.rot_delta[B_SPINE3] = eul(0.06 * ext, 0.28 * ext, 0.0);
            f.rot_delta[B_UARM_R] = eul(
                -1.42 * ext - 0.35 * (1.0 - ext),
                0.18 * ext,
                -0.16 * (1.0 - ext),
            );
            f.rot_delta[B_LARM_R] = eul(0.15 * ext + 1.45 * (1.0 - ext), 0.0, 0.0);
            f.rot_delta[B_UARM_L] = eul(-0.42, -0.15, 0.18);
            f.rot_delta[B_LARM_L] = eul(1.50, 0.0, 0.0);
        }
        "Hit_Chest" => {
            let k = if u < 0.22 {
                (u / 0.22 * FRAC_PI_2).sin()
            } else {
                (1.0 - (u - 0.22) / 0.78).clamp(0.0, 1.0)
            };
            f.pelvis_offset = Vec3::new(0.0, -0.04 * k, -0.08 * k);
            f.rot_delta[B_SPINE1] = eul(-0.24 * k, 0.12 * k, 0.0);
            f.rot_delta[B_SPINE3] = eul(-0.22 * k, 0.08 * k, 0.0);
            f.rot_delta[B_HEAD] = eul(-0.28 * k, -0.10 * k, 0.0);
            f.rot_delta[B_UARM_L] = eul(-0.35 * k, 0.0, 0.32 * k + 0.15);
            f.rot_delta[B_UARM_R] = eul(-0.35 * k, 0.0, -0.32 * k - 0.15);
            f.rot_delta[B_LARM_L] = eul(0.75 * k + 0.18, 0.0, 0.0);
            f.rot_delta[B_LARM_R] = eul(0.75 * k + 0.18, 0.0, 0.0);
        }
        "Death01" => {
            let fall = (u / 0.78).clamp(0.0, 1.0);
            let s = fall * fall * (3.0 - 2.0 * fall);
            f.pelvis_offset = Vec3::new(0.0, -0.81 * s, -0.26 * s);
            f.rot_delta[B_PELVIS] = eul(-FRAC_PI_2 * s, 0.12 * s, 0.0);
            f.rot_delta[B_SPINE1] = eul(-0.08 * (1.0 - s), 0.0, 0.0);
            f.rot_delta[B_HEAD] = eul(0.18 * s, 0.25 * s, 0.0);
            f.rot_delta[B_UARM_L] = eul(-0.20 * (1.0 - s), 0.0, 0.48 * s + 0.15);
            f.rot_delta[B_UARM_R] = eul(-0.20 * (1.0 - s), 0.0, -0.44 * s - 0.15);
            f.rot_delta[B_LARM_L] = eul(0.35 * (1.0 - s) + 0.15, 0.0, 0.0);
            f.rot_delta[B_LARM_R] = eul(0.35 * (1.0 - s) + 0.18, 0.0, 0.0);
            f.rot_delta[B_THIGH_L] = eul(-0.18 * (1.0 - s), 0.0, 0.12 * s);
            f.rot_delta[B_THIGH_R] = eul(-0.12 * (1.0 - s), 0.0, -0.14 * s);
            f.rot_delta[B_CALF_L] = eul(-0.28 * (1.0 - s) - 0.08 * s, 0.0, 0.0);
            f.rot_delta[B_CALF_R] = eul(-0.22 * (1.0 - s) - 0.06 * s, 0.0, 0.0);
        }
        "Idle_Talking_Loop" => {
            let g1 = a.sin();
            let g2 = (a * 2.0).sin();
            f.pelvis_offset = Vec3::new(g1 * 0.010, g2 * 0.006, 0.0);
            f.rot_delta[B_SPINE2] = eul(0.03 + g2 * 0.02, g1 * 0.05, 0.0);
            f.rot_delta[B_HEAD] = eul(g2 * 0.045, -g1 * 0.06, g1 * 0.03);
            f.rot_delta[B_UARM_L] = eul(-0.32 - g1.max(0.0) * 0.18, 0.12, 0.20);
            f.rot_delta[B_LARM_L] = eul(1.05 + g2 * 0.18, 0.0, 0.0);
            f.rot_delta[B_UARM_R] = eul(-0.26 - (-g1).max(0.0) * 0.20, -0.12, -0.20);
            f.rot_delta[B_LARM_R] = eul(0.98 - g2 * 0.16, 0.0, 0.0);
        }
        "Interact" => {
            let reach = (u * PI).sin();
            f.rot_delta[B_SPINE1] = eul(0.18 * reach, 0.08 * reach, 0.0);
            f.rot_delta[B_SPINE3] = eul(0.12 * reach, 0.10 * reach, 0.0);
            f.rot_delta[B_UARM_R] = eul(-0.95 * reach, 0.10 * reach, -0.14);
            f.rot_delta[B_LARM_R] = eul(0.55 * reach + 0.18, 0.0, 0.0);
            f.rot_delta[B_UARM_L] = eul(-0.18 * reach, 0.0, 0.16);
            f.rot_delta[B_LARM_L] = eul(0.28, 0.0, 0.0);
        }
        "Spell_Simple_Shoot" => {
            let cast = if u < 0.42 {
                (u / 0.42 * FRAC_PI_2).sin()
            } else {
                (1.0 - (u - 0.42) / 0.58).clamp(0.0, 1.0)
            };
            f.rot_delta[B_SPINE2] = eul(0.08 * cast, 0.22 * cast, 0.0);
            f.rot_delta[B_UARM_R] = eul(-1.38 * cast, 0.08 * cast, -0.14);
            f.rot_delta[B_LARM_R] = eul(0.28 * cast + 0.20 * (1.0 - cast), 0.0, 0.0);
            f.rot_delta[B_UARM_L] = eul(-0.85 * cast, -0.22 * cast, 0.18);
            f.rot_delta[B_LARM_L] = eul(0.85 * cast + 0.20, 0.0, 0.0);
        }
        _ => {}
    }
    f
}

fn export_animations(out_dir: &Path) -> Result<(), String> {
    let skeleton = build_skeleton();
    let clips: [(&str, f32, usize); 16] = [
        ("Idle_Loop", 3.20, 33),
        ("Walk_Loop", 1.27, 33),
        ("Jog_Fwd_Loop", 0.81, 29),
        ("Sprint_Loop", 0.71, 29),
        ("Jump_Start", 0.34, 15),
        ("Jump_Loop", 0.90, 19),
        ("Jump_Land", 0.40, 17),
        ("Sword_Idle", 2.20, 25),
        ("Sword_Attack", 0.62, 25),
        ("Punch_Jab", 0.44, 19),
        ("Hit_Chest", 0.46, 19),
        ("Death01", 1.30, 27),
        ("Idle_Talking_Loop", 2.80, 29),
        ("Interact", 0.72, 19),
        ("Spell_Simple_Shoot", 0.58, 21),
        ("Punch_Jab_R", 0.44, 19),
    ];

    let mut bin = BinBuilder::new();
    let joint_offset = 1usize;

    let mut child_lists: Vec<Vec<usize>> = vec![Vec::new(); skeleton.len()];
    for (i, j) in skeleton.iter().enumerate() {
        if let Some(p) = j.parent {
            child_lists[p].push(joint_offset + i);
        }
    }
    let mut nodes = Vec::new();
    nodes.push(json!({
        "name": "Armature",
        "children": [joint_offset],
    }));
    for (i, j) in skeleton.iter().enumerate() {
        let mut n = json!({
            "name": j.name,
            "translation": [j.translation.x, j.translation.y, j.translation.z],
            "rotation": [j.rotation.x, j.rotation.y, j.rotation.z, j.rotation.w],
        });
        if !child_lists[i].is_empty() {
            n["children"] = json!(child_lists[i]);
        }
        nodes.push(n);
    }

    let mut gltf_anims = Vec::new();
    for &(name, duration, samples) in &clips {
        let times: Vec<f32> = (0..samples)
            .map(|k| duration * (k as f32 / (samples - 1) as f32))
            .collect();
        let time_acc = bin.push_f32_scalar(&times);

        let frames: Vec<PoseFrame> = (0..samples)
            .map(|k| sample_clip_pose(name, k as f32 / (samples - 1) as f32))
            .collect();

        let mut samplers = Vec::new();
        let mut channels = Vec::new();

        let pelvis_trans: Vec<[f32; 3]> = frames
            .iter()
            .map(|fr| (skeleton[B_PELVIS].translation + fr.pelvis_offset).to_array())
            .collect();
        let pt_acc = bin.push_vec3(&pelvis_trans, None, false);
        let s_idx = samplers.len();
        samplers.push(json!({
            "input": time_acc,
            "interpolation": "LINEAR",
            "output": pt_acc
        }));
        channels.push(json!({
            "sampler": s_idx,
            "target": { "node": joint_offset + B_PELVIS, "path": "translation" }
        }));

        for (bi, jdef) in skeleton.iter().enumerate().skip(1) {
            let mut prev_q = Vec4::ZERO;
            let rots: Vec<[f32; 4]> = frames
                .iter()
                .enumerate()
                .map(|(fi, fr)| {
                    let q = (fr.rot_delta[bi] * jdef.rotation).normalize();
                    let mut v = Vec4::new(q.x, q.y, q.z, q.w);
                    if fi > 0 && v.dot(prev_q) < 0.0 {
                        v = -v;
                    }
                    prev_q = v;
                    [v.x, v.y, v.z, v.w]
                })
                .collect();
            let r_acc = bin.push_vec4(&rots, None);
            let rs_idx = samplers.len();
            samplers.push(json!({
                "input": time_acc,
                "interpolation": "LINEAR",
                "output": r_acc
            }));
            channels.push(json!({
                "sampler": rs_idx,
                "target": { "node": joint_offset + bi, "path": "rotation" }
            }));
        }

        gltf_anims.push(json!({
            "name": name,
            "samplers": samplers,
            "channels": channels
        }));
    }

    bin.pad4();
    let doc = json!({
        "asset": {
            "version": "2.0",
            "generator": "Planet One Asset Forge (GPLv3)"
        },
        "scene": 0,
        "scenes": [{ "nodes": [0] }],
        "nodes": nodes,
        "animations": gltf_anims,
        "buffers": [{
            "uri": "animations.bin",
            "byteLength": bin.bytes.len()
        }],
        "bufferViews": bin.views,
        "accessors": bin.accessors
    });

    fs::write(out_dir.join("animations.bin"), &bin.bytes).map_err(|e| e.to_string())?;
    let compact = serde_json::to_string(&doc).map_err(|e| e.to_string())?;
    fs::write(out_dir.join("animations.gltf"), compact).map_err(|e| e.to_string())
}

pub fn generate_all_characters(root: &Path) -> Result<(), String> {
    let out_dir = root.join("assets/models/characters");
    let tex_dir = out_dir.join("textures");
    generate_character_textures(&tex_dir)?;

    CHARACTERS
        .par_iter()
        .try_for_each(|spec| export_character(&out_dir, spec))?;

    export_animations(&out_dir)
}
