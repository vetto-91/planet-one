//! Voci dei personaggi: clip OGG in `assets/audio/voci/<personaggio>/<ID>.ogg`.
//!
//! La mappa battuta → clip sta in `assets/quests/<quest>/voci.txt` (generata da
//! `scripts/export_voci.py`). Una battuta può avere più clip riprodotte in
//! sequenza (es. direzione + distanza del ladro). Una sola voce alla volta:
//! una nuova battuta interrompe la precedente.

use crate::audio::AudioSettings;
use crate::entities::DialogState;
use one_engine::audio::Volume;
use one_engine::prelude::*;
use std::collections::VecDeque;

/// Guadagno delle voci rispetto allo slider. Le clip arrivano già quasi al massimo
/// (picchi fra −3 e −0,8 dBFS): con 1,4 a volume pieno superavano 0 dBFS e saturavano.
/// Sopra la musica le tiene il ducking (`audio::DUCK_LEVEL`), non il guadagno.
/// Vale anche per la voce dell'IA (`ai::tts`).
pub const VOICE_GAIN: f32 = 0.85;
/// Altezza della bocca sopra l'origine di un personaggio (m).
const SPEAKER_MOUTH: f32 = 0.7;

/// Origine della voce: la voce di un dialogo si ferma alla chiusura del
/// dialogo, quella di un fumetto (congedo, battuta del ladro) no.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum VoiceKind {
    Dialog,
    Bark,
}

/// Nome dei clip delle prime battute di un abitante: `abitanti/<nome>-<n>` (`scripts/gen_voci_abitanti.py`).
pub fn greeting_clips(name: &str, count: usize) -> Vec<Vec<String>> {
    let slug = name.to_lowercase().replace(' ', "-");
    (1..=count)
        .map(|n| vec![format!("abitanti/{slug}-{n}")])
        .collect()
}

/// Voce Piper di un personaggio (`assets/audio/voci/profili.txt`, ADR 0069): la stessa per le clip
/// registrate e per la chat con la IA.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct VoiceProfile {
    pub name: String,
    /// Voce base di Piper (file `.onnx` senza estensione).
    pub voice: String,
    /// Altezza in semitoni (da −4 a +3).
    pub pitch: f32,
    /// `length_scale` di Piper (1 normale, più grande = più lenta).
    pub length: f32,
    pub noise_scale: f32,
    pub noise_w: f32,
    pub female: bool,
}

impl VoiceProfile {
    /// Fattore di frequenza dell'altezza: 2^(semitoni/12).
    pub fn pitch_factor(&self) -> f32 {
        2f32.powf(self.pitch / 12.0)
    }

    /// `length_scale` da passare a Piper: l'audio poi si dichiara più veloce del fattore d'altezza,
    /// quindi si genera più lento dello stesso fattore e la durata torna quella del profilo.
    pub fn piper_length(&self) -> f32 {
        self.length * self.pitch_factor()
    }

    /// Frequenza a cui dichiarare l'audio generato da una voce a `rate` Hz.
    pub fn declared_rate(&self, rate: u32) -> u32 {
        (rate as f32 * self.pitch_factor()).round() as u32
    }
}

/// Riga del file dei profili: `nome | voce | altezza | velocità | noise_scale | noise_w | genere`.
fn parse_profile(line: &str) -> Option<VoiceProfile> {
    let f: Vec<&str> = line.split('|').map(str::trim).collect();
    let [name, voice, pitch, length, ns, nw, sex] = f.as_slice() else {
        return None;
    };
    let num = |t: &str| t.replace(',', ".").replace('−', "-").parse::<f32>().ok();
    Some(VoiceProfile {
        name: name.to_string(),
        voice: voice.to_string(),
        pitch: num(pitch)?.clamp(-6.0, 6.0),
        length: num(length)?.clamp(0.5, 2.0),
        noise_scale: num(ns)?.clamp(0.0, 1.5),
        noise_w: num(nw)?.clamp(0.0, 1.5),
        female: match *sex {
            "f" => true,
            "m" => false,
            _ => return None,
        },
    })
}

pub fn parse_profiles(text: &str) -> Vec<VoiceProfile> {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .filter_map(parse_profile)
        .collect()
}

