//! IA locale per espandere i dialoghi (Ollama, solo sul PC dell'utente).
//!
//! I dialoghi e le quest scritti hanno sempre la precedenza: la IA interviene solo dopo,
//! con l'opzione "Parliamo d'altro…" (stato `AppState::Chat`), e non legge né modifica
//! lo stato del gioco (quest, inventario, monete). Tutto gira in locale: vedi `ollama.rs`.
//! Una thread worker parla con Ollama; il gioco non si blocca mai. Spenta dal menu o con
//! il servizio assente, il gioco procede esattamente come senza IA.

pub mod ollama;
pub mod persona;
pub mod server;
pub mod stt;
pub mod tts;
pub mod ui;

use crate::AppState;
use crate::audio::AudioSettings;
use crate::daynight::GameClock;
use crate::quests::denaro_rubato::QuestState;
use bevy::prelude::*;
use ollama::{Probe, Reply, Turn};
use std::sync::{Mutex, mpsc};

/// Ogni quanti secondi si ricontrolla il servizio.
const PROBE_EVERY: f32 = 15.0;
/// Quante battute passate si mandano al modello.
const MAX_TURNS: usize = 10;

/// Stato del servizio IA.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub enum AiStatus {
    /// Spenta dal menu o non ancora controllata.
    #[default]
    Off,
    Ready,
    /// Servizio raggiungibile ma modello non scaricato.
    NoModel,
    Unreachable,
    /// `ai_host` non è locale: rifiutato.
    BadHost,
    /// L'Ollama del gioco si sta avviando.
    Starting,
    /// L'Ollama del gioco non è partito (dettagli in `server.log`).
    ServerFailed,
}

impl AiStatus {
    /// Testo per il menu.
    pub fn label(&self) -> &'static str {
        match self {
            AiStatus::Off => "spenta",
            AiStatus::Ready => "pronta (locale)",
            AiStatus::NoModel => {
                if cfg!(windows) {
                    "modello non installato: apri installa_ia.bat nella cartella del gioco"
                } else {
                    "modello non installato: ./setup_ai.sh --pull nella cartella del gioco"
                }
            }
            AiStatus::Unreachable => {
                if cfg!(windows) {
                    "IA non installata: apri installa_ia.bat nella cartella del gioco"
                } else {
                    "IA non installata: ./setup_ai.sh --ollama nella cartella del gioco"
                }
            }
            AiStatus::BadHost => "host non locale: rifiutato",
            AiStatus::Starting => "avvio di Ollama…",
            AiStatus::ServerFailed => "Ollama non è partito (vedi server.log)",
        }
    }
}

enum Request {
    Probe {
        host: String,
        model: String,
    },
    Chat {
        id: u64,
        host: String,
        model: String,
        system: String,
        turns: Vec<Turn>,
    },
    Unload {
        host: String,
        model: String,
    },
    /// Carica il modello prima della prima chat (solo col pilota automatico).
    Preload {
        host: String,
        model: String,
    },
    /// Dice nel log dove sta il modello (scheda video o processore), dopo la prima risposta.
    Inspect {
        host: String,
        model: String,
    },
}

enum Event {
    Probe(Probe),
    Models(Vec<String>),
    Reply(u64, Result<Reply, String>),
    Preloaded(String, Result<(f32, f32, f32), String>),
}

/// Stato globale della IA e canali verso la thread worker.
#[derive(Resource)]
pub struct AiState {
    pub status: AiStatus,
    /// Modelli installati nell'Ollama locale (aggiornati a ogni controllo).
    pub models: Vec<String>,
    /// Indirizzo usato: l'Ollama avviato dal gioco o, senza, `ai_host` (`server.rs`).
    pub host: String,
    tx: mpsc::Sender<Request>,
    rx: Mutex<mpsc::Receiver<Event>>,
    probe_timer: f32,
    probing: bool,
    was_enabled: bool,
    /// Modello già caricato in memoria (o in caricamento) per questa partita.
    preloaded: Option<String>,
}

impl Default for AiState {
    fn default() -> Self {
        let (tx, worker_rx) = mpsc::channel::<Request>();
        let (worker_tx, rx) = mpsc::channel::<Event>();
        let mock = std::env::var("PLANET_ONE_AI_MOCK").is_ok_and(|v| v != "0");
        if mock {
            info!("[AI] modalità MOCK: nessuna connessione, risposte fisse");
        }
        std::thread::spawn(move || worker(worker_rx, worker_tx, mock));
        Self {
            status: AiStatus::Off,
            models: Vec::new(),
            host: String::new(),
            tx,
            rx: Mutex::new(rx),
            probe_timer: PROBE_EVERY,
            probing: false,
            was_enabled: false,
            preloaded: None,
        }
    }
}

