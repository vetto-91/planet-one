//! La finestra dell'IA locale (ADR 0072): al primo avvio propone di installarla, con il consiglio
//! sull'hardware; poi mostra il progresso e, dalle impostazioni, gestisce i modelli (scaricare,
//! usare, togliere) e le voci.

use super::hardware::{self, Level};
use super::install::{self, Job, StepState};
use super::{AiState, catalog, ollama, server, tts};
use crate::audio::AudioSettings;
use one_engine::prelude::*;
use one_engine::ui::{EguiContexts, egui};
use std::sync::{Arc, Mutex};

/// Che cosa mostra la finestra.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum View {
    /// La proposta di installare (primo avvio o «Installa l'IA…»).
    #[default]
    Offer,
    /// I modelli e le voci.
    Manager,
}

#[derive(Resource)]
pub struct AiSetupUi {
    pub open: bool,
    pub view: View,
    /// Il modello scelto nella proposta.
    model: String,
    voices: bool,
    /// Supporto per la scheda AMD (`None`: da decidere guardando la scheda).
    amd: Option<bool>,
    microphone: bool,
    /// Modelli installati in Ollama (`None`: da chiedere o in arrivo).
    installed: Arc<Mutex<Option<Vec<String>>>>,
    fetching: bool,
    confirm_delete: Option<String>,
}

impl Default for AiSetupUi {
    fn default() -> Self {
        Self {
            open: false,
            view: View::Offer,
            model: String::new(),
            voices: true,
            amd: None,
            microphone: false,
            installed: Arc::new(Mutex::new(None)),
            fetching: false,
            confirm_delete: None,
        }
    }
}

impl AiSetupUi {
    /// Apre la proposta di installazione.
    pub fn open_offer(&mut self) {
        self.open = true;
        self.view = View::Offer;
        install::clear();
    }

    /// Apre la gestione dei modelli.
    pub fn open_manager(&mut self) {
        self.open = true;
        self.view = View::Manager;
        self.refresh();
    }

    fn refresh(&mut self) {
        if let Ok(mut l) = self.installed.lock() {
            *l = None;
        }
        self.fetching = false;
    }
}

/// L'indirizzo di Ollama da usare per elencare i modelli: quello del gioco, se è avviato.
fn host(settings: &AudioSettings) -> String {
    match server::state() {
        server::ServerState::Ready(base) => base,
        _ => settings.ai_host.clone(),
    }
}

/// Si chiede di installare l'IA solo nel gioco vero, non nelle prove del pilota automatico.
fn automated() -> bool {
    std::env::var_os("PLANET_ONE_SCRIPT").is_some()
        || std::env::var_os("PLANET_ONE_HEADLESS").is_some()
}

/// Sistema (una volta): misura l'hardware e, al primo avvio, propone l'installazione.
pub fn first_start_offer(
    mut done: Local<bool>,
    mut ui: ResMut<AiSetupUi>,
    mut settings: ResMut<AudioSettings>,
) {
    if *done {
        return;
    }
    *done = true;
    hardware::warm_up();
    if settings.ai_offered {
        return;
    }
    // Chi l'aveva già installata con lo script non va disturbato.
    if server::find_ollama().is_some() {
        settings.ai_offered = true;
        settings.dirty = true;
        return;
    }
    if automated() {
        return;
    }
    info!("[IA] primo avvio: propongo l'installazione dell'IA locale");
    ui.open_offer();
}

/// Sistema: applica il risultato di un lavoro finito (una volta per lavoro).
pub fn apply_finished(
    mut last: Local<u64>,
    mut settings: ResMut<AudioSettings>,
    mut ai: ResMut<AiState>,
    mut ui: ResMut<AiSetupUi>,
) {
    let Some(p) = install::progress() else {
        return;
    };
    if !p.finished || p.serial == *last {
        return;
    }
    *last = p.serial;
    ui.refresh();
    if p.error.is_some() {
        return;
    }
    // Un modello scaricato dopo non cambia quello in uso: si sceglie con «Usa».
    if let Some(Job::Setup {
        model, microphone, ..
    }) = &p.last_job
    {
        settings.ai_enabled = true;
        settings.ai_offered = true;
        settings.ai_model.clone_from(model);
        // Il microfono installato su richiesta si accende (prima restava spento, ADR 0022).
        settings.stt_enabled |= *microphone;
        settings.dirty = true;
        info!("[IA] installata: dialoghi accesi con {model}");
    }
    if let Some(Job::Microphone) = &p.last_job {
        settings.stt_enabled = true;
        settings.dirty = true;
        info!("[IA] microfono installato e acceso");
    }
    ai.refresh();
}

