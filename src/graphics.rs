//! Impostazioni grafiche (menu Esc → "Impostazioni grafiche"): solo aspetto visivo, nessun effetto sul gioco.
//!
//! Le opzioni stanno in `AudioSettings.gfx` (salvate in `settings.txt`, chiavi `gfx_*`) e si applicano a
//! camera e sole quando cambiano o dopo un reset della scena.

use crate::audio::AudioSettings;
use crate::daynight::Sun;
use bevy::anti_alias::contrast_adaptive_sharpening::ContrastAdaptiveSharpening;
use bevy::anti_alias::smaa::{Smaa, SmaaPreset};
use bevy::light::{
    CascadeShadowConfig, CascadeShadowConfigBuilder, DirectionalLightShadowMap,
    ShadowFilteringMethod,
};
use bevy::pbr::{
    ContactShadows, ScreenSpaceAmbientOcclusion, ScreenSpaceAmbientOcclusionQualityLevel,
};
use bevy::post_process::bloom::Bloom;
use bevy::prelude::*;
use bevy::window::{PresentMode, PrimaryWindow};
use bevy_egui::egui;
use std::time::{Duration, Instant};

/// Qualità delle ombre del sole.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Shadows {
    Off,
    /// Per le schede integrate (ADR 0057): una cascata piccola e corta.
    Minimal,
    Low,
    Medium,
    High,
}

impl Shadows {
    pub const ALL: [Shadows; 5] = [
        Shadows::High,
        Shadows::Medium,
        Shadows::Low,
        Shadows::Minimal,
        Shadows::Off,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Shadows::Off => "Spente",
            Shadows::Minimal => "Minime",
            Shadows::Low => "Basse",
            Shadows::Medium => "Medie",
            Shadows::High => "Alte",
        }
    }

    fn key(self) -> &'static str {
        match self {
            Shadows::Off => "off",
            Shadows::Minimal => "minimal",
            Shadows::Low => "low",
            Shadows::Medium => "medium",
            Shadows::High => "high",
        }
    }

    /// (cascate, lato della mappa in pixel, distanza massima in metri).
    pub fn params(self) -> (usize, usize, f32) {
        match self {
            Shadows::Off => (1, 512, 10.0),
            Shadows::Minimal => (1, 1024, 40.0),
            Shadows::Low => (2, 1024, 60.0),
            Shadows::Medium => (3, 2048, 100.0),
            Shadows::High => (3, 4096, 145.0),
        }
    }
}

/// Opzioni grafiche correnti.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct GfxOptions {
    pub shadows: Shadows,
    pub lamp_shadows: bool,
    /// Luci negli edifici (solo in quello in cui si trova il giocatore).
    pub interior_lights: bool,
    pub ssao: bool,
    pub bloom: bool,
    pub antialias: bool,
    /// Percentuale di particelle (pioggia, neve, foglie): 0, 50 o 100.
    pub particles: u8,
    /// Ferma le animazioni dei personaggi lontani.
    pub far_anim_cull: bool,
    /// Onde, corrente e schiuma sull'acqua.
    pub waves: bool,
    /// Percentuale di vegetazione: 100, 70 o 40.
    pub vegetation: u8,
    /// Ombre delle luci piccole: stufa, lume, luci interne e lanterne delle guardie (ADR 0057).
    pub small_shadows: bool,
    /// Distanza di erba, fiori e cespugli in metri (0 = normale, 42 m come sempre).
    pub grass_distance: u16,
    /// Texture dei materiali a metà risoluzione (vale al riavvio).
    pub reduced_textures: bool,
    /// Scala di rendering della scena in percentuale: 100, 75 o 50 (ADR 0058).
    pub render_scale: u8,
}

impl GfxOptions {
    pub const HIGH: Self = Self {
        shadows: Shadows::High,
        lamp_shadows: true,
        interior_lights: true,
        ssao: true,
        bloom: true,
        antialias: true,
        particles: 100,
        far_anim_cull: true,
        waves: true,
        vegetation: 100,
        small_shadows: true,
        grass_distance: 0,
        reduced_textures: false,
        render_scale: 100,
    };
    pub const MEDIUM: Self = Self {
        shadows: Shadows::Medium,
        lamp_shadows: false,
        interior_lights: true,
        ssao: true,
        bloom: true,
        antialias: true,
        particles: 50,
        far_anim_cull: true,
        waves: true,
        vegetation: 70,
        small_shadows: true,
        grass_distance: 0,
        reduced_textures: false,
        render_scale: 100,
    };
    pub const LOW: Self = Self {
        shadows: Shadows::Low,
        lamp_shadows: false,
        interior_lights: false,
        ssao: false,
        bloom: false,
        antialias: false,
        particles: 50,
        far_anim_cull: true,
        waves: false,
        vegetation: 40,
        small_shadows: true,
        grass_distance: 0,
        reduced_textures: false,
        render_scale: 100,
    };