fn worker(rx: mpsc::Receiver<Request>, tx: mpsc::Sender<Event>, mock: bool) {
    for req in rx {
        match req {
            Request::Probe { host, model } => {
                let r = if mock {
                    Probe::Ready
                } else {
                    ollama::probe(&host, &model)
                };
                let _ = tx.send(Event::Probe(r));
                let models = if mock {
                    vec!["mock".to_string()]
                } else {
                    ollama::list_models(&host)
                };
                let _ = tx.send(Event::Models(models));
            }
            Request::Chat {
                id,
                host,
                model,
                system,
                turns,
            } => {
                let r = if mock {
                    std::thread::sleep(std::time::Duration::from_millis(700));
                    Ok(mock_reply(turns.len()))
                } else {
                    ollama::chat(&host, &model, &system, &turns)
                };
                let _ = tx.send(Event::Reply(id, r));
            }
            Request::Unload { host, model } => {
                if !mock {
                    ollama::unload(&host, &model);
                }
            }
            Request::Inspect { host, model } => {
                if !mock {
                    let r = ollama::placement(&host, &model).map(|(s, v)| (s, v, 0.0));
                    let _ = tx.send(Event::Preloaded(model, r));
                }
            }
            Request::Preload { host, model } => {
                let r = if mock {
                    Ok((0.0, 0.0, 0.0))
                } else {
                    ollama::preload(&host, &model)
                };
                let _ = tx.send(Event::Preloaded(model, r));
            }
        }
    }
}

fn mock_reply(n: usize) -> Reply {
    let text = match n % 3 {
        0 => {
            "Ah, un viaggiatore! Siediti vicino alla stufa, c'è sempre posto per una buona storia."
        }
        1 => "Le colline sono belle, ma di notte conviene stare vicino a una luce.",
        _ => "Questa è una risposta di prova: la IA vera non è collegata.",
    };
    Reply {
        text: text.to_string(),
        options: vec![
            "Raccontami delle colline.".into(),
            "Cosa vendi?".into(),
            "Devo andare.".into(),
        ],
    }
}

/// Una battuta della conversazione (per la UI).
#[derive(Clone)]
pub struct ChatTurn {
    pub player: bool,
    pub text: String,
}

/// Azione richiesta dalla UI della chat.
#[derive(Clone)]
pub enum ChatAction {
    Send(String),
    Close,
}

/// Conversazione IA in corso (stato `AppState::Chat`).
#[derive(Resource, Default)]
pub struct AiChat {
    pub npc_name: String,
    pub history: Vec<ChatTurn>,
    pub options: Vec<String>,
    pub input: String,
    pub thinking: bool,
    pub error: Option<String>,
    pub action: Option<ChatAction>,
    pub focus_input: bool,
    /// Il pulsante «Parla» è tenuto premuto.
    pub mic_held: bool,
    /// Voce del personaggio (dal suo profilo, ADR 0069).
    voice: crate::voice::VoiceProfile,
    system: String,
    req: u64,
}

impl AiChat {
    /// Prepara una nuova conversazione con l'NPC `name`.
    pub fn begin(&mut self, name: &str) {
        *self = AiChat {
            npc_name: name.to_string(),
            focus_input: true,
            ..Default::default()
        };
    }
}

fn day_phase(hour: f32) -> &'static str {
    match hour {
        h if (5.0..12.0).contains(&h) => "mattina",
        h if (12.0..18.0).contains(&h) => "pomeriggio",
        h if (18.0..22.0).contains(&h) => "sera",
        _ => "notte",
    }
}

/// Contesto in sola lettura per il prompt (ora e riassunto della missione, senza spoiler).
fn context_line(quest: &QuestState, clock: &GameClock) -> String {
    let mut s = format!("è {} (ore {})", day_phase(clock.hour), clock.label());
    if quest.final_done {
        s.push_str(". Il viaggiatore ti ha riportato le monete rubate: gli sei riconoscente");
    } else if quest.accepted {
        s.push_str(
            ". Hai chiesto al viaggiatore di recuperare le monete che un ladro ti ha rubato",
        );
    }
    s.push('.');
    s
}