/// `gemma4:e4b` è installato anche come `gemma4:e4b:latest`, e `llama3` come `llama3:latest`.
fn has_model(list: &[String], model: &str) -> bool {
    list.iter()
        .any(|m| m == model || *m == format!("{model}:latest"))
}

/// Sistema (egui): la finestra dell'IA locale.
pub fn ai_setup_window(
    mut contexts: EguiContexts,
    mut ui_state: ResMut<AiSetupUi>,
    mut settings: ResMut<AudioSettings>,
    mut ai: ResMut<AiState>,
    tts_state: Res<tts::TtsState>,
    stt_state: Res<super::stt::SttState>,
) {
    if !ui_state.open {
        return;
    }
    let Ok(ctx) = contexts.ctx_mut() else {
        return;
    };
    // L'elenco dei modelli installati, chiesto a Ollama in una thread.
    if ui_state.view == View::Manager && !ui_state.fetching {
        let empty = ui_state
            .installed
            .lock()
            .map(|l| l.is_none())
            .unwrap_or(false);
        if empty {
            ui_state.fetching = true;
            if server::find_ollama().is_some() {
                server::start();
            }
            let slot = ui_state.installed.clone();
            let h = host(&settings);
            std::thread::spawn(move || {
                // Ollama appena avviato: qualche secondo per rispondere.
                let mut list = Vec::new();
                for _ in 0..40 {
                    if let server::ServerState::Ready(base) = server::state() {
                        list = ollama::list_models(&base);
                        break;
                    }
                    if server::find_ollama().is_none() {
                        list = ollama::list_models(&h);
                        break;
                    }
                    std::thread::sleep(std::time::Duration::from_millis(250));
                }
                if let Ok(mut l) = slot.lock() {
                    *l = Some(list);
                }
            });
        }
    }
    let progress = install::progress();
    if progress.as_ref().is_some_and(|p| p.running) {
        ctx.request_repaint();
    }
    let size = ctx.viewport_rect().size();
    let mut open = true;
    let title = match ui_state.view {
        View::Offer => "IA locale per i dialoghi",
        View::Manager => "IA e modelli",
    };
    egui::Window::new(title)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
        .default_width(640.0_f32.min(size.x - 60.0))
        .max_height(size.y - 80.0)
        .order(egui::Order::Foreground)
        .open(&mut open)
        .show(ctx, |ui| {
            ui.set_width(620.0_f32.min(size.x - 80.0));
            // Il testo scorre, i pulsanti restano sempre visibili (anche a 720p).
            let body = (size.y - 260.0).max(160.0);
            let showing_progress = progress
                .as_ref()
                .is_some_and(|p| p.running || ui_state.view == View::Offer);
            match ui_state.view {
                View::Offer if showing_progress => {
                    progress_view(ui, progress.as_ref().unwrap(), &mut ui_state, &settings);
                }
                View::Offer => {
                    egui::ScrollArea::vertical()
                        .id_salt("ai_offer_body")
                        .max_height(body)
                        .show(ui, |ui| offer_view(ui, &mut ui_state, &mut settings));
                    ui.separator();
                    offer_buttons(ui, &mut ui_state, &mut settings);
                }
                View::Manager => {
                    egui::ScrollArea::vertical()
                        .id_salt("ai_manager_body")
                        .max_height(body)
                        .show(ui, |ui| {
                            manager_view(
                                ui,
                                &mut ui_state,
                                &mut settings,
                                &mut ai,
                                &tts_state,
                                &stt_state,
                            );
                        });
                    if let Some(p) = &progress {
                        ui.separator();
                        progress_view(ui, p, &mut ui_state, &settings);
                    }
                }
            }
        });
    if !open {
        ui_state.open = false;
    }
}

fn level_color(level: Level) -> egui::Color32 {
    match level {
        Level::Good => egui::Color32::from_rgb(110, 200, 120),
        Level::Maybe => egui::Color32::from_rgb(230, 190, 80),
        Level::Bad => egui::Color32::from_rgb(230, 100, 90),
    }
}

fn gb(x: f32) -> String {
    format!("{x:.1}").replace('.', ",")
}