    /// Schede integrate e senza GPU (ADR 0057): grafica leggera, stesso gioco.
    pub const INTEGRATED: Self = Self {
        // Fase 5 (ADR 0073): sulla Intel integrata anche le ombre minime costano il 12–71%.
        shadows: Shadows::Off,
        lamp_shadows: false,
        interior_lights: false,
        ssao: false,
        bloom: false,
        antialias: false,
        particles: 50,
        far_anim_cull: true,
        waves: false,
        vegetation: 40,
        small_shadows: false,
        grass_distance: 30,
        reduced_textures: true,
        render_scale: 75,
    };

    /// Distanze proposte per erba, fiori e cespugli (0 = normale).
    pub const GRASS_DISTANCES: [u16; 2] = [0, 30];

    /// Scale di rendering proposte, in percentuale.
    pub const RENDER_SCALES: [u8; 3] = [100, 75, 50];

    /// Quota delle particelle attive (0..1).
    pub fn particle_scale(&self) -> f32 {
        self.particles as f32 / 100.0
    }

    /// Righe da scrivere in `settings.txt`.
    pub fn to_lines(self) -> String {
        format!(
            "gfx_shadows={}\ngfx_lamp_shadows={}\ngfx_interior_lights={}\ngfx_ssao={}\ngfx_bloom={}\ngfx_antialias={}\ngfx_particles={}\ngfx_far_anim_cull={}\ngfx_waves={}\ngfx_vegetation={}\ngfx_small_shadows={}\ngfx_grass_distance={}\ngfx_reduced_textures={}\ngfx_render_scale={}\n",
            self.shadows.key(),
            u8::from(self.lamp_shadows),
            u8::from(self.interior_lights),
            u8::from(self.ssao),
            u8::from(self.bloom),
            u8::from(self.antialias),
            self.particles,
            u8::from(self.far_anim_cull),
            u8::from(self.waves),
            self.vegetation,
            u8::from(self.small_shadows),
            self.grass_distance,
            u8::from(self.reduced_textures),
            self.render_scale,
        )
    }

    /// Legge una riga di `settings.txt`; ignora ciò che non riconosce.
    pub fn read_line(&mut self, line: &str) {
        let Some((key, value)) = line.trim().split_once('=') else {
            return;
        };
        let value = value.trim();
        let on = value != "0";
        match key.trim() {
            "gfx_shadows" => {
                if let Some(s) = Shadows::ALL.into_iter().find(|s| s.key() == value) {
                    self.shadows = s;
                }
            }
            "gfx_lamp_shadows" => self.lamp_shadows = on,
            "gfx_interior_lights" => self.interior_lights = on,
            "gfx_ssao" => self.ssao = on,
            "gfx_bloom" => self.bloom = on,
            "gfx_antialias" => self.antialias = on,
            "gfx_vegetation" => {
                if let Ok(p) = value.parse::<u8>()
                    && [40, 70, 100].contains(&p)
                {
                    self.vegetation = p;
                }
            }
            "gfx_particles" => {
                if let Ok(p) = value.parse::<u8>()
                    && [0, 50, 100].contains(&p)
                {
                    self.particles = p;
                }
            }
            "gfx_far_anim_cull" => self.far_anim_cull = on,
            "gfx_waves" => self.waves = on,
            "gfx_small_shadows" => self.small_shadows = on,
            "gfx_grass_distance" => {
                if let Ok(d) = value.parse::<u16>()
                    && Self::GRASS_DISTANCES.contains(&d)
                {
                    self.grass_distance = d;
                }
            }
            "gfx_reduced_textures" => self.reduced_textures = on,
            "gfx_render_scale" => {
                if let Ok(p) = value.parse::<u8>()
                    && Self::RENDER_SCALES.contains(&p)
                {
                    self.render_scale = p;
                }
            }
            _ => {}
        }
    }
}

impl Default for GfxOptions {
    fn default() -> Self {
        Self::HIGH
    }
}

/// Limiti di FPS proposti (0 = illimitati).
pub const FPS_LIMITS: [u16; 8] = [0, 30, 60, 90, 120, 144, 165, 240];

/// Frequenza di aggiornamento: fuori dai preset di qualità.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct FpsOptions {
    pub vsync: bool,
    /// Limite in FPS (0 = illimitati).
    pub limit: u16,
}

impl Default for FpsOptions {
    /// VSync acceso: senza, la scheda video disegna più fotogrammi che può e resta sempre a pieno
    /// carico (ventole al massimo, calore, frequenze che calano col tempo). Chi lo vuole spento lo
    /// sceglie nel menu.
    fn default() -> Self {
        Self {
            vsync: true,
            limit: 0,
        }
    }
}

impl FpsOptions {
    pub fn to_lines(self) -> String {
        format!(
            "fps_vsync={}\nfps_limit={}\n",
            u8::from(self.vsync),
            self.limit
        )
    }