/// Quanto l'abitante si fida del viaggiatore e, se glielo ha confidato, il suo segreto: da quel
/// momento può parlarne anche nella chat (ADR 0040).
fn bond_line(name: &str, karma: &crate::karma::Karma, secrets: &crate::karma::Secrets) -> String {
    use crate::karma::Bond;
    let mut s = String::from(match karma.bond(name) {
        Bond::Wary => " Del viaggiatore non ti fidi: ti ha fatto un torto, rispondi asciutto.",
        Bond::Stranger => " Il viaggiatore per te è uno sconosciuto.",
        Bond::Acquaintance => " Il viaggiatore lo conosci di vista e ti è simpatico.",
        Bond::Friend => " Il viaggiatore è un amico: gli parli con confidenza.",
        Bond::Kindred => " Il viaggiatore è un'anima affine: con lui parli a cuore aperto.",
    });
    if karma.knows_secret(name)
        && let Some(secret) = secrets.of(name)
    {
        s.push_str(" Gli hai già confidato il tuo segreto e puoi parlarne con lui: ");
        s.push_str(&secret.summary);
    }
    s
}

impl AiState {
    /// Anticipa il prossimo controllo (dopo aver cambiato modello).
    pub fn refresh(&mut self) {
        self.probe_timer = 0.0;
    }
}

/// Sistema: controlla il servizio a intervalli e scarica il modello quando si spegne la IA.
pub fn ai_probe(time: Res<Time<Real>>, settings: Res<AudioSettings>, mut ai: ResMut<AiState>) {
    if !settings.ai_enabled {
        if ai.was_enabled {
            ai.was_enabled = false;
            let _ = ai.tx.send(Request::Unload {
                host: ai.host.clone(),
                model: settings.ai_model.clone(),
            });
            ai.preloaded = None;
        }
        ai.status = AiStatus::Off;
        ai.probe_timer = 0.0;
        return;
    }
    ai.was_enabled = true;
    // Con l'Ollama del gioco si aspetta che sia in ascolto; senza, si usa `ai_host`.
    match server::state() {
        server::ServerState::Missing => ai.host.clone_from(&settings.ai_host),
        server::ServerState::Ready(base) => {
            if ai.host != base {
                ai.host = base;
                ai.probe_timer = 0.0;
            }
        }
        server::ServerState::Failed => {
            ai.status = AiStatus::ServerFailed;
            return;
        }
        server::ServerState::Stopped | server::ServerState::Starting => {
            ai.status = AiStatus::Starting;
            return;
        }
    }
    ai.probe_timer -= time.delta_secs();
    if ai.probe_timer <= 0.0 && !ai.probing {
        ai.probe_timer = PROBE_EVERY;
        ai.probing = true;
        let _ = ai.tx.send(Request::Probe {
            host: ai.host.clone(),
            model: settings.ai_model.clone(),
        });
    }
}

/// Sistema: raccoglie le risposte della thread worker.
pub fn ai_pump(
    settings: Res<AudioSettings>,
    mut ai: ResMut<AiState>,
    mut chat: ResMut<AiChat>,
    mut tts: ResMut<tts::TtsState>,
) {
    let events: Vec<Event> = {
        let Ok(rx) = ai.rx.lock() else {
            return;
        };
        rx.try_iter().collect()
    };
    for ev in events {
        match ev {
            Event::Probe(p) => {
                ai.probing = false;
                // Col pilota automatico il modello si carica appena risulta installato, così la
                // prima chat delle prove non aspetta. Giocando no: se la prima risposta non
                // arriva, il giocatore riprova (e il log dice perché era lenta).
                if settings.ai_enabled
                    && std::env::var_os("PLANET_ONE_SCRIPT").is_some()
                    && matches!(p, Probe::Ready)
                    && ai.preloaded.as_deref() != Some(settings.ai_model.as_str())
                {
                    ai.preloaded = Some(settings.ai_model.clone());
                    let _ = ai.tx.send(Request::Preload {
                        host: ai.host.clone(),
                        model: settings.ai_model.clone(),
                    });
                }
                ai.status = if settings.ai_enabled {
                    match p {
                        Probe::Ready => AiStatus::Ready,
                        Probe::NoModel => AiStatus::NoModel,
                        Probe::Unreachable => AiStatus::Unreachable,
                        Probe::BadHost => AiStatus::BadHost,
                    }
                } else {
                    AiStatus::Off
                };
            }
            Event::Models(list) => ai.models = list,
            Event::Preloaded(model, result) => match result {
                Ok((total, vram, secs)) => match placement_note(&model, total, vram, secs) {
                    (true, line) => warn!("{line}"),
                    (false, line) => info!("{line}"),
                },
                Err(e) => {
                    warn!("[AI] {model} non caricato in anticipo: {e}");
                    ai.preloaded = None;
                }
            },
            Event::Reply(id, result) => {
                if id != chat.req {
                    continue;
                }
                chat.thinking = false;
                // Una volta per partita: dove sta il modello (utile se le risposte sono lente).
                if ai.preloaded.is_none() {
                    ai.preloaded = Some(settings.ai_model.clone());
                    let _ = ai.tx.send(Request::Inspect {
                        host: ai.host.clone(),
                        model: settings.ai_model.clone(),
                    });
                }
                match result {
                    Ok(r) => {
                        // La risposta si mostra subito e si legge ad alta voce (Piper locale).
                        // La voce scelta dal giocatore (`tts_voice`) vale solo qui, nella chat:
                        // cambia la voce base, altezza e ritmo restano quelli del personaggio.
                        let mut voice = chat.voice.clone();
                        if !settings.tts_voice.is_empty() {
                            voice.voice = settings.tts_voice.clone();
                        }
                        tts.speak(&r.text, &voice);
                        chat.history.push(ChatTurn {
                            player: false,
                            text: r.text,
                        });
                        chat.options = r.options;
                        chat.error = None;
                    }
                    Err(e) => {
                        warn!("[AI] errore: {e}");
                        // Prima il messaggio nominava sempre il Viandante, con chiunque si parlasse.
                        chat.error = Some(format!(
                            "{} resta in silenzio… (la IA non risponde)",
                            chat.npc_name
                        ));
                        if chat.options.is_empty() {
                            chat.options = vec!["Arrivederci.".into()];
                        }
                    }
                }
            }
        }
    }
}

