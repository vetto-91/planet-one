//! Tasto F12 «Segnala bug»: salva in una cartella lo screenshot, lo stato del gioco in JSON
//! (come `dump` del pilota automatico), le ultime righe del log e la nota scritta nel gioco.
//!
//! La cartella è `<dati>/segnalazioni/<data-ora>/` (Linux: `~/.local/share/planet-one/`).
//!
//! Contenuto: `schermo.png`, `stato.json`, `log.txt` (le ultime 400 righe), `prestazioni.txt` (la
//! scheda della macchina e lo storico di `[PERF]`, `[EVENTO]`, `[DIAGNOSI]` dell'intera partita) e
//! `nota.txt`. Tutto passa da `privacy::Redactor`: niente nome utente nei percorsi, niente nome del
//! personaggio, niente testo della chat con la IA. La cartella resta sul PC.

use bevy::prelude::*;
use std::collections::VecDeque;
use std::io::Write;
use std::sync::Mutex;

/// Righe di log tenute in memoria per le segnalazioni.
const KEEP: usize = 400;

static RECENT: Mutex<VecDeque<String>> = Mutex::new(VecDeque::new());

/// Scrittore del log: stampa su stdout e tiene le ultime righe (senza colori) in memoria.
pub struct TeeWriter;

impl Write for TeeWriter {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        let n = std::io::stdout().write(buf)?;
        if let Ok(mut recent) = RECENT.lock() {
            let text = strip_ansi(&String::from_utf8_lossy(&buf[..n]));
            for line in text.lines().filter(|l| !l.trim().is_empty()) {
                crate::perf::remember(line);
                recent.push_back(line.to_string());
            }
            let excess = recent.len().saturating_sub(KEEP);
            recent.drain(..excess);
        }
        Ok(n)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        std::io::stdout().flush()
    }
}

/// Costruttore dello scrittore per `tracing_subscriber::fmt::layer().with_writer(...)`.
pub fn tee() -> TeeWriter {
    TeeWriter
}