/// La proposta: il PC, il consiglio, il modello, le voci, che cosa si scarica.
fn offer_view(ui: &mut egui::Ui, st: &mut AiSetupUi, settings: &mut AudioSettings) {
    let hw = hardware::get();
    let models = catalog::models();
    let extra = install::OLLAMA_DOWNLOAD_GB
        + hardware::OLLAMA_GB
        + if st.voices {
            install::VOICES_DOWNLOAD_GB
        } else {
            0.0
        };
    if st.model.is_empty() {
        st.model = hardware::pick(&hw, models, extra)
            .map(|m| m.name.clone())
            .unwrap_or_else(|| settings.ai_model.clone());
    }
    ui.label(
        "Con l'IA i personaggi possono parlare con te liberamente («Parliamo d'altro…» nei \
         dialoghi). Gira solo sul tuo PC: dopo l'installazione non serve internet e niente esce \
         dal computer.",
    );
    ui.add_space(6.0);
    ui.label(egui::RichText::new(format!("Il tuo PC: {}", hardware::summary(&hw))).strong());
    ui.add_space(6.0);
    let Some(model) = models.iter().find(|m| m.name == st.model) else {
        ui.label("Nessun modello nell'elenco (assets/ai/modelli.txt).");
        return;
    };
    let advice = hardware::advise(&hw, model, extra);
    ui.horizontal(|ui| {
        ui.label("Modello:");
        egui::ComboBox::from_id_salt("ai_offer_model")
            .selected_text(format!("{} ({} GB)", model.label, gb(model.size_gb)))
            .width(320.0)
            .show_ui(ui, |ui| {
                for m in models {
                    let lv = hardware::advise(&hw, m, extra).level;
                    let text = egui::RichText::new(format!(
                        "{} · {} GB · {}",
                        m.label,
                        gb(m.size_gb),
                        lv.label()
                    ))
                    .color(level_color(lv));
                    ui.selectable_value(&mut st.model, m.name.clone(), text);
                }
            });
    });
    ui.label(egui::RichText::new(&model.description).italics());
    ui.add_space(4.0);
    ui.label(
        egui::RichText::new(format!("Per questo PC: {}", advice.level.label()))
            .strong()
            .color(level_color(advice.level)),
    );
    for r in &advice.reasons {
        ui.label(format!("• {r}"));
    }
    if advice.level != Level::Good {
        ui.label(egui::RichText::new(hardware::RISK_NOTE).color(level_color(Level::Maybe)));
    }
    ui.add_space(6.0);
    ui.checkbox(
        &mut st.voices,
        "Anche le voci dei personaggi nella chat (Piper e tre voci italiane, circa 0,2 GB)",
    );
    if st.voices {
        ui.horizontal_wrapped(|ui| {
            ui.label("Licenze delle voci:");
            for (name, q) in install::GAME_VOICES {
                ui.hyperlink_to(name, install::voice_card(name, q));
            }
        });
    }
    // La scheda AMD lavora con l'IA solo col supporto ROCm di Ollama: proposto, già spuntato.
    let rocm = install::rocm_archive().filter(|_| hardware::amd_gpu(&hw));
    let amd = st.amd.get_or_insert(rocm.is_some());
    if let Some((_, size)) = rocm {
        ui.checkbox(
            amd,
            format!(
                "Supporto per la tua scheda AMD (ROCm, circa {} GB): senza, l'IA gira sul processore",
                gb(size)
            ),
        );
    }
    let amd = *amd && rocm.is_some();
    if install::whisper_archive().is_some() {
        ui.checkbox(
            &mut st.microphone,
            "Anche il microfono: parli ai personaggi tenendo premuto F2 (whisper.cpp, circa 0,16 GB)",
        );
    } else {
        ui.label(
            egui::RichText::new(
                "Il microfono, su questo sistema, si installa con lo script (setup_ai.sh --stt).",
            )
            .small(),
        );
    }
    ui.add_space(6.0);
    let mut parts = vec![
        format!(
            "Ollama {} (circa {} GB, dalla release ufficiale su GitHub)",
            install::OLLAMA_TAG,
            gb(install::OLLAMA_DOWNLOAD_GB)
        ),
        format!(
            "{} (circa {} GB, dalla libreria di Ollama)",
            model.label,
            gb(model.size_gb)
        ),
    ];
    let mut total = install::OLLAMA_DOWNLOAD_GB + model.size_gb;
    if let Some((_, size)) = rocm.filter(|_| amd) {
        parts.push(format!(
            "il supporto AMD (circa {} GB, stessa release)",
            gb(size)
        ));
        total += size;
    }
    if st.voices {
        parts.push("le voci (da huggingface, rhasspy/piper-voices)".into());
        total += install::VOICES_DOWNLOAD_GB;
    }
    if st.microphone && install::whisper_archive().is_some() {
        parts.push("il microfono (whisper.cpp da GitHub, il modello da huggingface)".into());
        total += install::MICROPHONE_DOWNLOAD_GB;
    }
    ui.label(format!(
        "Si scarica, una volta sola: {}. In tutto circa {} GB.",
        parts.join(", "),
        gb(total)
    ));
}