/// La riga del log su dove sta il modello; `true` se è un avviso (in parte sul processore).
///
/// Si dice la **quota** sulla scheda video, non i GB: Ollama 0.40 in `/api/ps` riporta come
/// `size` e `size_vram` solo una parte della memoria (0,3 GB per `gemma4:e4b`, che sulla scheda
/// ne occupa circa 4,7), ma il rapporto fra i due resta giusto.
fn placement_note(model: &str, total: f32, vram: f32, secs: f32) -> (bool, String) {
    let time = if secs > 0.0 {
        format!(", caricato in {secs:.0} s")
    } else {
        String::new()
    };
    if total <= 0.0 {
        return (false, format!("[AI] {model} in memoria{time}"));
    }
    let share = (vram / total).clamp(0.0, 1.0);
    if share >= 0.99 {
        (
            false,
            format!("[AI] {model} in memoria, tutto sulla scheda video{time}"),
        )
    } else {
        (
            true,
            format!(
                "[AI] {model}: solo il {:.0}% sulla scheda video, il resto va sul processore e \
                 le risposte saranno lente{time}",
                share * 100.0
            ),
        )
    }
}

/// Invia al modello la conversazione attuale (la battuta del giocatore è già in `history`).
fn request_reply(chat: &mut AiChat, ai: &AiState, settings: &AudioSettings) {
    let mut turns: Vec<Turn> = chat
        .history
        .iter()
        .rev()
        .take(MAX_TURNS)
        .rev()
        .map(|t| (t.player, t.text.clone()))
        .collect();
    if turns.is_empty() || !turns[0].0 {
        // Il modello vuole iniziare con una battuta dell'utente.
        turns.insert(
            0,
            (
                true,
                "(Il giocatore si avvicina e ti rivolge la parola. Salutalo brevemente e chiedigli di cosa vuole parlare.)"
                    .to_string(),
            ),
        );
    }
    chat.req += 1;
    chat.thinking = true;
    chat.options.clear();
    let _ = ai.tx.send(Request::Chat {
        id: chat.req,
        host: ai.host.clone(),
        model: settings.ai_model.clone(),
        system: chat.system.clone(),
        turns,
    });
}

/// OnEnter(Chat): costruisce il prompt e chiede il saluto iniziale.
#[allow(clippy::too_many_arguments)]
pub fn ai_enter_chat(
    mut chat: ResMut<AiChat>,
    ai: Res<AiState>,
    settings: Res<AudioSettings>,
    quest: Res<QuestState>,
    clock: Res<GameClock>,
    karma: Res<crate::karma::Karma>,
    secrets: Res<crate::karma::Secrets>,
    character: Res<crate::character::Character>,
) {
    let p = persona::load(&chat.npc_name);
    chat.voice = crate::voice::profile_or_default(&chat.npc_name);
    let mut context = context_line(&quest, &clock);
    context.push_str(&bond_line(&chat.npc_name, &karma, &secrets));
    // Il nome del protagonista, perché lo chiami per nome (ADR 0059).
    let who = character.address();
    if who != "viaggiatore" {
        context.push_str(&format!(
            " Il giocatore si chiama {who}: quando ti rivolgi a lui, chiamalo per nome."
        ));
    }
    chat.system = persona::system_prompt(&p, &context);
    request_reply(&mut chat, &ai, &settings);
    info!("[AI] chat con {} avviata", chat.npc_name);
}