/// Tutti i profili: il file su disco (modificabile a mano), altrimenti la copia incorporata.
pub fn profiles() -> &'static [VoiceProfile] {
    static ALL: std::sync::OnceLock<Vec<VoiceProfile>> = std::sync::OnceLock::new();
    ALL.get_or_init(|| {
        let rel = "assets/audio/voci/profili.txt";
        let disk = [
            std::path::PathBuf::from(rel),
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(rel),
        ]
        .iter()
        .find_map(|p| std::fs::read_to_string(p).ok());
        let text = disk.unwrap_or_else(|| include_str!("../assets/audio/voci/profili.txt").into());
        parse_profiles(&text)
    })
}

/// Il profilo di voce del personaggio `name` (senza badare a maiuscole e spazi/trattini).
pub fn profile(name: &str) -> Option<&'static VoiceProfile> {
    let slug = |n: &str| n.trim().to_lowercase().replace(' ', "-");
    let want = slug(name);
    profiles().iter().find(|p| slug(&p.name) == want)
}

/// Profilo del personaggio, o una voce generica maschile per chi non ne ha (non dovrebbe capitare:
/// lo controlla un test).
pub fn profile_or_default(name: &str) -> VoiceProfile {
    profile(name).cloned().unwrap_or_else(|| VoiceProfile {
        name: name.to_string(),
        voice: "it_IT-riccardo-x_low".into(),
        pitch: 0.0,
        length: 1.0,
        noise_scale: 0.667,
        noise_w: 0.8,
        female: false,
    })
}

/// Un saluto di commiato detto dal personaggio con la sua voce: `congedo/<nome>-<n>`.
pub fn farewell_clip(name: &str, salt: u32) -> String {
    format!(
        "congedo/{}-{}",
        name.trim().to_lowercase().replace(' ', "-"),
        salt % FAREWELLS + 1
    )
}

/// FNV-1a a 64 bit: lo stesso hash di `scripts/gen_voci_prologo.py`.
pub fn fnv1a(text: &str) -> u64 {
    let mut h: u64 = 0xCBF2_9CE4_8422_2325;
    for b in text.as_bytes() {
        h ^= u64::from(*b);
        h = h.wrapping_mul(0x0100_0000_01B3);
    }
    h
}

/// Clip della battuta `line` (testo del file, con `{nome}`) detta da `speaker`:
/// `prologo/<abitante>-<hash>` (ADR 0050). Vuota se la clip non è stata generata.
pub fn line_clip(speaker: &str, line: &str) -> Vec<String> {
    let name = format!(
        "prologo/{}-{:016x}",
        speaker.to_lowercase().replace(' ', "-"),
        fnv1a(line.trim())
    );
    if clip_exists(&name) {
        vec![name]
    } else {
        Vec::new()
    }
}

/// La clip c'è fra gli asset? (radice di Bevy, accanto all'eseguibile o nei sorgenti)
fn clip_exists(name: &str) -> bool {
    let rel = format!("assets/audio/voci/{name}.ogg");
    let mut roots: Vec<std::path::PathBuf> = Vec::new();
    if let Some(r) = std::env::var_os("BEVY_ASSET_ROOT") {
        roots.push(r.into());
    }
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        roots.push(dir.to_path_buf());
    }
    roots.push(env!("CARGO_MANIFEST_DIR").into());
    roots.push(".".into());
    roots.iter().any(|r| r.join(&rel).is_file())
}

/// Fumetti appena detti (chi, voce): `bark_voice` fa sentire l'ultimo.
static BARKS: std::sync::Mutex<Vec<(Entity, Vec<String>)>> = std::sync::Mutex::new(Vec::new());

/// Chiede la voce di un fumetto, se la battuta ne ha una generata (ADR 0050).
pub fn request_bark(entity: Entity, speaker: &str, text: &str) {
    let clips = line_clip(speaker, text);
    if !clips.is_empty()
        && let Ok(mut q) = BARKS.lock()
    {
        q.push((entity, clips));
    }
}