/// I pulsanti della proposta, sempre visibili sotto il testo che scorre.
fn offer_buttons(ui: &mut egui::Ui, st: &mut AiSetupUi, settings: &mut AudioSettings) {
    if catalog::find(&st.model).is_none() {
        return;
    }
    ui.horizontal(|ui| {
        if ui
            .button(egui::RichText::new("Installa").strong().size(18.0))
            .clicked()
        {
            install::start(
                Job::Setup {
                    model: st.model.clone(),
                    voices: st.voices,
                    amd: st.amd == Some(true)
                        && install::rocm_archive().is_some()
                        && hardware::amd_gpu(&hardware::get()),
                    microphone: st.microphone && install::whisper_archive().is_some(),
                },
                settings.ai_host.clone(),
            );
        }
        if ui.button("Non ora").clicked() {
            st.open = false;
        }
        if ui.button("No, non chiedere più").clicked() {
            settings.ai_offered = true;
            settings.ai_enabled = false;
            settings.dirty = true;
            st.open = false;
            info!("[IA] il giocatore non vuole l'IA: spenta");
        }
    });
    ui.label(
        egui::RichText::new(
            "Si può installare anche dopo, dal menu principale: «IA per i dialoghi».",
        )
        .small(),
    );
}

fn duration(secs: f64) -> String {
    if secs >= 3600.0 {
        format!(
            "{:.0} h {:.0} min",
            (secs / 3600.0).floor(),
            (secs % 3600.0) / 60.0
        )
    } else if secs >= 60.0 {
        format!("{:.0} min", (secs / 60.0).ceil())
    } else {
        format!("{secs:.0} s")
    }
}

fn mb(bytes: u64) -> String {
    let mb = bytes as f64 / 1_000_000.0;
    if mb >= 1000.0 {
        format!("{} GB", gb((mb / 1000.0) as f32))
    } else {
        format!("{mb:.0} MB")
    }
}