    pub fn read_line(&mut self, line: &str) {
        let Some((key, value)) = line.trim().split_once('=') else {
            return;
        };
        match key.trim() {
            "fps_vsync" => self.vsync = value.trim() != "0",
            "fps_limit" => {
                if let Ok(v) = value.trim().parse::<u16>()
                    && FPS_LIMITS.contains(&v)
                {
                    self.limit = v;
                }
            }
            _ => {}
        }
    }
}

/// Durata di un fotogramma al limite dato (`None` = illimitati).
pub fn frame_period(limit: u16) -> Option<Duration> {
    (limit > 0).then(|| Duration::from_secs_f64(1.0 / limit as f64))
}

/// Prossimo istante di fine fotogramma: a passi regolari, così la media resta esatta; dopo un
/// fotogramma molto lento si riparte da adesso, senza inseguire il ritardo.
pub fn next_deadline(previous: Instant, now: Instant, period: Duration) -> Instant {
    let next = previous + period;
    if now > next + period { now } else { next }
}

/// Sistema: applica il VSync quando cambia.
pub fn apply_present_mode(
    settings: Res<AudioSettings>,
    mut windows: Query<&mut Window, With<PrimaryWindow>>,
) {
    let mode = if settings.fps.vsync {
        PresentMode::AutoVsync
    } else {
        PresentMode::AutoNoVsync
    };
    if let Ok(mut w) = windows.single_mut()
        && w.present_mode != mode
    {
        w.present_mode = mode;
        info!("[GRAFICA] VSync: {}", settings.fps.vsync);
    }
}

/// Sistema (fine del fotogramma): attende quanto serve a rispettare il limite di FPS.
pub fn limit_frame_rate(settings: Res<AudioSettings>, mut deadline: Local<Option<Instant>>) {
    let Some(period) = frame_period(settings.fps.limit) else {
        *deadline = None;
        return;
    };
    let now = Instant::now();
    let target = next_deadline(deadline.unwrap_or(now), now, period);
    // Sleep per la parte lunga, attesa attiva per gli ultimi 2 ms: il limite resta preciso.
    let margin = Duration::from_millis(2);
    let wait = target.saturating_duration_since(now);
    if wait > margin {
        std::thread::sleep(wait - margin);
    }
    while Instant::now() < target {
        std::hint::spin_loop();
    }
    *deadline = Some(target);
}

/// Sistema: applica le opzioni quando cambiano, o quando un reset ha ricreato il sole.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn apply_graphics(
    mut commands: Commands,
    settings: Res<AudioSettings>,
    mut shadow_map: ResMut<DirectionalLightShadowMap>,
    mut point_map: ResMut<bevy::light::PointLightShadowMap>,
    cameras: Query<Entity, With<Camera3d>>,
    mut suns: Query<(&mut DirectionalLight, &mut CascadeShadowConfig), With<Sun>>,
    fresh: Query<(), Added<Sun>>,
    mut last: Local<Option<GfxOptions>>,
) {
    let gfx = settings.gfx;
    if *last == Some(gfx) && fresh.is_empty() {
        return;
    }
    *last = Some(gfx);
    let (mut cascades, mut size, mut distance) = gfx.shadows.params();
    // Fase 5, solo per le misure: `PLANET_ONE_OMBRE=cascate,mappa,distanza` sostituisce il preset.
    if let Ok(v) = std::env::var("PLANET_ONE_OMBRE") {
        let p: Vec<f32> = v.split(',').filter_map(|x| x.trim().parse().ok()).collect();
        if let [c, m, d] = p[..] {
            (cascades, size, distance) = (c as usize, m as usize, d);
            info!(
                "[GRAFICA] ombre del sole per la prova: {cascades} cascate, {size}, {distance} m"
            );
        }
    }
    // `PLANET_ONE_MAPPA_PUNTI=n` (solo misure, Fase 5): il lato della mappa d'ombra delle luci
    // puntiformi (sei facce per luce).
    if let Some(n) = std::env::var("PLANET_ONE_MAPPA_PUNTI")
        .ok()
        .and_then(|v| v.trim().parse::<usize>().ok())
        && point_map.size != n
    {
        point_map.size = n;
    }
    if shadow_map.size != size {
        shadow_map.size = size;
    }
    let contact_shadows = gfx.ssao
        && matches!(gfx.shadows, Shadows::High | Shadows::Medium)
        && cascades > 0
        && !optimization_off("ombre-contatto");
    for (mut light, mut config) in &mut suns {
        // `PLANET_ONE_OMBRE=0,…` (solo misure): il sole senza ombre, le luci puntiformi come prima.
        light.shadow_maps_enabled = gfx.shadows != Shadows::Off && cascades > 0;
        light.contact_shadows_enabled = contact_shadows;
        light.shadow_depth_bias = 0.03;
        light.shadow_normal_bias = 1.8;
        let cascades = cascades.max(1);
        *config = CascadeShadowConfigBuilder {
            num_cascades: cascades,
            minimum_distance: 0.35,
            first_cascade_far_bound: (distance / 15.0).max(4.5),
            maximum_distance: distance,
            overlap_proportion: 0.22,
        }
        .build();
    }
    for cam in &cameras {
        let mut c = commands.entity(cam);
        let filter = match gfx.shadows {
            Shadows::High | Shadows::Medium => ShadowFilteringMethod::Gaussian,
            _ => ShadowFilteringMethod::Hardware2x2,
        };
        c.insert(filter);
        if gfx.ssao {
            c.insert(ScreenSpaceAmbientOcclusion {
                quality_level: ScreenSpaceAmbientOcclusionQualityLevel::High,
                radius: if gfx.shadows == Shadows::High {
                    0.82
                } else {
                    0.7285
                },
                constant_object_thickness: 0.22,
            });
        } else {
            c.remove::<ScreenSpaceAmbientOcclusion>();
        }
        if contact_shadows {
            c.insert(ContactShadows {
                linear_steps: if gfx.shadows == Shadows::High { 16 } else { 14 },
                thickness: 0.12,
                length: 0.36,
            });
        } else {
            c.remove::<ContactShadows>();
        }
        if gfx.bloom {
            c.insert(Bloom {
                intensity: 0.11,
                ..Bloom::NATURAL
            });
        } else {
            c.remove::<Bloom>();
        }
        if gfx.antialias {
            c.insert(Smaa {
                preset: if gfx.shadows == Shadows::High {
                    SmaaPreset::Ultra
                } else {
                    SmaaPreset::High
                },
            });
        } else {
            c.remove::<Smaa>();
        }
        if (gfx.antialias || gfx.render_scale < 100) && !optimization_off("nitidezza") {
            c.insert(ContrastAdaptiveSharpening {
                enabled: true,
                sharpening_strength: if gfx.render_scale < 100 { 0.42 } else { 0.24 },
                denoise: false,
            });
        } else {
            c.remove::<ContrastAdaptiveSharpening>();
        }
    }
    info!("[GRAFICA] opzioni applicate: {gfx:?}");
    crate::perf::event(crate::perf::Event::Graphics, "opzioni applicate");
}