/// Sistema: la voce dell'ultimo fumetto, da chi lo dice. Non copre la voce di un dialogo aperto.
pub fn bark_voice(mut queue: ResMut<VoiceQueue>, dialog: Res<DialogState>) {
    let Some((entity, clips)) = BARKS
        .lock()
        .ok()
        .and_then(|mut q| std::mem::take(&mut *q).pop())
    else {
        return;
    };
    if dialog.open && queue.kind == Some(VoiceKind::Dialog) {
        return;
    }
    queue.play_from(clips, VoiceKind::Bark, Some(entity));
}

/// Voci per le righe di un dialogo scritto nel gioco (non di missione): la clip della riga detta da
/// `speaker`, se c'è.
pub fn dialog_clips(speaker: &str, lines: &[String]) -> Vec<Vec<String>> {
    lines.iter().map(|l| line_clip(speaker, l)).collect()
}

/// Quanti congedi ha ogni personaggio (`scripts/gen_voci_abitanti.py`).
const FAREWELLS: u32 = 2;

/// Coda delle clip da riprodurre.
#[derive(Resource, Default)]
pub struct VoiceQueue {
    pending: VecDeque<String>,
    kind: Option<VoiceKind>,
    interrupt: bool,
    /// Chi parla: la voce esce dalla sua testa (audio posizionale); `None` = da nessuna parte.
    speaker: Option<Entity>,
}

impl VoiceQueue {
    /// Riproduce le clip in sequenza, interrompendo la voce in corso.
    pub fn play(&mut self, clips: Vec<String>, kind: VoiceKind) {
        self.play_from(clips, kind, None);
    }

    /// Come `play`, con la voce che esce da `speaker` (e lo segue se si muove).
    pub fn play_from(&mut self, clips: Vec<String>, kind: VoiceKind, speaker: Option<Entity>) {
        self.pending = clips.into();
        self.kind = Some(kind);
        self.interrupt = true;
        self.speaker = speaker;
    }

    /// C'è una voce in coda (o appena richiesta)?
    pub fn busy(&self) -> bool {
        !self.pending.is_empty() || self.interrupt
    }

    /// Chi sta dicendo un fumetto ad alta voce (clip in corso o in coda), se c'è.
    pub fn bark_speaker(&self) -> Option<Entity> {
        self.speaker.filter(|_| self.kind == Some(VoiceKind::Bark))
    }

    /// Ferma la voce se è del tipo indicato.
    pub fn stop(&mut self, kind: VoiceKind) {
        if self.kind == Some(kind) {
            self.pending.clear();
            self.kind = None;
            self.interrupt = true;
        }
    }
}

/// Clip in riproduzione.
#[derive(Component)]
pub struct VoiceClip;

/// Sistema: avvia la clip successiva quando la precedente è finita
/// (`PlaybackSettings::DESPAWN` elimina l'entità a fine clip).
pub fn drive_voice(
    mut commands: Commands,
    mut queue: ResMut<VoiceQueue>,
    settings: Res<AudioSettings>,
    asset_server: Res<AssetServer>,
    playing: Query<Entity, With<VoiceClip>>,
    speakers: Query<(), With<GlobalTransform>>,
) {
    if queue.interrupt {
        queue.interrupt = false;
        for e in &playing {
            commands.entity(e).despawn();
        }
        return; // la clip nuova parte al frame dopo, a entità vecchie sparite
    }
    if !playing.is_empty() {
        return;
    }
    if let Some(clip) = queue.pending.pop_front() {
        let player = AudioPlayer::new(asset_server.load(format!("audio/voci/{clip}.ogg")));
        let volume = settings.voice_volume * VOICE_GAIN;
        match queue.speaker.filter(|e| speakers.contains(*e)) {
            // Figlia di chi parla, all'altezza della bocca: la segue mentre cammina.
            Some(speaker) => {
                commands.spawn((
                    VoiceClip,
                    player,
                    crate::audio::spatial_once(volume),
                    Transform::from_xyz(0.0, SPEAKER_MOUTH, 0.0),
                    ChildOf(speaker),
                ));
            }
            None => {
                commands.spawn((
                    VoiceClip,
                    player,
                    PlaybackSettings::DESPAWN.with_volume(Volume::Linear(volume)),
                ));
            }
        }
        info!("[VOICE] clip avviata: {clip}");
    } else {
        queue.kind = None;
    }
}