/// Il progresso di un lavoro: un passo per riga, la barra di quello in corso.
fn progress_view(
    ui: &mut egui::Ui,
    p: &install::Progress,
    st: &mut AiSetupUi,
    settings: &AudioSettings,
) {
    ui.label(egui::RichText::new(&p.title).strong().size(17.0));
    for (step, state) in &p.steps {
        let (mark, color) = match state {
            StepState::Done => ("✔", level_color(Level::Good)),
            StepState::Running => ("▶", crate::ui_style::GOLD),
            StepState::Skipped => ("–", egui::Color32::GRAY),
            StepState::Failed => ("✖", level_color(Level::Bad)),
            StepState::Waiting => ("·", egui::Color32::GRAY),
        };
        let text = if *state == StepState::Skipped {
            format!("{mark} {} (già fatto)", step.label())
        } else {
            format!("{mark} {}", step.label())
        };
        ui.label(egui::RichText::new(text).color(color));
        if *state == StepState::Running {
            let bar = match p.fraction() {
                Some(f) => {
                    let mut text = format!("{} di {}", mb(p.done), mb(p.total));
                    if p.speed > 1000.0 {
                        text.push_str(&format!(" · {}/s", mb(p.speed as u64)));
                        let left = p.total.saturating_sub(p.done) as f64 / p.speed;
                        text.push_str(&format!(" · ancora {}", duration(left)));
                    }
                    egui::ProgressBar::new(f).text(text)
                }
                None => egui::ProgressBar::new(0.0).animate(true),
            };
            ui.add(bar.desired_width(560.0));
            if !p.detail.is_empty() {
                ui.label(egui::RichText::new(&p.detail).small());
            }
        }
    }
    ui.add_space(8.0);
    if p.running {
        ui.horizontal(|ui| {
            if ui.button("Annulla").clicked() {
                install::cancel();
            }
            if ui.button("Continua in sottofondo").clicked() {
                st.open = false;
            }
        });
        ui.label(
            egui::RichText::new(
                "Puoi chiudere questa finestra e giocare: lo scaricamento continua.",
            )
            .small(),
        );
        return;
    }
    match &p.error {
        Some(e) => {
            ui.label(
                egui::RichText::new(format!("Non riuscito: {e}")).color(level_color(Level::Bad)),
            );
            ui.horizontal(|ui| {
                if let Some(job) = &p.last_job
                    && ui.button("Riprova").clicked()
                {
                    install::start(job.clone(), settings.ai_host.clone());
                }
                if ui.button("Chiudi").clicked() {
                    install::clear();
                    if st.view == View::Offer {
                        st.open = false;
                    }
                }
            });
        }
        None => {
            let text = match &p.last_job {
                Some(Job::Setup { .. }) => "Pronta: i dialoghi con l'IA sono accesi.",
                Some(Job::Model(_)) => "Modello scaricato.",
                Some(Job::Delete(_)) => "Modello tolto.",
                Some(Job::Voices) => "Voci installate.",
                Some(Job::Amd) => "Supporto AMD installato: Ollama è ripartito con la scheda.",
                Some(Job::Microphone) => {
                    "Microfono installato e acceso: nella chat tieni premuto F2 per parlare."
                }
                None => "Fatto.",
            };
            ui.label(egui::RichText::new(text).color(level_color(Level::Good)));
            if ui.button("Chiudi").clicked() {
                install::clear();
                if st.view == View::Offer {
                    st.open = false;
                }
            }
        }
    }
}

/// I modelli dell'elenco e quelli installati: scaricare, usare, togliere.
fn manager_view(
    ui: &mut egui::Ui,
    st: &mut AiSetupUi,
    settings: &mut AudioSettings,
    ai: &mut AiState,
    tts_state: &tts::TtsState,
    stt_state: &super::stt::SttState,
) {
    let has_ollama = server::find_ollama().is_some();
    let busy = install::busy();
    if !has_ollama && server::state() == server::ServerState::Missing {
        ui.label(
            "Ollama non è installato: senza, i personaggi parlano solo con i dialoghi scritti.",
        );
        if ui
            .add_enabled(!busy, egui::Button::new("Installa l'IA…"))
            .clicked()
        {
            st.open_offer();
        }
        ui.separator();
    }
    ui.label(format!(
        "In uso: {} — {}",
        catalog::find(&settings.ai_model).map_or(settings.ai_model.as_str(), |m| m.label.as_str()),
        if settings.ai_enabled {
            ai.status.label()
        } else {
            "spenta"
        }
    ));
    let hw = hardware::get();
    let installed = st.installed.lock().ok().and_then(|l| l.clone());
    if installed.is_none() {
        ui.label("Chiedo a Ollama quali modelli ci sono…");
    }
    let list = installed.clone().unwrap_or_default();
    ui.add_space(6.0);
    egui::Grid::new("ai_models")
        .num_columns(4)
        .spacing([12.0, 6.0])
        .striped(true)
        .show(ui, |ui| {
            for m in catalog::models() {
                let advice = hardware::advise(&hw, m, 0.0);
                ui.label(egui::RichText::new(&m.label).strong())
                    .on_hover_text(&m.description);
                ui.label(format!("{} GB", gb(m.size_gb)));
                ui.label(
                    egui::RichText::new(advice.level.label()).color(level_color(advice.level)),
                )
                .on_hover_text(if advice.reasons.is_empty() {
                    "Va bene per questo PC.".to_string()
                } else {
                    advice.reasons.join("\n")
                });
                model_buttons(
                    ui,
                    st,
                    settings,
                    ai,
                    &m.name,
                    &list,
                    installed.is_some(),
                    busy,
                );
                ui.end_row();
            }
            // Modelli installati a mano, fuori dall'elenco.
            for name in &list {
                let base = name.strip_suffix(":latest").unwrap_or(name);
                if catalog::find(base).is_some() {
                    continue;
                }
                ui.label(base);
                ui.label("");
                ui.label("installato a mano");
                model_buttons(ui, st, settings, ai, base, &list, true, busy);
                ui.end_row();
            }
        });
    if let Some(name) = st.confirm_delete.clone() {
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.label(format!("Togliere {name} dal disco?"));
            if ui.button("Sì, toglilo").clicked() {
                install::start(Job::Delete(name.clone()), host(settings));
                st.confirm_delete = None;
            }
            if ui.button("No").clicked() {
                st.confirm_delete = None;
            }
        });
    }
    ui.separator();
    ui.label(format!("Voci: {}", tts_state.status.label()));
    if tts::find_piper().is_none()
        && ui
            .add_enabled(!busy, egui::Button::new("Scarica le voci (circa 0,2 GB)"))
            .clicked()
    {
        install::start(Job::Voices, settings.ai_host.clone());
    }
    // Il supporto per le schede AMD, per chi ha una Radeon (o l'ha già installato).
    let hw = hardware::get();
    if install::rocm_installed() {
        ui.label("Scheda AMD: supporto ROCm installato.");
    } else if let Some((_, size)) = install::rocm_archive().filter(|_| hardware::amd_gpu(&hw)) {
        ui.label("Scheda AMD: senza il supporto ROCm l'IA gira sul processore.");
        if ui
            .add_enabled(
                !busy && has_ollama,
                egui::Button::new(format!("Aggiungi il supporto AMD (circa {} GB)", gb(size))),
            )
            .clicked()
        {
            install::start(Job::Amd, settings.ai_host.clone());
        }
    }
    ui.label(format!("Microfono: {}", stt_state.status.label()));
    if !install::microphone_installed() {
        if install::whisper_archive().is_some() {
            if ui
                .add_enabled(
                    !busy,
                    egui::Button::new("Installa il microfono (circa 0,16 GB)"),
                )
                .clicked()
            {
                install::start(Job::Microphone, settings.ai_host.clone());
            }
        } else {
            ui.label(
                egui::RichText::new(
                    "Su questo sistema si installa con lo script (setup_ai.sh --stt).",
                )
                .small(),
            );
        }
    } else if ui
        .checkbox(
            &mut settings.stt_enabled,
            "Microfono acceso (F2 nella chat)",
        )
        .changed()
    {
        settings.dirty = true;
    }
    if ui
        .checkbox(&mut settings.ai_enabled, "Dialoghi con l'IA accesi")
        .changed()
    {
        settings.dirty = true;
    }
    ui.label(egui::RichText::new(hardware::RISK_NOTE).small());
}