/// Schede che vogliono la grafica leggera: integrate nella CPU (Intel, AMD) o senza GPU vera
/// (rendering software). `kind` è il nome del tipo di scheda di wgpu (ADR 0057).
pub fn wants_light_preset(kind: &str) -> bool {
    matches!(kind, "IntegratedGpu" | "Cpu")
}

/// Sistema (prima dello startup, prima di caricare le texture): su una scheda integrata, se la
/// grafica non è mai stata scelta, propone il preset «Integrata». Una scelta salvata non si tocca.
pub fn pick_preset_for_adapter(
    info: Option<Res<bevy::render::renderer::RenderAdapterInfo>>,
    mut settings: ResMut<AudioSettings>,
) {
    if let Some(info) = info {
        let kind = format!("{:?}", info.device_type);
        let choice = if settings.gfx_chosen {
            "grafica già scelta"
        } else if wants_light_preset(&kind) {
            settings.gfx = GfxOptions::INTEGRATED;
            "preset Integrata"
        } else {
            "preset Alta"
        };
        info!("[GRAFICA] scheda: {} ({kind}) → {choice}", info.name);
    }
    crate::pbr::set_reduced_textures(settings.gfx.reduced_textures);
}

/// Scheda Video: solo aspetto visivo.
pub fn graphics_ui(ui: &mut egui::Ui, audio: &mut AudioSettings) {
    ui.label("Solo aspetto visivo: non cambiano il gioco.");
    ui.separator();
    let mut gfx = audio.gfx;
    ui.horizontal(|ui| {
        ui.label("Preset:");
        for (name, preset) in [
            ("Alta", GfxOptions::HIGH),
            ("Media", GfxOptions::MEDIUM),
            ("Bassa", GfxOptions::LOW),
            ("Integrata", GfxOptions::INTEGRATED),
        ] {
            if ui.selectable_label(gfx == preset, name).clicked() {
                gfx = preset;
            }
        }
    });
    ui.separator();
    ui.horizontal(|ui| {
        ui.label("Ombre:");
        for s in Shadows::ALL {
            if ui.selectable_label(gfx.shadows == s, s.name()).clicked() {
                gfx.shadows = s;
            }
        }
    });
    ui.checkbox(&mut gfx.lamp_shadows, "Ombre dei lampioni");
    ui.checkbox(&mut gfx.small_shadows, "Ombre di stufa, lumi e lanterne");
    ui.checkbox(&mut gfx.interior_lights, "Luci negli edifici");
    ui.checkbox(&mut gfx.ssao, "Occlusione ambientale");
    ui.checkbox(&mut gfx.bloom, "Bagliore delle luci");
    ui.checkbox(&mut gfx.antialias, "Antialiasing");
    ui.horizontal(|ui| {
        ui.label("Particelle (pioggia, neve, foglie):");
        for p in [100u8, 50, 0] {
            let label = if p == 0 {
                "Spente".to_string()
            } else {
                format!("{p}%")
            };
            if ui.selectable_label(gfx.particles == p, label).clicked() {
                gfx.particles = p;
            }
        }
    });
    ui.checkbox(&mut gfx.far_anim_cull, "Ferma le animazioni lontane");
    ui.checkbox(&mut gfx.waves, "Onde e schiuma sull'acqua");
    ui.horizontal(|ui| {
        ui.label("Densità vegetazione:");
        for p in [100u8, 70, 40] {
            if ui
                .selectable_label(gfx.vegetation == p, format!("{p}%"))
                .clicked()
            {
                gfx.vegetation = p;
            }
        }
    });
    ui.horizontal(|ui| {
        ui.label("Erba, fiori e cespugli:");
        for d in GfxOptions::GRASS_DISTANCES {
            let label = if d == 0 {
                "Normali".to_string()
            } else {
                format!("Vicini ({d} m)")
            };
            if ui
                .selectable_label(gfx.grass_distance == d, label)
                .clicked()
            {
                gfx.grass_distance = d;
            }
        }
    });
    ui.checkbox(
        &mut gfx.reduced_textures,
        "Texture ridotte (al prossimo avvio)",
    );
    ui.horizontal(|ui| {
        ui.label("Risoluzione della scena:");
        for p in GfxOptions::RENDER_SCALES {
            if ui
                .selectable_label(gfx.render_scale == p, format!("{p}%"))
                .clicked()
            {
                gfx.render_scale = p;
            }
        }
    })
    .response
    .on_hover_text("Sotto il 100% la scena si disegna più piccola e si ingrandisce: interfaccia e mappa restano nitide.");
    ui.separator();
    let mut fps = audio.fps;
    ui.checkbox(&mut fps.vsync, "VSync (FPS legati al monitor)");
    ui.horizontal_wrapped(|ui| {
        ui.label("Limite FPS:");
        for limit in FPS_LIMITS {
            let label = if limit == 0 {
                "Illimitati".to_string()
            } else {
                limit.to_string()
            };
            if ui.selectable_label(fps.limit == limit, label).clicked() {
                fps.limit = limit;
            }
        }
    });
    if fps != audio.fps {
        audio.fps = fps;
        audio.dirty = true;
    }
    if gfx != audio.gfx {
        audio.gfx = gfx;
        audio.dirty = true;
    }
}

