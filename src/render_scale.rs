//! Scala di rendering nativa in OneEngine (ADR 0058):
//!
//! Il renderer Forward+ HDR di OneEngine scala direttamente il framebuffer 3D interno (`Rgba16Float`
//! e `Depth32Float`) a `render_scale` (`100% / 75% / 50%`) ed esegue l'upscaling con Contrast Adaptive
//! Sharpening (CAS) nel pass di composizione finale, mantenendo l'interfaccia `egui` e la mappa (M)
//! sempre al 100% della risoluzione nativa della finestra, senza bisogno di camere secondarie.

use crate::AppState;
use crate::audio::AudioSettings;
use one_engine::prelude::*;

/// Misura dell'immagine per una finestra di `physical` pixel a `percent`%.
#[cfg_attr(not(test), allow(dead_code))]
pub fn scaled_size(physical: UVec2, percent: u8) -> UVec2 {
    let f = f32::from(percent.clamp(1, 100)) / 100.0;
    UVec2::new(
        ((physical.x as f32 * f).round() as u32).max(1),
        ((physical.y as f32 * f).round() as u32).max(1),
    )
}

fn apply_render_scale(
    settings: Res<AudioSettings>,
    state: Res<State<AppState>>,
    mut atmo: Option<ResMut<AtmosphereRenderSettings>>,
    mut last_percent: Local<u8>,
) {
    let percent = if *state.get() == AppState::Map || crate::devtools::headless() {
        100
    } else {
        settings.gfx.render_scale.clamp(25, 100)
    };
    if let Some(ref mut a) = atmo {
        a.render_scale = f32::from(percent) / 100.0;
    }
    if *last_percent != percent {
        if *last_percent != 0 {
            info!("[GRAFICA] scala di rendering: {percent}%");
        }
        *last_percent = percent;
    }
}

pub fn plugin(app: &mut App) {
    app.add_systems(First, apply_render_scale);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scaled_size_follows_the_percentage() {
        let full = UVec2::new(1920, 1080);
        assert_eq!(scaled_size(full, 100), full);
        assert_eq!(scaled_size(full, 75), UVec2::new(1440, 810));
        assert_eq!(scaled_size(full, 50), UVec2::new(960, 540));
        assert_eq!(scaled_size(UVec2::new(1, 1), 50), UVec2::new(1, 1));
    }
}