#[allow(clippy::too_many_arguments)]
fn model_buttons(
    ui: &mut egui::Ui,
    st: &mut AiSetupUi,
    settings: &mut AudioSettings,
    ai: &mut AiState,
    name: &str,
    list: &[String],
    known: bool,
    busy: bool,
) {
    ui.horizontal(|ui| {
        let here = has_model(list, name);
        let in_use = settings.ai_model == name;
        if here {
            if in_use {
                ui.label(egui::RichText::new("in uso").color(level_color(Level::Good)));
            } else if ui.button("Usa").clicked() {
                settings.ai_model = name.to_string();
                settings.dirty = true;
                ai.refresh();
                info!("[IA] modello in uso: {name}");
            }
            if ui.add_enabled(!busy, egui::Button::new("Togli")).clicked() {
                st.confirm_delete = Some(name.to_string());
            }
        } else if known
            && ui
                .add_enabled(
                    !busy && server::find_ollama().is_some(),
                    egui::Button::new("Scarica"),
                )
                .clicked()
        {
            install::start(Job::Model(name.to_string()), settings.ai_host.clone());
        }
    });
}

/// Una riga per i menu mentre si scarica: «IA: scarico il modello 43%».
pub fn status_line() -> Option<String> {
    install::progress().and_then(|p| p.line())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn installed_models_are_found_with_or_without_latest() {
        let list = vec!["gemma4:e4b".to_string(), "llama3:latest".to_string()];
        assert!(has_model(&list, "gemma4:e4b"));
        assert!(has_model(&list, "llama3"));
        assert!(!has_model(&list, "qwen3:4b"));
    }

    #[test]
    fn durations_read_like_a_person_would_say_them() {
        assert_eq!(duration(42.0), "42 s");
        assert_eq!(duration(150.0), "3 min");
        assert_eq!(duration(5400.0), "1 h 30 min");
    }
}