/// Toglie le sequenze di colore ANSI (`ESC [ ... m`).
pub fn strip_ansi(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\u{1b}' && chars.peek() == Some(&'[') {
            for d in chars.by_ref() {
                if d.is_ascii_alphabetic() {
                    break;
                }
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// Ultime righe del log.
pub fn recent_log() -> Vec<String> {
    RECENT
        .lock()
        .map(|r| r.iter().cloned().collect())
        .unwrap_or_default()
}

/// La segnalazione in corso (F12): la cartella dell'ultima, la foto appena fatta e la nota.
///
/// Ogni F12 apre una casella per scrivere cosa non va. Una foto con la nota vuota è un'altra
/// inquadratura della segnalazione precedente e resta nella sua cartella (`schermo-2.png`, …).
/// Una foto con una nota nuova apre una segnalazione nuova, con la sua cartella.
#[derive(Resource, Default)]
pub struct BugReport {
    /// Cartella dell'ultima segnalazione di questa partita.
    dir: Option<std::path::PathBuf>,
    /// Inquadrature già salvate in quella cartella.
    shots: u32,
    /// La foto e lo stato appena salvati (in attesa della nota), con il loro numero.
    taken: Option<(std::path::PathBuf, std::path::PathBuf, u32)>,
    /// Testo della nota mentre la si scrive.
    pub text: String,
    /// Fotogrammi da aspettare prima di aprire la casella (la foto non deve mostrarla).
    wait: u8,
    /// Dove tornare chiudendo la casella.
    back: Option<crate::AppState>,
    /// File da spostare appena la foto è scritta su disco: (da, a, secondi rimasti); senza «a»
    /// il file si cancella (segnalazione annullata).
    moves: Vec<(std::path::PathBuf, Option<std::path::PathBuf>, f32)>,
    /// Nome del personaggio, da togliere dai file.
    player: Option<String>,
    /// Scheda della macchina e delle impostazioni al momento della foto.
    machine: String,
}

/// Il nome dei file di un'inquadratura: la prima è `schermo.png`, poi `schermo-2.png`…
pub fn shot_names(n: u32) -> (String, String) {
    if n <= 1 {
        ("schermo.png".into(), "stato.json".into())
    } else {
        (format!("schermo-{n}.png"), format!("stato-{n}.json"))
    }
}

fn new_report_dir() -> Option<std::path::PathBuf> {
    let (y, m, d, h, mi, s) = crate::localtime::now();
    let dir = crate::ai::tts::data_dir()
        .join("segnalazioni")
        .join(format!("{y:04}-{m:02}-{d:02}_{h:02}-{mi:02}-{s:02}"));
    match std::fs::create_dir_all(&dir) {
        Ok(()) => Some(dir),
        Err(e) => {
            warn!("[BUG] cartella {} non creata: {e}", dir.display());
            None
        }
    }
}

/// La scheda della macchina per `prestazioni.txt`: scheda video, finestra, impostazioni, sessione.
/// Nessun dato personale: il nome della scheda video e del driver, non quello del computer.
pub fn machine_card(
    adapter: Option<&bevy::render::renderer::RenderAdapterInfo>,
    window: Option<&Window>,
    settings: &crate::audio::AudioSettings,
    minutes: f32,
) -> String {
    let mut s = format!("Versione: {}\n", crate::version::GAME_VERSION);
    s.push_str(&format!(
        "Sistema: {} {}\n",
        std::env::consts::OS,
        std::env::consts::ARCH
    ));
    if let Some(a) = adapter {
        s.push_str(&format!(
            "Scheda video: {} ({:?}, {:?}); driver {} {}\n",
            a.name, a.device_type, a.backend, a.driver, a.driver_info
        ));
    }
    if let Some(w) = window {
        s.push_str(&format!(
            "Finestra: {}x{} pixel, fattore {:.2}, {:?}, {:?}\n",
            w.resolution.physical_width(),
            w.resolution.physical_height(),
            w.resolution.scale_factor(),
            w.mode,
            w.present_mode
        ));
    }
    s.push_str(&format!(
        "VSync {}, limite FPS {}\nGrafica: {:?}\n",
        settings.fps.vsync,
        if settings.fps.limit == 0 {
            "nessuno".to_string()
        } else {
            settings.fps.limit.to_string()
        },
        settings.gfx
    ));
    s.push_str(&format!(
        "Partita: {minutes:.0} minuti dall'avvio; {}\n",
        crate::perf::events_summary()
    ));
    s
}

/// Sistema: F12 fa la foto e lo stato, poi apre la casella della nota.
#[allow(clippy::too_many_arguments)]
pub fn report_bug(
    keys: Res<ButtonInput<KeyCode>>,
    state: Res<State<crate::AppState>>,
    mut next: ResMut<NextState<crate::AppState>>,
    mut pilot: ResMut<crate::autopilot::Autopilot>,
    mut report: ResMut<BugReport>,
    character: Res<crate::character::Character>,
    settings: Res<crate::audio::AudioSettings>,
    adapter: Option<Res<bevy::render::renderer::RenderAdapterInfo>>,
    windows: Query<&Window, With<bevy::window::PrimaryWindow>>,
    time: Res<Time<Real>>,
) {
    if report.wait > 0 {
        report.wait -= 1;
        if report.wait == 0 {
            report.back = Some(state.get().clone());
            report.text.clear();
            next.set(crate::AppState::BugNote);
        }
        return;
    }
    if !keys.just_pressed(KeyCode::F12) || *state.get() == crate::AppState::BugNote {
        return;
    }
    // Un'altra inquadratura va nella cartella dell'ultima segnalazione; se poi le si scrive una
    // nota, la si sposta in una segnalazione nuova.
    let (dir, n) = match report.dir.clone() {
        Some(dir) if dir.is_dir() => (dir, report.shots + 1),
        _ => match new_report_dir() {
            Some(dir) => (dir, 1),
            None => return,
        },
    };
    let (shot, dump) = shot_names(n);
    let (shot, dump) = (dir.join(shot), dir.join(dump));
    pilot.photo = Some(shot.clone());
    pilot.dump = Some(Some(dump.clone()));
    report.player = Some(character.name.clone()).filter(|n| !n.trim().is_empty());
    report.machine = machine_card(
        adapter.as_deref(),
        windows.single().ok(),
        &settings,
        time.elapsed_secs() / 60.0,
    );
    crate::perf::event(crate::perf::Event::Report, &format!("inquadratura {n}"));
    if n == 1 {
        write_log_and_note(&dir, "", &report);
    }
    report.dir = Some(dir.clone());
    report.shots = n;
    report.taken = Some((shot, dump, n));
    report.wait = 3;
    info!("[BUG] foto {n} in {}", dir.display());
}

/// Cosa contiene la cartella, scritto in `nota.txt` per chi la riceve e per chi la manda.
const CONTENTS: &str = "Contenuto: schermo, stato del gioco, ultime righe del log, prestazioni della \
partita. Percorsi dell'utente, nome del personaggio e chat con la IA sono tolti. La cartella resta \
su questo PC: mandala solo se vuoi.";

/// Riscrive `log.txt` e `prestazioni.txt` (dopo ogni foto tenuta: la storia arriva fino a lì).
fn write_log_and_perf(dir: &std::path::Path, report: &BugReport) {
    let r = crate::privacy::Redactor::current(report.player.as_deref());
    let _ = std::fs::write(dir.join("log.txt"), r.redact(&recent_log().join("\n")));
    let perf = format!(
        "{}\n{}\n",
        report.machine,
        crate::perf::history().join("\n")
    );
    let _ = std::fs::write(dir.join("prestazioni.txt"), r.redact(&perf));
}

fn write_log_and_note(dir: &std::path::Path, text: &str, report: &BugReport) {
    write_log_and_perf(dir, report);
    let _ = std::fs::write(
        dir.join("nota.txt"),
        format!(
            "Versione: {}\n{CONTENTS}\n\n{}\n",
            crate::version::GAME_VERSION,
            text.trim()
        ),
    );
}

/// Aggiunge la nota a quella della segnalazione (le inquadrature successive possono precisarla).
fn append_note(dir: &std::path::Path, n: u32, text: &str) {
    let path = dir.join("nota.txt");
    let mut note = std::fs::read_to_string(&path).unwrap_or_default();
    note.push_str(&format!("\nInquadratura {n}: {}\n", text.trim()));
    let _ = std::fs::write(path, note);
}

/// Cosa fare della foto appena fatta, scelto nella casella della nota.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoteChoice {
    /// Nella segnalazione in corso (la prima foto la apre); la nota, se c'è, si aggiunge.
    Here,
    /// Una segnalazione nuova, con la sua cartella (solo dalle inquadrature successive).
    New,
    /// Niente segnalazione: la foto e lo stato appena fatti si cancellano (con la cartella, se
    /// era la prima foto).
    Cancel,
}

/// Chiude la casella secondo la scelta. Ogni foto tenuta riscrive anche `log.txt` e
/// `prestazioni.txt` della sua segnalazione: l'ultima foto porta la storia più lunga.
pub fn finish_note(report: &mut BugReport, session: &mut crate::save::Session, choice: NoteChoice) {
    let text = report.text.trim().to_string();
    report.text.clear();
    let Some((shot, dump, n)) = report.taken.take() else {
        return;
    };
    let Some(dir) = report.dir.clone() else {
        return;
    };
    match choice {
        NoteChoice::Cancel => {
            report.moves.push((shot, None, MOVE_WAIT));
            report.moves.push((dump, None, MOVE_WAIT));
            if n == 1 {
                // La cartella era nuova: via anche log, nota e prestazioni; si toglie quando le
                // foto, scritte un attimo dopo, sono cancellate (`move_shots`).
                for f in ["log.txt", "nota.txt", "prestazioni.txt"] {
                    let _ = std::fs::remove_file(dir.join(f));
                }
                report.dir = None;
                report.shots = 0;
            } else {
                report.shots = n - 1;
            }
            session.notify("Segnalazione annullata".to_string());
        }
        NoteChoice::Here if n == 1 => {
            write_log_and_note(&dir, &text, report);
            session.notify(format!("Segnalazione salvata in {}", dir.display()));
        }
        NoteChoice::Here => {
            if !text.is_empty() {
                append_note(&dir, n, &text);
            }
            write_log_and_perf(&dir, report);
            session.notify(format!(
                "Inquadratura {n} aggiunta alla segnalazione in {}",
                dir.display()
            ));
        }
        NoteChoice::New => {
            // La foto appena fatta apre una segnalazione a sé.
            let Some(fresh) = new_report_dir().filter(|d| *d != dir) else {
                if !text.is_empty() {
                    append_note(&dir, n, &text);
                }
                write_log_and_perf(&dir, report);
                session.notify(format!(
                    "Nota aggiunta alla segnalazione in {}",
                    dir.display()
                ));
                return;
            };
            let (first_shot, first_dump) = shot_names(1);
            report
                .moves
                .push((shot, Some(fresh.join(first_shot)), MOVE_WAIT));
            report
                .moves
                .push((dump, Some(fresh.join(first_dump)), MOVE_WAIT));
            write_log_and_note(&fresh, &text, report);
            report.dir = Some(fresh.clone());
            report.shots = 1;
            session.notify(format!("Segnalazione salvata in {}", fresh.display()));
        }
    }
}

/// Secondi entro cui la foto deve comparire su disco per essere spostata.
const MOVE_WAIT: f32 = 10.0;

/// Sistema: sposta (o cancella, per «Annulla») le foto e gli stati appena il gioco li ha scritti.
pub fn move_shots(time: Res<Time<Real>>, mut report: ResMut<BugReport>) {
    if report.moves.is_empty() {
        return;
    }
    let dt = time.delta_secs();
    report.moves.retain_mut(|(from, to, left)| {
        match to {
            Some(to) if from.exists() && std::fs::rename(&*from, &*to).is_ok() => return false,
            None if from.exists() && std::fs::remove_file(&*from).is_ok() => {
                // Se era la prima foto la cartella resta vuota: via anche lei (se non lo è, resta).
                if let Some(dir) = from.parent() {
                    let _ = std::fs::remove_dir(dir);
                }
                return false;
            }
            _ => {}
        }
        *left -= dt;
        if *left <= 0.0 {
            warn!("[BUG] {} non spostato o cancellato", from.display());
            return false;
        }
        true
    });
}

/// Sistema (egui): la casella della nota, dopo la foto. Invio con Ctrl salva; Esc chiude senza testo.
pub fn bug_note_window(
    mut contexts: bevy_egui::EguiContexts,
    keys: Res<ButtonInput<KeyCode>>,
    mut report: ResMut<BugReport>,
    mut session: ResMut<crate::save::Session>,
    mut next: ResMut<NextState<crate::AppState>>,
) {
    use bevy_egui::egui;
    let Ok(ctx) = contexts.ctx_mut() else {
        return;
    };
    let n = report.taken.as_ref().map_or(1, |t| t.2);
    // Ctrl+Invio tiene la foto in questa segnalazione (con la nota, se c'è); Esc la tiene senza
    // nota. «Annulla» e «Segnalazione nuova» sono pulsanti.
    let ctrl = keys.pressed(KeyCode::ControlLeft) || keys.pressed(KeyCode::ControlRight);
    let mut choice = if keys.just_pressed(KeyCode::Escape) {
        report.text.clear();
        Some(NoteChoice::Here)
    } else if ctrl && (keys.just_pressed(KeyCode::Enter) || keys.just_pressed(KeyCode::NumpadEnter))
    {
        Some(NoteChoice::Here)
    } else {
        None
    };
    egui::Window::new("Segnala un problema")
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
        .show(ctx, |ui| {
            ui.set_width(560.0);
            ui.label(if n == 1 {
                "Foto e stato salvati. Scrivi cosa non va:".to_string()
            } else {
                format!(
                    "Inquadratura {n} della stessa segnalazione. Puoi aggiungere una nota, oppure \
                     aprire una segnalazione nuova per un altro problema:"
                )
            });
            ui.add_space(6.0);
            ui.add(
                egui::TextEdit::multiline(&mut report.text)
                    .desired_rows(5)
                    .desired_width(f32::INFINITY)
                    .hint_text("Cosa è successo, cosa ti aspettavi, se si ripete…"),
            )
            .request_focus();
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                let keep = if n == 1 {
                    "Salva (Ctrl+Invio)"
                } else {
                    "Aggiungi a questa segnalazione (Ctrl+Invio)"
                };
                if ui.button(keep).clicked() {
                    choice = Some(NoteChoice::Here);
                }
                if n > 1 && ui.button("Segnalazione nuova").clicked() {
                    choice = Some(NoteChoice::New);
                }
                if ui.button("Senza nota (Esc)").clicked() {
                    report.text.clear();
                    choice = Some(NoteChoice::Here);
                }
                if ui
                    .button("Annulla")
                    .on_hover_text(if n == 1 {
                        "Niente segnalazione: foto e stato si cancellano"
                    } else {
                        "Questa inquadratura si cancella; la segnalazione resta"
                    })
                    .clicked()
                {
                    choice = Some(NoteChoice::Cancel);
                }
            });
        });
    let Some(choice) = choice else {
        return;
    };
    finish_note(&mut report, &mut session, choice);
    next.set(report.back.take().unwrap_or(crate::AppState::Playing));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Una segnalazione finta in una cartella temporanea, con la foto `n` appena «fatta».
    fn fake(name: &str, n: u32) -> (BugReport, std::path::PathBuf) {
        let dir =
            std::env::temp_dir().join(format!("planet-one-test-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let (shot, dump) = shot_names(n);
        for f in [
            &shot,
            &dump,
            &"nota.txt".to_string(),
            &"log.txt".to_string(),
        ] {
            std::fs::write(dir.join(f), "x").unwrap();
        }
        let report = BugReport {
            dir: Some(dir.clone()),
            shots: n,
            taken: Some((dir.join(shot), dir.join(dump), n)),
            ..Default::default()
        };
        (report, dir)
    }

    /// Esegue le cancellazioni e gli spostamenti in attesa, come `move_shots`.
    fn flush(report: &mut BugReport) {
        for (from, to, _) in report.moves.drain(..) {
            match to {
                Some(to) => {
                    let _ = std::fs::rename(&from, &to);
                }
                None => {
                    let _ = std::fs::remove_file(&from);
                    if let Some(d) = from.parent() {
                        let _ = std::fs::remove_dir(d);
                    }
                }
            }
        }
    }

    #[test]
    fn cancelling_the_first_shot_removes_the_report() {
        let (mut report, dir) = fake("annulla-1", 1);
        let mut session = crate::save::Session::default();
        finish_note(&mut report, &mut session, NoteChoice::Cancel);
        flush(&mut report);
        assert!(
            !dir.exists(),
            "la cartella della segnalazione annullata resta"
        );
        assert!(report.dir.is_none());
    }

    #[test]
    fn cancelling_a_later_shot_keeps_the_report() {
        let (mut report, dir) = fake("annulla-2", 2);
        let mut session = crate::save::Session::default();
        finish_note(&mut report, &mut session, NoteChoice::Cancel);
        flush(&mut report);
        assert!(dir.join("nota.txt").exists());
        assert!(!dir.join("schermo-2.png").exists());
        assert_eq!(report.shots, 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_note_on_a_later_shot_is_added_to_the_same_report() {
        let (mut report, dir) = fake("aggiungi", 2);
        let mut session = crate::save::Session::default();
        report.text = "anche da qui".into();
        finish_note(&mut report, &mut session, NoteChoice::Here);
        let note = std::fs::read_to_string(dir.join("nota.txt")).unwrap();
        assert!(note.contains("Inquadratura 2: anche da qui"), "{note}");
        assert!(
            dir.join("prestazioni.txt").exists(),
            "prestazioni non riscritte"
        );
        assert!(dir.join("schermo-2.png").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn later_shots_are_numbered() {
        assert_eq!(shot_names(1).0, "schermo.png");
        assert_eq!(
            shot_names(3),
            ("schermo-3.png".into(), "stato-3.json".into())
        );
    }

    #[test]
    fn colours_are_removed() {
        assert_eq!(
            strip_ansi("\u{1b}[2m10:00\u{1b}[0m INFO ok"),
            "10:00 INFO ok"
        );
        assert_eq!(strip_ansi("senza colori"), "senza colori");
    }
}