/// Una luce puntiforme che può fare ombra: chi la gestisce (lampioni, luci degli edifici, stufa,
/// lanterne) dice solo se la *vorrebbe*; [`budget_point_shadows`] la accende davvero solo alle più
/// vicine. Ogni ombra di una luce puntiforme è un cubo di sei facce: con 50-60 luci che la
/// volevano tutte, di sera la VRAM saliva di circa 1,4 GB e gli FPS crollavano (segnalazione
/// 2026-11-19_22-17-36, copione `zz-lunga-sessione`).
#[derive(Component, Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct ShadowWanted(pub bool);

impl ShadowWanted {
    /// Scrive solo se cambia, per non segnare la componente come cambiata a ogni fotogramma.
    pub fn set(&mut self, on: bool) {
        if self.0 != on {
            self.0 = on;
        }
    }
}

/// Quante luci puntiformi fanno ombra insieme, secondo la qualità delle ombre.
///
/// Fase 5 (2026-12-01): ogni luce con ombra ridisegna la scena sei volte, una per faccia del cubo,
/// ed era la voce più cara del gioco (senza, il paese di sera passava da 82 a 147 FPS sulla RTX
/// 3080 Ti). Prima erano 1, 2, 3, 4 luci entro 30 m; ora l'ombra la fa solo la luce più vicina nel
/// Medio, due nell'Alto, nessuna nel Basso e nell'Integrata (vedi [`point_shadow_range`]).
pub fn point_shadow_budget(shadows: Shadows) -> usize {
    match shadows {
        Shadows::Off | Shadows::Minimal | Shadows::Low => 0,
        Shadows::Medium => 1,
        Shadows::High => 2,
    }
}

/// Oltre questa distanza dalla camera una luce puntiforme non fa ombra: 12 m nel Medio (prima 30),
/// 20 m nell'Alto. `PLANET_ONE_RAGGIO_PUNTI` la cambia per le misure.
pub fn point_shadow_range(shadows: Shadows) -> f32 {
    static OVERRIDE: std::sync::OnceLock<Option<f32>> = std::sync::OnceLock::new();
    let over = *OVERRIDE.get_or_init(|| {
        std::env::var("PLANET_ONE_RAGGIO_PUNTI")
            .ok()
            .and_then(|v| v.trim().parse().ok())
    });
    over.unwrap_or(match shadows {
        Shadows::High => 20.0,
        _ => 12.0,
    })
}

