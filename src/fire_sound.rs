//! Il suono del fuoco e i lamenti di chi ci finisce dentro (segnalazioni 2026-11-28_20-30-19 e
//! 20-21-54):
//! - falò, focolari accesi e il braciere del faro crepitano (`ambience::synth_fire`, sintetizzato in
//!   locale), con un suono posizionale solo vicino al giocatore;
//! - chi si scotta dice «ahi», «oooh», «caldo caldo», «brucia»…: clip di Piper con la voce del
//!   giocatore (profilo «Giocatore», `scripts/gen_voci_giocatore.py`).

use one_engine::audio::{AudioSinkPlayback, SpatialAudioSink, Volume};
use one_engine::prelude::*;
use std::sync::Mutex;

/// Le esclamazioni del giocatore che si scotta, come i file in `assets/audio/voci/giocatore/`.
pub const PAIN_LINES: [&str; 6] = ["ahi", "ahia", "oooh", "caldo-caldo", "brucia", "scotta"];
/// Quelle di chi viene colpito in combattimento (bandito, freccia, guardia).
pub const HIT_LINES: [&str; 6] = ["ahi", "ahia", "oooh", "argh", "accidenti", "uff"];
/// Secondi fra un lamento e l'altro, finché si resta nel fuoco.
const PAIN_EVERY: f32 = 1.8;
/// Oltre questa distanza (m) un fuoco non ha il suo suono: i focolari del paese sono tanti.
const CRACKLE_NEAR: f32 = 9.0;
/// Un po' di margine prima di spegnerlo, per non accenderlo e spegnerlo sul confine.
const CRACKLE_FAR: f32 = 11.0;
/// Portata maggiore per il grande braciere del faro.
const BEACON_NEAR: f32 = 13.0;
const BEACON_FAR: f32 = 15.0;

#[derive(Resource)]
struct FireSounds {
    crackle: Handle<AudioSource>,
    pain: Vec<Handle<AudioSource>>,
    hit: Vec<Handle<AudioSource>>,
}

/// Il fuoco ha il suo crepitio: l'entità del suono.
#[derive(Component)]
struct Crackling(Entity);

/// Che cosa ha fatto male: il fuoco o un colpo.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Pain {
    Burn,
    Hit,
}

static OUCH: Mutex<Option<Pain>> = Mutex::new(None);

/// Il giocatore si è scottato: dirà qualcosa (al più uno ogni `PAIN_EVERY` secondi).
pub fn ouch() {
    if let Ok(mut o) = OUCH.lock() {
        *o = Some(Pain::Burn);
    }
}

/// Il giocatore è stato colpito in combattimento: un lamento, con la stessa cadenza.
pub fn hurt() {
    if let Ok(mut o) = OUCH.lock() {
        o.get_or_insert(Pain::Hit);
    }
}

fn setup(
    mut commands: Commands,
    mut sources: ResMut<Assets<AudioSource>>,
    server: Res<AssetServer>,
) {
    commands.insert_resource(FireSounds {
        crackle: sources.add(AudioSource {
            bytes: crate::ambience::synth_fire().into(),
        }),
        pain: PAIN_LINES
            .iter()
            .map(|k| server.load(format!("audio/voci/giocatore/{k}.ogg")))
            .collect(),
        hit: HIT_LINES
            .iter()
            .map(|k| server.load(format!("audio/voci/giocatore/{k}.ogg")))
            .collect(),
    });
}