/// La battuta contiene il nome del protagonista? Allora la clip registrata (che dice
/// «viaggiatore») non va bene: si legge dal vivo con Piper locale (ADR 0059).
pub fn says_player_name(line: &str, player: &str) -> bool {
    let player = player.trim();
    !player.is_empty() && !matches!(player, "Viaggiatore" | "Nessuno") && line.contains(player)
}

/// Sistema: a ogni riga mostrata dal dialogo parte la sua voce; alla chiusura
/// del dialogo si ferma la voce del dialogo. Le battute col nome del protagonista si leggono dal
/// vivo con la voce Piper del personaggio, se il TTS locale è pronto.
pub fn dialog_voice(
    dialog: Res<DialogState>,
    character: Res<crate::character::Character>,
    mut tts: ResMut<crate::ai::tts::TtsState>,
    mut queue: ResMut<VoiceQueue>,
    mut last: Local<(bool, usize)>,
    mut live: Local<bool>,
) {
    if dialog.open {
        if (!last.0 || dialog.index != last.1) && !dialog.choosing {
            let line = dialog.lines.get(dialog.index).map_or("", String::as_str);
            if says_player_name(line, &character.name)
                && tts.status == crate::ai::tts::TtsStatus::Ready
            {
                queue.stop(VoiceKind::Dialog);
                tts.speak(line, &profile_or_default(&dialog.speaker));
                *live = true;
                info!("[VOICE] battuta col nome letta dal vivo");
            } else if let Some(clips) = dialog.voices.get(dialog.index)
                && !clips.is_empty()
            {
                if *live {
                    tts.stop();
                    *live = false;
                }
                queue.play_from(clips.clone(), VoiceKind::Dialog, dialog.speaker_entity);
            }
        }
    } else if last.0 {
        queue.stop(VoiceKind::Dialog);
        if *live {
            tts.stop();
            *live = false;
        }
    }
    *last = (dialog.open, dialog.index);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_with_the_player_name_are_read_live() {
        assert!(says_player_name("Ottimo, Erk: non sei più Nessuno.", "Erk"));
        assert!(!says_player_name("Salve, viaggiatore!", "Viaggiatore"));
        assert!(!says_player_name("Buongiorno.", "Erk"));
    }

    #[test]
    fn greeting_clips_follow_the_persona_file_names() {
        assert_eq!(
            greeting_clips("Don Anselmo", 2)[1],
            vec!["abitanti/don-anselmo-2"]
        );
    }

    #[test]
    fn mission_lines_find_their_generated_clip() {
        // Stesso hash dello script Python (FNV-1a 64).
        assert_eq!(fnv1a(""), 0xcbf2_9ce4_8422_2325);
        assert_eq!(fnv1a("a"), 0xaf63_dc4c_8601_ec8c);
        assert!(line_clip("Nessuno", "battuta che non esiste").is_empty());
    }

    #[test]
    fn every_companion_line_has_its_voice() {
        for (name, key, text) in crate::companions::lines() {
            assert!(
                !line_clip(name, text).is_empty(),
                "{name} «{key}»: voce mancante (scripts/gen_voci_prologo.py)"
            );
        }
    }

    #[test]
    fn every_bark_line_has_its_voice() {
        // La sezione [tutti] vale per ogni abitante di abitanti.txt, ognuno con la sua voce.
        let villagers: Vec<&str> = include_str!("../assets/world/abitanti.txt")
            .lines()
            .filter_map(|l| l.trim().strip_prefix('[')?.strip_suffix(']'))
            .collect();
        assert!(villagers.len() > 10);
        for (name, key, text) in crate::quests::bark_lines() {
            let speakers: Vec<&str> = if name == "tutti" {
                villagers.clone()
            } else {
                vec![name.as_str()]
            };
            for who in speakers {
                assert!(
                    !line_clip(who, text).is_empty(),
                    "{who} «{key}»: voce mancante (scripts/gen_voci_prologo.py)"
                );
            }
        }
    }

    #[test]
    fn farewell_clip_is_the_speakers_own_and_wraps() {
        assert_eq!(farewell_clip("Don Anselmo", 0), "congedo/don-anselmo-1");
        assert_eq!(farewell_clip("Marta", 7), "congedo/marta-2");
    }

    #[test]
    fn every_clip_exists_on_disk() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/audio/voci");
        // Narratore e giocatore non salutano: niente congedi.
        for p in profiles()
            .iter()
            .filter(|p| p.name != "Narratore" && p.name != "Giocatore")
        {
            for n in 0..FAREWELLS {
                let clip = farewell_clip(&p.name, n);
                assert!(root.join(format!("{clip}.ogg")).is_file(), "{clip}");
            }
        }
    }

    /// (nome, donna?) degli abitanti delle due regioni: il genere viene dal modello.
    fn villagers() -> Vec<(String, bool)> {
        let mut out: Vec<(String, bool)> = Vec::new();
        for text in [
            include_str!("../assets/world/abitanti.txt"),
            include_str!("../assets/world/nord/abitanti.txt"),
        ] {
            let mut name: Option<String> = None;
            for line in text.lines().map(str::trim) {
                if let Some(n) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
                    name = Some(n.to_string());
                } else if let (Some(n), Some(model)) = (&name, line.strip_prefix("modello:")) {
                    let model = model.trim();
                    let female = model.starts_with("civile-f") || model == "arciera";
                    if !out.iter().any(|(o, _)| o == n) {
                        out.push((n.clone(), female));
                    }
                }
            }
        }
        out
    }

    #[test]
    fn every_speaking_character_has_a_voice_profile() {
        let mut speakers: Vec<String> = villagers().into_iter().map(|(n, _)| n).collect();
        assert!(speakers.len() >= 47, "{}", speakers.len());
        speakers.extend(
            [
                "Viandante",
                "Ladro",
                "Narratore",
                // Le esclamazioni del giocatore (`fire_sound`).
                "Giocatore",
                crate::island_life::TOLLER,
                crate::island_life::CARTER,
            ]
            .map(String::from),
        );
        for who in &speakers {
            assert!(profile(who).is_some(), "{who}: manca in profili.txt");
        }
        assert_eq!(profiles().len(), speakers.len(), "profili in più o doppi");
        for p in profiles() {
            assert!(
                (-4.0..=3.0).contains(&p.pitch),
                "{}: altezza {}",
                p.name,
                p.pitch
            );
        }
    }

    #[test]
    fn no_two_characters_sound_alike() {
        // Con la stessa voce base, almeno 0,7 fra altezza (semitoni) e velocità (0,08 = un semitono).
        let all = profiles();
        for (i, a) in all.iter().enumerate() {
            for b in &all[i + 1..] {
                if a.voice != b.voice {
                    continue;
                }
                let d = (a.pitch - b.pitch).hypot((a.length - b.length) / 0.08);
                assert!(d >= 0.7, "{} e {} troppo simili ({d:.2})", a.name, b.name);
            }
        }
    }

    #[test]
    fn the_voice_matches_the_model() {
        for (name, female) in villagers() {
            let p = profile(&name).unwrap();
            assert_eq!(p.female, female, "{name}: genere diverso dal modello");
            let female_voice = ["paola", "serena"].iter().any(|v| p.voice.contains(v));
            assert_eq!(female_voice, female, "{name}: voce {}", p.voice);
        }
    }

    #[test]
    fn the_pitch_keeps_the_duration() {
        let p = VoiceProfile {
            pitch: 12.0,
            length: 1.0,
            ..profile_or_default("Nessuno")
        };
        assert!((p.pitch_factor() - 2.0).abs() < 1e-5);
        assert!((p.piper_length() - 2.0).abs() < 1e-5);
        assert_eq!(p.declared_rate(16_000), 32_000);
        let p = parse_profile("Prova | it_IT-paola-medium | −2,5 | 1.10 | 0.7 | 0.8 | f").unwrap();
        assert_eq!(p.pitch, -2.5);
        assert!(p.female);
        assert!(parse_profile("Prova | x | 0 | 1 | 0.7 | 0.8 | ?").is_none());
    }
}