/// Sceglie le luci che fanno ombra: tra quelle che la vogliono, accese e visibili entro
/// [`point_shadow_range`], solo le [`point_shadow_budget`] più vicine alla camera. Ricalcola
/// quattro volte al secondo, così le ombre non si accendono e spengono a ogni passo.
pub fn budget_point_shadows(
    time: Res<Time>,
    settings: Res<AudioSettings>,
    cameras: Query<&GlobalTransform, With<Camera3d>>,
    mut lights: Query<(
        Entity,
        &mut PointLight,
        &ShadowWanted,
        &GlobalTransform,
        &InheritedVisibility,
    )>,
    mut timer: Local<f32>,
    mut picks: Local<Vec<(f32, Entity)>>,
) {
    *timer -= time.delta_secs();
    if *timer > 0.0 && !settings.is_changed() {
        return;
    }
    *timer = 0.25;
    let Some(cam) = cameras.iter().next().map(GlobalTransform::translation) else {
        return;
    };
    picks.clear();
    let range = point_shadow_range(settings.gfx.shadows);
    picks.extend(lights.iter().filter_map(|(e, l, want, t, vis)| {
        let d = t.translation().distance(cam);
        (want.0 && vis.get() && l.intensity > 1.0 && d <= range).then_some((d, e))
    }));
    picks.sort_by(|a, b| a.0.total_cmp(&b.0));
    // `PLANET_ONE_OMBRE_PUNTI=n` (solo misure, Fase 5): quante luci puntiformi fanno ombra.
    let explicit_budget = std::env::var("PLANET_ONE_OMBRE_PUNTI")
        .ok()
        .and_then(|v| v.trim().parse().ok());
    let explicit_range = std::env::var("PLANET_ONE_RAGGIO_PUNTI")
        .ok()
        .and_then(|v| v.trim().parse::<f32>().ok())
        .is_some();
    let budget = explicit_budget.unwrap_or_else(|| point_shadow_budget(settings.gfx.shadows));
    picks.truncate(budget);
    // Nel preset Alto la seconda luce con ombra (sei viste extra) si accende solo quando è
    // vicinissima alla camera (es. lanterna o lume tenuto in prima persona accanto a una lampada,
    // entro 2,2 m): così il lampadario del piano di sopra oltre il solaio o un secondo lampione in
    // fondo alla piazza non sprecano sei viste CPU (ADR 0073).
    if explicit_budget.is_none() && !explicit_range && picks.len() > 1 {
        picks.retain({
            let mut idx = 0usize;
            move |(d, _)| {
                let keep = idx == 0 || *d <= 2.2;
                idx += 1;
                keep
            }
        });
    }
    for (e, mut l, ..) in &mut lights {
        let on = picks.iter().any(|(_, p)| *p == e);
        if l.shadow_maps_enabled != on {
            l.shadow_maps_enabled = on;
        }
    }
}

/// Luci con una mesh che il frustum può ancora scartare.
type CulledLitMesh = (
    With<PointLight>,
    With<Mesh3d>,
    Without<bevy::camera::visibility::NoFrustumCulling>,
);

/// Una luce puntiforme sulla stessa entità di una mesh (sfera di luce, dardi, lanterne) si accende
/// solo se quell'entità è visibile, e la visibilità la decide il riquadro della mesh: in prima
/// persona la sfera di luce sta appena sopra gli occhi e, girando lo sguardo, la sua pallina usciva
/// dall'inquadratura e la luce si spegneva (segnalazioni 2026-11-18_22-57-56, 2026-11-19_21-15-51,
/// 21-18-35; copione `b4-sfera`). Queste entità non si scartano più per il frustum: le mesh sono
/// piccole, il costo è nullo.
fn keep_lit_meshes_visible(mut commands: Commands, lit: Query<Entity, CulledLitMesh>) {
    for e in &lit {
        commands
            .entity(e)
            .insert(bevy::camera::visibility::NoFrustumCulling);
    }
}

/// Fase 5: un'ottimizzazione si può spegnere per confrontare prima e dopo nello stesso eseguibile,
/// con `PLANET_ONE_SENZA=nome,nome` (`scripts/misura_fps.sh` alterna le corse con e senza).
pub fn optimization_off(name: &str) -> bool {
    static OFF: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
    OFF.get_or_init(|| {
        std::env::var("PLANET_ONE_SENZA")
            .unwrap_or_default()
            .split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect()
    })
    .iter()
    .any(|o| o == name)
}

/// Mesh dell'arredamento interno di un edificio (`buildings::Building::inner`), nascosta da
/// [`hide_far_interiors`] quando la camera è lontana.
#[derive(Component)]
pub struct InnerMesh;

