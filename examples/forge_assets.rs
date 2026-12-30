//! **Planet One Asset Forge** — Generatore deterministico 100% originale (GPLv3) di tutti gli asset
//! 3D, animazioni scheletriche, materiali PBR e insegne vettoriali del progetto:
//! - 14 set di texture PBR `1024×1024` + copie `half/` `512×512` in `assets/textures/pbr/`
//! - 11 personaggi umanoidi 3D scolpiti e skinnati + 16 clip d'animazione in `assets/models/characters/`
//! - 2 erbivori animati `.glb` (`cow.glb`, `sheep.glb`) con 6 clip ciascuno in `assets/models/animals/`
//! - 24 cartelli del mondo in `assets/textures/cartelli/*.png` + `assets/textures/serranda.png`
//!
//! Uso: `cargo run --release --example forge_assets`
//! Inoltre con `--resize-map <input.png> <output.jpg>` converte le fotografie zenitali delle regioni
//! in `assets/textures/mappa/{isola,nord}.jpg` (`1024×1024`) senza dipendere da ImageMagick.

#[path = "forge/animals_gen.rs"]
mod animals_gen;
#[path = "forge/characters_gen.rs"]
mod characters_gen;
#[path = "forge/pbr_gen.rs"]
mod pbr_gen;
#[path = "forge/signs_gen.rs"]
mod signs_gen;

use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;
use std::env;
use std::fs::File;
use std::io::BufWriter;
use std::path::Path;
use std::time::Instant;

fn resize_region_map(src: &Path, dst: &Path) -> Result<(), String> {
    let img = image::open(src).map_err(|e| format!("{}: {e}", src.display()))?;
    let resized = img.resize_exact(1024, 1024, FilterType::Lanczos3).to_rgb8();
    let f = File::create(dst).map_err(|e| format!("{}: {e}", dst.display()))?;
    let mut w = BufWriter::new(f);
    let mut enc = JpegEncoder::new_with_quality(&mut w, 86);
    enc.encode(
        resized.as_raw(),
        resized.width(),
        resized.height(),
        image::ExtendedColorType::Rgb8,
    )
    .map_err(|e| format!("{}: {e}", dst.display()))
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() == 4 && args[1] == "--resize-map" {
        if let Err(e) = resize_region_map(Path::new(&args[2]), Path::new(&args[3])) {
            eprintln!("[FORGE] errore conversione mappa: {e}");
            std::process::exit(1);
        }
        return;
    }

    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let t0 = Instant::now();
    println!("[FORGE] Generazione asset 100% originali di Planet One...");

    let t_pbr = Instant::now();
    pbr_gen::generate_all_pbr(root).expect("generazione texture PBR");
    println!(
        "[FORGE] 14 set PBR 1024x1024 + half/ 512x512 generati in {:.2} s",
        t_pbr.elapsed().as_secs_f32()
    );

    let t_chars = Instant::now();
    characters_gen::generate_all_characters(root).expect("generazione personaggi e animazioni");
    println!(
        "[FORGE] 11 personaggi glTF + 16 clip d'animazione generati in {:.2} s",
        t_chars.elapsed().as_secs_f32()
    );

    let t_anim = Instant::now();
    animals_gen::generate_all_animals(root).expect("generazione animali .glb");
    println!(
        "[FORGE] cow.glb e sheep.glb (6 clip ciascuno) generati in {:.2} s",
        t_anim.elapsed().as_secs_f32()
    );

    let t_signs = Instant::now();
    signs_gen::generate_all_signs(root).expect("generazione cartelli e serranda");
    println!(
        "[FORGE] 24 cartelli vettoriali + serranda generati in {:.2} s",
        t_signs.elapsed().as_secs_f32()
    );

    println!(
        "[FORGE] Completato con successo in {:.2} s!",
        t0.elapsed().as_secs_f32()
    );
}