/// Sistema: i fuochi vicini crepitano con attenuazione quadratica e schermatura dei muri;
/// quelli lontani o spenti tacciono.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn crackle(
    mut commands: Commands,
    sounds: Res<FireSounds>,
    settings: Res<crate::audio::AudioSettings>,
    duck: Res<crate::audio::MusicDuck>,
    weather: Res<crate::weather::WeatherState>,
    player: Query<&GlobalTransform, With<crate::player::Player>>,
    fires: Query<
        (
            Entity,
            &GlobalTransform,
            Option<&crate::world_props::HearthFlame>,
            Option<&crate::world_props::LighthouseFlame>,
            Option<&InheritedVisibility>,
            Option<&Crackling>,
        ),
        Or<(
            With<crate::village_life::Campfire>,
            With<crate::world_props::HearthFlame>,
            With<crate::world_props::LighthouseFlame>,
            With<crate::forge::ForgeBed>,
        )>,
    >,
    states: Query<&crate::hut::PropState>,
    mut sinks: Query<&mut SpatialAudioSink>,
) {
    let Ok(me) = player.single() else {
        return;
    };
    let me = me.translation();
    let master = settings.ambient_volume * duck.level * crate::diving::muffle();
    for (e, at, hearth, beacon, seen, crackling) in &fires {
        // Del braciere del faro basta una fiamma (sono cinque).
        if beacon.is_some_and(|b| b.0 != 0.0) {
            continue;
        }
        let lit = match (hearth, beacon) {
            (Some(h), _) => states.get(h.state).is_ok_and(|s| s.on),
            (_, Some(_)) => seen.is_some_and(|v| v.get()),
            _ => true,
        };
        let d = at.translation().distance(me);
        let (near_r, far_r, base_gain) = if beacon.is_some() {
            (BEACON_NEAR, BEACON_FAR, 0.34)
        } else if hearth.is_some() {
            (7.5, 9.0, 0.24)
        } else {
            (CRACKLE_NEAR, CRACKLE_FAR, 0.28)
        };
        let wall_muffle = if hearth.is_some() {
            // Un focolare interno non attraversa i muri esterni della casa.
            0.06 + 0.94 * weather.sheltered
        } else {
            // Un falò all'aperto si attutisce dentro casa.
            1.0 - 0.82 * weather.sheltered
        };
        let falloff = (1.0 - d / near_r).clamp(0.0, 1.0).powi(2);
        let vol = master * base_gain * falloff * wall_muffle;

        match crackling {
            None if lit && d < near_r => {
                let sound = commands
                    .spawn((
                        AudioPlayer::new(sounds.crackle.clone()),
                        crate::audio::spatial_loop(vol),
                        Transform::default(),
                    ))
                    .id();
                commands.entity(e).add_child(sound).insert(Crackling(sound));
                info!("[FUOCO] crepitio a {d:.1} m");
            }
            Some(c) if !lit || d > far_r => {
                if let Ok(mut s) = commands.get_entity(c.0) {
                    s.despawn();
                }
                commands.entity(e).remove::<Crackling>();
            }
            Some(c) => {
                if let Ok(mut sink) = sinks.get_mut(c.0) {
                    let target = Volume::Linear(vol * crate::audio::SPATIAL_GAIN);
                    if sink.volume() != target {
                        sink.set_volume(target);
                    }
                }
            }
            _ => {}
        }
    }
}

/// Sistema: un lamento a caso (mai lo stesso due volte di fila) quando il giocatore si scotta.
fn pain_voice(
    mut commands: Commands,
    time: Res<Time>,
    sounds: Res<FireSounds>,
    settings: Res<crate::audio::AudioSettings>,
    character: Res<crate::character::Character>,
    mut wait: Local<f32>,
    mut last: Local<usize>,
) {
    *wait -= time.delta_secs();
    let pain = OUCH.lock().ok().and_then(|mut o| o.take());
    let Some(pain) = pain else {
        return;
    };
    let (clips, names) = match pain {
        Pain::Burn => (&sounds.pain, &PAIN_LINES),
        Pain::Hit => (&sounds.hit, &HIT_LINES),
    };
    if *wait > 0.0 || clips.is_empty() {
        return;
    }
    *wait = PAIN_EVERY;
    let n = clips.len();
    let pick = (*last + 1 + (time.elapsed_secs() * 7.3) as usize % (n - 1).max(1)) % n;
    *last = pick;
    let speed = if character.sex == crate::character::Sex::Female {
        1.30
    } else {
        1.0
    };
    commands.spawn((
        AudioPlayer::new(clips[pick].clone()),
        PlaybackSettings::DESPAWN
            .with_volume(Volume::Linear(settings.voice_volume))
            .with_speed(speed),
    ));
    let tag = if pain == Pain::Burn {
        "FUOCO"
    } else {
        "COLPITO"
    };
    info!("[{tag}] il giocatore: «{}»", names[pick]);
}

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, setup)
        .add_systems(Update, (crackle, pain_voice));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Scrive il crepitio in `target/suoni/fuoco.wav`, da ascoltare:
    /// `cargo test write_fire_sample -- --ignored`.
    #[test]
    #[ignore]
    fn write_fire_sample() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/suoni");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("fuoco.wav"), crate::ambience::synth_fire()).unwrap();
    }

    #[test]
    fn every_pain_line_has_its_clip() {
        for k in PAIN_LINES.iter().chain(&HIT_LINES) {
            let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join(format!("assets/audio/voci/giocatore/{k}.ogg"));
            assert!(p.is_file(), "manca {}", p.display());
        }
    }
}