/// Distanza dal centro dell'edificio oltre la quale l'arredamento interno non si disegna.
pub fn interior_range() -> f32 {
    static R: std::sync::OnceLock<f32> = std::sync::OnceLock::new();
    *R.get_or_init(|| {
        std::env::var("PLANET_ONE_RAGGIO_INTERNI")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(30.0)
    })
}

/// Fase 5: mobili, scale e oggetti dentro le case erano nella stessa mesh dei muri, e si
/// disegnavano (anche nelle mappe d'ombra) per ogni casa del paese, pure da lontano e da fuori.
/// Ora stanno in mesh a parte, nascoste quando la camera è oltre [`interior_range`] dal centro
/// dell'edificio: da lì, attraverso una finestra o una porta, non si distinguono.
fn hide_far_interiors(
    cameras: Query<&GlobalTransform, With<Camera3d>>,
    mut inner: Query<(&GlobalTransform, &mut Visibility), With<InnerMesh>>,
) {
    let Some(cam) = cameras.iter().next().map(|t| t.translation()) else {
        return;
    };
    let range = interior_range();
    for (t, mut vis) in &mut inner {
        let want = if t.translation().distance(cam) > range {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        };
        vis.set_if_neq(want);
    }
}

/// Una luce puntiforme nascosta da [`hide_dark_lights`] perché spenta.
#[derive(Component)]
pub struct DarkHidden;

/// Fase 5: una luce spenta (intensità zero, per esempio un lampione di giorno) resta una luce
/// visibile, e il render la estrae, la mette nei cluster e la fa calcolare allo shader per ogni
/// pixel. Nel paese di giorno erano 36 lampioni spenti su 55 luci visibili. Qui la si nasconde
/// finché resta spenta, e torna visibile appena si riaccende. Si toccano solo le luci nascoste da qui
/// (`DarkHidden`): quelle che altri nascondono apposta (le luci degli interni) restano come sono. Si
/// saltano le luci con una mesh o dei figli (nasconderle toglierebbe anche la fiamma o il corpo) e
/// quelle che fanno ancora ombra (vedi [`keep_shadow_lights_extracted`]).
#[allow(clippy::type_complexity)]
fn hide_dark_lights(
    mut commands: Commands,
    mut lights: Query<
        (Entity, &PointLight, &mut Visibility, Has<DarkHidden>),
        (Without<Mesh3d>, Without<Children>),
    >,
) {
    for (e, light, mut vis, hidden) in &mut lights {
        let dark = light.intensity <= 0.0 && !light.shadow_maps_enabled;
        if dark && !hidden && *vis != Visibility::Hidden {
            *vis = Visibility::Hidden;
            commands.entity(e).insert(DarkHidden);
        } else if !dark && hidden {
            *vis = Visibility::Inherited;
            commands.entity(e).remove::<DarkHidden>();
        }
    }
}

/// Aggira un difetto di Bevy 0.20.1: `extract_lights` considera solo le luci cambiate in questo
/// fotogramma e toglie le liste di visibilità delle ombre a tutte le altre, mentre le viste delle
/// facce esistono ancora e vanno in panic («Failed to get point light visible entities»).
/// Segnare ogni luce con ombre come cambiata a ogni fotogramma evita il panic.
fn keep_shadow_lights_extracted(mut lights: Query<&mut PointLight>) {
    for mut light in &mut lights {
        if light.shadow_maps_enabled {
            light.set_changed();
        }
    }
}

/// Aggira un altro difetto di Bevy 0.20.1, nel mondo del render: una luce puntiforme o spot che fa
/// ombra ha sei viste (una per faccia del cubo; una sola per lo spot). Quando la luce esce dalla
/// vista della camera, `extract_lights` le toglie `ExtractedPointLight` e `prepare_lights`, che
/// guarda solo le luci estratte, non toglie più quelle viste: restano finché la luce esiste, cioè
/// fino al viaggio che rifà la scena. Ogni luce che per un momento aveva fatto ombra lasciava così
/// sei viste in più, e il render le ripassava tutte a ogni fotogramma: nella prova su Windows del
/// 2026-11-28 le viste sono salite da 6 a 54 e i tick del render da 849 a 2860, con gli FPS a 2K da
/// 165 a 80; dopo il viaggio sono tornate a 6. Qui si tolgono le viste delle luci che non sono più
/// estratte o non fanno più ombra; se la luce torna a fare ombra, `prepare_lights` le ricrea.
fn drop_stale_light_views(
    mut commands: Commands,
    mut lights: Query<(
        &mut bevy::pbr::PointAndSpotLightViewEntities,
        Option<&bevy::pbr::ExtractedPointLight>,
    )>,
) {
    for (mut views, light) in &mut lights {
        if views.is_empty() || light.is_some_and(|l| l.shadow_maps_enabled) {
            continue;
        }
        for view in views.drain(..) {
            if let Ok(mut view) = commands.get_entity(view) {
                view.despawn();
            }
        }
    }
}