/// Sistema (stato Chat): esegue le azioni scelte nella UI.
pub fn ai_handle_action(
    mut chat: ResMut<AiChat>,
    ai: Res<AiState>,
    settings: Res<AudioSettings>,
    mut next: ResMut<NextState<AppState>>,
    mut voice: ResMut<crate::voice::VoiceQueue>,
    time: Res<Time<Real>>,
) {
    let Some(action) = chat.action.take() else {
        return;
    };
    match action {
        ChatAction::Close => {
            // Il congedo lo dice l'abitante, con la sua voce.
            let salt = (time.elapsed_secs() * 1000.0) as u32;
            voice.play(
                vec![crate::voice::farewell_clip(&chat.npc_name, salt)],
                crate::voice::VoiceKind::Bark,
            );
            next.set(AppState::Playing);
        }
        ChatAction::Send(text) => {
            let text = text.trim().to_string();
            if text.is_empty() || chat.thinking {
                return;
            }
            chat.history.push(ChatTurn { player: true, text });
            chat.input.clear();
            request_reply(&mut chat, &ai, &settings);
        }
    }
}

/// OnExit(Chat): chiude la conversazione.
pub fn ai_exit_chat(mut chat: ResMut<AiChat>, mut tts: ResMut<tts::TtsState>) {
    tts.stop();
    chat.mic_held = false;
    chat.action = None;
    chat.thinking = false;
    chat.req += 1; // scarta eventuali risposte in arrivo
    info!("[AI] chat chiusa");
}

/// Sistema: scrive nel log ogni cambio di stato di IA, voce e microfono, con il suggerimento per
/// installarli. Prima su Windows il log non diceva nulla e non si capiva perché la chat mancasse.
pub fn log_status(
    ai: Res<AiState>,
    tts: Res<tts::TtsState>,
    stt: Res<stt::SttState>,
    mut last: Local<Option<(AiStatus, tts::TtsStatus, String)>>,
) {
    let now = (ai.status.clone(), tts.status.clone(), stt.status.label());
    if last.as_ref() == Some(&now) {
        return;
    }
    let old = last.replace(now.clone());
    if old.as_ref().is_none_or(|o| o.0 != now.0) {
        info!("[AI] dialoghi: {}", now.0.label());
    }
    if old.as_ref().is_none_or(|o| o.1 != now.1) {
        info!("[AI] voce: {}", now.1.label());
    }
    if old.as_ref().is_none_or(|o| o.2 != now.2) {
        info!("[AI] microfono: {}", now.2);
    }
}

pub fn plugin(app: &mut App) {
    app.init_resource::<AiState>()
        .init_resource::<AiChat>()
        .init_resource::<tts::TtsState>()
        .init_resource::<stt::SttState>()
        .add_systems(
            Update,
            (
                server::follow_ai_switch.before(ai_probe),
                ai_probe,
                ai_pump,
                log_status,
                tts::tts_scan,
                tts::tts_pump,
                stt::stt_scan,
                stt::stt_push_to_talk,
                stt::stt_pump,
            ),
        )
        .add_systems(OnEnter(AppState::Chat), ai_enter_chat)
        .add_systems(OnExit(AppState::Chat), ai_exit_chat)
        .add_systems(Update, ai_handle_action.run_if(in_state(AppState::Chat)));
}

#[cfg(test)]
mod tests {
    use super::placement_note;

    #[test]
    fn placement_is_told_as_a_share_of_the_model() {
        // Quello che riporta Ollama 0.40 per gemma4:e4b tutto sulla scheda video.
        let (warn, line) = placement_note("gemma4:e4b", 0.30, 0.30, 39.0);
        assert!(!warn);
        assert!(line.contains("tutto sulla scheda video"), "{line}");
        assert!(!line.contains("GB"), "{line}");
        let (warn, line) = placement_note("gemma4:e4b", 8.0, 2.0, 0.0);
        assert!(warn);
        assert!(line.contains("25%") && !line.contains("caricato"), "{line}");
        assert!(!placement_note("m", 0.0, 0.0, 1.0).0);
    }
}