pub fn plugin(app: &mut App) {
    if let Some(render) = app.get_sub_app_mut(bevy::render::RenderApp) {
        render.add_systems(
            bevy::render::Render,
            drop_stale_light_views
                .in_set(bevy::render::RenderSystems::CreateViews)
                .before(bevy::pbr::prepare_lights),
        );
    }
    app.add_systems(PreStartup, pick_preset_for_adapter)
        .add_systems(
            Update,
            (
                apply_graphics,
                apply_present_mode,
                budget_point_shadows,
                keep_lit_meshes_visible,
                keep_shadow_lights_extracted.after(budget_point_shadows),
                hide_dark_lights
                    .after(budget_point_shadows)
                    .run_if(|| !optimization_off("luci-spente")),
                hide_far_interiors.run_if(|| !optimization_off("interni-lontani")),
            ),
        )
        .add_systems(Last, limit_frame_rate);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_get_lighter() {
        let side = |g: GfxOptions| g.shadows.params().1;
        assert!(side(GfxOptions::HIGH) > side(GfxOptions::MEDIUM));
        assert!(side(GfxOptions::MEDIUM) > side(GfxOptions::LOW));
        const { assert!(GfxOptions::HIGH.ssao && !GfxOptions::LOW.ssao) };
    }

    #[test]
    fn options_survive_the_settings_file() {
        let original = GfxOptions {
            shadows: Shadows::Off,
            lamp_shadows: false,
            interior_lights: false,
            ssao: false,
            bloom: true,
            antialias: false,
            particles: 0,
            far_anim_cull: false,
            waves: false,
            vegetation: 40,
            small_shadows: false,
            grass_distance: 30,
            reduced_textures: true,
            render_scale: 50,
        };
        let mut read = GfxOptions::HIGH;
        for line in original.to_lines().lines() {
            read.read_line(line);
        }
        assert_eq!(read, original);
    }

    #[test]
    fn integrated_preset_survives_the_settings_file() {
        let mut read = GfxOptions::HIGH;
        for line in GfxOptions::INTEGRATED.to_lines().lines() {
            read.read_line(line);
        }
        assert_eq!(read, GfxOptions::INTEGRATED);
    }

    #[test]
    fn old_settings_files_keep_todays_graphics() {
        // Un file scritto prima dell'ADR 0057 non ha le chiavi nuove: restano i valori di oggi.
        for preset in [GfxOptions::HIGH, GfxOptions::MEDIUM, GfxOptions::LOW] {
            assert!(preset.small_shadows);
            assert_eq!(preset.grass_distance, 0);
            assert!(!preset.reduced_textures);
            assert_eq!(preset.render_scale, 100);
        }
        assert_eq!(GfxOptions::default(), GfxOptions::HIGH);
    }

    #[test]
    fn only_integrated_and_software_adapters_get_the_light_preset() {
        assert!(wants_light_preset("IntegratedGpu"));
        assert!(wants_light_preset("Cpu"));
        for kind in ["DiscreteGpu", "VirtualGpu", "Other"] {
            assert!(!wants_light_preset(kind), "{kind}");
        }
    }

    #[test]
    fn integrated_preset_is_the_lightest() {
        let g = GfxOptions::INTEGRATED;
        let low = GfxOptions::LOW;
        assert_eq!(g.shadows, Shadows::Off);
        assert!(g.shadows.params().0 < low.shadows.params().0);
        assert!(g.shadows.params().2 < low.shadows.params().2);
        assert!(!g.ssao && !g.bloom && !g.antialias && !g.small_shadows);
        assert!(g.vegetation <= low.vegetation && g.particles <= low.particles);
    }

    #[test]
    fn invalid_settings_lines_are_ignored() {
        let mut g = GfxOptions::HIGH;
        for line in [
            "gfx_shadows=boh",
            "gfx_particles=33",
            "gfx_grass_distance=7",
            "gfx_render_scale=60",
            "altro=1",
            "senza uguale",
        ] {
            g.read_line(line);
        }
        assert_eq!(g, GfxOptions::HIGH);
    }

    #[test]
    fn deadlines_keep_a_regular_pace_and_skip_long_stalls() {
        assert_eq!(frame_period(0), None);
        let period = frame_period(100).unwrap();
        let start = Instant::now();
        let early = start + Duration::from_millis(4);
        assert_eq!(next_deadline(start, early, period), start + period);
        let stalled = start + Duration::from_millis(50);
        assert_eq!(next_deadline(start, stalled, period), stalled);
    }

    #[test]
    fn fps_options_survive_the_settings_file() {
        let original = FpsOptions {
            vsync: true,
            limit: 144,
        };
        let mut read = FpsOptions::default();
        for line in original.to_lines().lines() {
            read.read_line(line);
        }
        assert_eq!(read, original);
        read.read_line("fps_limit=77");
        assert_eq!(read.limit, 144);
    }
}
