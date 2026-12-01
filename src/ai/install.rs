//! Installazione guidata dell'IA locale dal gioco (ADR 0072): Ollama, i modelli e le voci.
//!
//! Il gioco non ha TLS (ADR 0005): i programmi li scarica il `curl` di sistema, dalle stesse fonti
//! fissate di `scripts/setup_ai.sh` (Ollama dalla release ufficiale, controllata con lo SHA-256
//! pubblicato; Piper e le voci italiane). Il gioco controlla l'hash e scompatta da sé. I modelli li
//! scarica Ollama dalla sua libreria, chiesti dal gioco sul loopback (`ollama::pull`).
//!
//! Tutto gira in una thread: lo stato si legge con [`progress`], si annulla con [`cancel`]. Un
//! lavoro alla volta. Per le prove senza internet `PLANET_ONE_AI_MIRROR` sostituisce le fonti con
//! un server locale (`<mirror>/ollama/…`, `<mirror>/piper/…`, `<mirror>/voices/…`).

use super::{ollama, server, tts};
use bevy::prelude::*;
use std::io::{Read, Write};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// La versione di Ollama, la stessa di `scripts/setup_ai.sh` (ADR 0063).
pub const OLLAMA_TAG: &str = "v0.40.18";
const OLLAMA_URL: &str = "https://github.com/ollama/ollama/releases/download";
const PIPER_TAG: &str = "2023.11.14-2";
const PIPER_URL: &str = "https://github.com/rhasspy/piper/releases/download";
const VOICES_URL: &str = "https://huggingface.co/rhasspy/piper-voices/resolve/main/it/it_IT";
/// Le voci base dei profili dei personaggi (come `GAME_VOICES` dello script, ADR 0069).
pub const GAME_VOICES: [(&str, &str); 3] = [
    ("riccardo", "x_low"),
    ("paola", "medium"),
    ("serena", "medium"),
];
/// La scheda di licenza di una voce (va mostrata prima di scaricarla, ADR 0006).
pub fn voice_card(name: &str, quality: &str) -> String {
    format!(
        "https://huggingface.co/rhasspy/piper-voices/blob/main/it/it_IT/{name}/{quality}/MODEL_CARD"
    )
}
/// GB circa di Ollama e delle voci, per il consiglio sullo spazio.
pub const OLLAMA_DOWNLOAD_GB: f32 = 1.7;
pub const VOICES_DOWNLOAD_GB: f32 = 0.2;

/// Che cosa fare.
#[derive(Clone, Debug, PartialEq)]
pub enum Job {
    /// Ollama (se manca), il modello e, se chiesto, le voci.
    Setup { model: String, voices: bool },
    /// Solo un modello (Ollama già installato).
    Model(String),
    /// Toglie un modello.
    Delete(String),
    /// Solo Piper e le voci.
    Voices,
}

/// I passi di un lavoro.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Ollama,
    Check,
    Unpack,
    Start,
    Model,
    Voices,
    Delete,
}

impl Step {
    pub fn label(self) -> &'static str {
        match self {
            Step::Ollama => "Scarico Ollama",
            Step::Check => "Controllo l'archivio",
            Step::Unpack => "Scompatto",
            Step::Start => "Avvio Ollama",
            Step::Model => "Scarico il modello",
            Step::Voices => "Scarico le voci",
            Step::Delete => "Tolgo il modello",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepState {
    Waiting,
    Running,
    Done,
    Skipped,
    Failed,
}

/// Lo stato di un lavoro, letto dall'interfaccia.
#[derive(Clone, Debug, Default)]
pub struct Progress {
    pub running: bool,
    /// Il lavoro (per il titolo): «Installazione», «Gemma 4 E4B»…
    pub title: String,
    pub steps: Vec<(Step, StepState)>,
    /// Byte fatti e totali del passo in corso (0 totali: non si sa).
    pub done: u64,
    pub total: u64,
    /// Byte al secondo (media mobile).
    pub speed: f64,
    /// Una riga sul passo in corso («voce paola (2/3)», «pulling manifest»…).
    pub detail: String,
    /// Finito: bene (`error` vuoto) o male.
    pub finished: bool,
    pub error: Option<String>,
    /// Il lavoro finito (per chi aspetta: il menu accende l'IA dopo un'installazione).
    pub last_job: Option<Job>,
    /// Numero del lavoro (cresce a ogni avvio): chi applica il risultato lo fa una volta sola.
    pub serial: u64,
}

impl Progress {
    /// La frazione del passo in corso (0..1), se si sa.
    pub fn fraction(&self) -> Option<f32> {
        (self.total > 0).then(|| (self.done as f64 / self.total as f64).min(1.0) as f32)
    }

    /// Il passo in corso.
    pub fn current(&self) -> Option<Step> {
        self.steps
            .iter()
            .find(|(_, s)| *s == StepState::Running)
            .map(|(s, _)| *s)
    }

    /// Una riga per i menu: «IA: scarico il modello 43%».
    pub fn line(&self) -> Option<String> {
        if !self.running {
            return None;
        }
        let step = self.current()?;
        Some(match self.fraction() {
            Some(f) => format!("IA: {} {:.0}%", step.label().to_lowercase(), f * 100.0),
            None => format!("IA: {}…", step.label().to_lowercase()),
        })
    }
}

static PROGRESS: Mutex<Option<Progress>> = Mutex::new(None);
static CANCEL: AtomicBool = AtomicBool::new(false);
static SERIAL: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Lo stato dell'ultimo lavoro (o niente).
pub fn progress() -> Option<Progress> {
    PROGRESS.lock().ok().and_then(|p| p.clone())
}

/// C'è un lavoro in corso?
pub fn busy() -> bool {
    progress().is_some_and(|p| p.running)
}

/// Interrompe il lavoro in corso (i file a metà restano: la prossima volta si riprende).
pub fn cancel() {
    CANCEL.store(true, Ordering::Relaxed);
}

/// Dimentica un lavoro finito (la finestra torna alla scelta).
pub fn clear() {
    if let Ok(mut p) = PROGRESS.lock()
        && p.as_ref().is_some_and(|p| !p.running)
    {
        *p = None;
    }
}

/// Avvia un lavoro; `false` se ce n'è già uno. `host`: l'Ollama da usare se il gioco non ha il suo
/// (`ai_host`).
pub fn start(job: Job, host: String) -> bool {
    let Ok(mut p) = PROGRESS.lock() else {
        return false;
    };
    if p.as_ref().is_some_and(|p| p.running) {
        return false;
    }
    let steps: Vec<Step> = match &job {
        Job::Setup { voices, .. } => {
            let mut s = vec![
                Step::Ollama,
                Step::Check,
                Step::Unpack,
                Step::Start,
                Step::Model,
            ];
            if *voices {
                s.push(Step::Voices);
            }
            s
        }
        Job::Model(_) => vec![Step::Start, Step::Model],
        Job::Delete(_) => vec![Step::Start, Step::Delete],
        Job::Voices => vec![Step::Voices],
    };
    let title = match &job {
        Job::Setup { .. } => "Installazione dell'IA".to_string(),
        Job::Model(m) => model_label(m),
        Job::Delete(m) => format!("Tolgo {}", model_label(m)),
        Job::Voices => "Le voci dei personaggi".to_string(),
    };
    *p = Some(Progress {
        running: true,
        title,
        steps: steps.into_iter().map(|s| (s, StepState::Waiting)).collect(),
        serial: SERIAL.fetch_add(1, Ordering::Relaxed) + 1,
        ..Default::default()
    });
    CANCEL.store(false, Ordering::Relaxed);
    info!("[IA] installazione: inizio {job:?}");
    std::thread::spawn(move || {
        let result = run(&job, &host);
        update(|p| {
            p.running = false;
            p.finished = true;
            p.last_job = Some(job.clone());
            if let Err(e) = &result {
                for s in &mut p.steps {
                    if s.1 == StepState::Running {
                        s.1 = StepState::Failed;
                    }
                }
                p.error = Some(e.clone());
            }
        });
        match result {
            Ok(()) => info!("[IA] installazione: fatto"),
            Err(e) => warn!("[IA] installazione: {e}"),
        }
    });
    true
}

fn model_label(name: &str) -> String {
    super::catalog::find(name).map_or_else(|| name.to_string(), |m| m.label.clone())
}

fn update(f: impl FnOnce(&mut Progress)) {
    if let Ok(mut p) = PROGRESS.lock()
        && let Some(p) = p.as_mut()
    {
        f(p);
    }
}

fn set_step(step: Step, state: StepState) {
    update(|p| {
        if let Some(s) = p.steps.iter_mut().find(|s| s.0 == step) {
            s.1 = state;
        }
        if state == StepState::Running {
            p.done = 0;
            p.total = 0;
            p.speed = 0.0;
            p.detail.clear();
        }
    });
}

/// Misura la velocità fra un aggiornamento e l'altro.
struct Meter {
    last: Instant,
    bytes: u64,
}

impl Meter {
    fn new() -> Self {
        Self {
            last: Instant::now(),
            bytes: 0,
        }
    }

    fn report(&mut self, done: u64, total: u64) {
        let dt = self.last.elapsed().as_secs_f64();
        let speed = if dt > 0.2 && done >= self.bytes {
            let s = (done - self.bytes) as f64 / dt;
            self.last = Instant::now();
            self.bytes = done;
            Some(s)
        } else {
            None
        };
        update(|p| {
            p.done = done;
            p.total = total;
            if let Some(s) = speed {
                p.speed = if p.speed > 0.0 {
                    p.speed * 0.7 + s * 0.3
                } else {
                    s
                };
            }
        });
    }
}

fn cancelled() -> Result<(), String> {
    if CANCEL.load(Ordering::Relaxed) {
        Err("annullato".into())
    } else {
        Ok(())
    }
}

fn run(job: &Job, host: &str) -> Result<(), String> {
    match job {
        Job::Setup { model, voices } => {
            install_ollama()?;
            let base = start_server(host)?;
            pull_model(&base, model)?;
            if *voices {
                install_voices()?;
            }
            Ok(())
        }
        Job::Model(model) => {
            let base = start_server(host)?;
            pull_model(&base, model)
        }
        Job::Delete(model) => {
            let base = start_server(host)?;
            set_step(Step::Delete, StepState::Running);
            ollama::delete(&base, model)?;
            set_step(Step::Delete, StepState::Done);
            Ok(())
        }
        Job::Voices => install_voices(),
    }
}

// --- Ollama --------------------------------------------------------------------------------------

/// L'archivio di Ollama per questo sistema (come `setup_ai.sh` e `setup_ai.ps1`).
pub fn ollama_archive() -> Option<&'static str> {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("linux", "x86_64") => Some("ollama-linux-amd64.tar.zst"),
        ("linux", "aarch64") => Some("ollama-linux-arm64.tar.zst"),
        ("macos", _) => Some("ollama-darwin.tgz"),
        ("windows", "x86_64") => Some("ollama-windows-amd64.zip"),
        _ => None,
    }
}

fn piper_archive() -> Option<&'static str> {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("linux", "x86_64") => Some("piper_linux_x86_64.tar.gz"),
        ("linux", "aarch64") => Some("piper_linux_aarch64.tar.gz"),
        ("macos", "aarch64") => Some("piper_macos_aarch64.tar.gz"),
        ("macos", "x86_64") => Some("piper_macos_x64.tar.gz"),
        ("windows", "x86_64") => Some("piper_windows_amd64.zip"),
        _ => None,
    }
}

/// Le fonti: quelle ufficiali, o il server locale delle prove.
fn source(kind: &str) -> String {
    if let Ok(m) = std::env::var("PLANET_ONE_AI_MIRROR") {
        return format!("{}/{kind}", m.trim_end_matches('/'));
    }
    match kind {
        "ollama" => format!("{OLLAMA_URL}/{OLLAMA_TAG}"),
        "piper" => format!("{PIPER_URL}/{PIPER_TAG}"),
        _ => VOICES_URL.to_string(),
    }
}

fn install_ollama() -> Result<(), String> {
    if server::find_ollama().is_some() {
        for s in [Step::Ollama, Step::Check, Step::Unpack] {
            set_step(s, StepState::Skipped);
        }
        return Ok(());
    }
    let archive = ollama_archive().ok_or(
        "Ollama non ha un pacchetto per questo sistema: usa lo script setup_ai nella cartella del \
         gioco",
    )?;
    let dir = server::ollama_dir();
    let tmp = dir.join(".scarico");
    let url = source("ollama");
    set_step(Step::Ollama, StepState::Running);
    let sums = tmp.join("sha256sum.txt");
    download(&format!("{url}/sha256sum.txt"), &sums, false)?;
    let file = tmp.join(archive);
    download(&format!("{url}/{archive}"), &file, true)?;
    set_step(Step::Ollama, StepState::Done);

    set_step(Step::Check, StepState::Running);
    let text = std::fs::read_to_string(&sums).map_err(|e| e.to_string())?;
    let want = expected_hash(&text, archive).ok_or("hash di Ollama non pubblicato")?;
    let got = sha256_file(&file)?;
    if !got.eq_ignore_ascii_case(&want) {
        let _ = std::fs::remove_file(&file);
        return Err("l'archivio di Ollama non corrisponde all'hash ufficiale: cancellato".into());
    }
    set_step(Step::Check, StepState::Done);

    set_step(Step::Unpack, StepState::Running);
    unpack_into(&file, &dir)?;
    let _ = std::fs::remove_dir_all(&tmp);
    set_step(Step::Unpack, StepState::Done);
    if server::find_ollama().is_none() {
        return Err("Ollama scompattato, ma l'eseguibile non c'è".into());
    }
    Ok(())
}

/// Avvia l'Ollama del gioco (o usa quello già avviato) e ne rende l'indirizzo.
fn start_server(fallback: &str) -> Result<String, String> {
    set_step(Step::Start, StepState::Running);
    if server::find_ollama().is_none() {
        // Nessun Ollama del gioco: si prova quello indicato in `ai_host` (installato a mano).
        let base = ollama::local_base(fallback).ok_or("host non locale")?;
        if ollama::is_up(&base) {
            set_step(Step::Start, StepState::Done);
            return Ok(base);
        }
        return Err("Ollama non è installato".into());
    }
    server::start();
    let until = Instant::now() + Duration::from_secs(90);
    loop {
        cancelled()?;
        match server::state() {
            server::ServerState::Ready(base) => {
                set_step(Step::Start, StepState::Done);
                return Ok(base);
            }
            server::ServerState::Failed => {
                return Err("Ollama non è partito (vedi server.log)".into());
            }
            _ if Instant::now() > until => return Err("Ollama non risponde".into()),
            _ => std::thread::sleep(Duration::from_millis(250)),
        }
    }
}

fn pull_model(base: &str, model: &str) -> Result<(), String> {
    set_step(Step::Model, StepState::Running);
    update(|p| p.detail = model_label(model));
    let mut meter = Meter::new();
    ollama::pull(base, model, &CANCEL, |pr| {
        meter.report(pr.completed, pr.total);
        let status = pr.status.clone();
        update(|p| p.detail = format!("{} · {status}", model_label(model)));
    })?;
    set_step(Step::Model, StepState::Done);
    Ok(())
}

// --- Voci ----------------------------------------------------------------------------------------

fn install_voices() -> Result<(), String> {
    set_step(Step::Voices, StepState::Running);
    let ai = tts::data_dir().join("ai");
    if tts::find_piper().is_none() {
        let archive = piper_archive().ok_or("Piper non ha un pacchetto per questo sistema")?;
        let file = ai.join("piper").join(".scarico").join(archive);
        update(|p| p.detail = "Piper".into());
        download(&format!("{}/{archive}", source("piper")), &file, true)?;
        unpack_into(&file, &ai.join("piper"))?;
        let _ = std::fs::remove_dir_all(ai.join("piper").join(".scarico"));
    }
    let dir = ai.join("voices");
    for (i, (name, q)) in GAME_VOICES.iter().enumerate() {
        let base = format!("it_IT-{name}-{q}");
        update(|p| p.detail = format!("voce {name} ({}/{})", i + 1, GAME_VOICES.len()));
        for ext in ["onnx.json", "onnx"] {
            let dest = dir.join(format!("{base}.{ext}"));
            if dest.is_file() {
                continue;
            }
            let part = dir.join(format!("{base}.{ext}.part"));
            download(
                &format!("{}/{name}/{q}/{base}.{ext}", source("voices")),
                &part,
                ext == "onnx",
            )?;
            std::fs::rename(&part, &dest).map_err(|e| e.to_string())?;
        }
    }
    set_step(Step::Voices, StepState::Done);
    Ok(())
}

// --- Scaricare con curl --------------------------------------------------------------------------

fn command(exe: &str) -> Command {
    #[allow(unused_mut)]
    let mut cmd = Command::new(exe);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    cmd
}

fn curl() -> Result<&'static str, String> {
    let exe = if cfg!(windows) { "curl.exe" } else { "curl" };
    match command(exe).arg("--version").output() {
        Ok(out) if out.status.success() => Ok(exe),
        _ => Err(if cfg!(windows) {
            "manca curl (c'è da Windows 10 in poi): usa installa_ia.bat nella cartella del gioco"
                .into()
        } else {
            "manca curl: installalo (per esempio «sudo apt install curl») o usa ./setup_ai.sh"
                .into()
        }),
    }
}

/// Quanto pesa il file all'indirizzo (l'ultimo `Content-Length` dopo i reindirizzamenti).
fn remote_size(exe: &str, url: &str) -> Option<u64> {
    let out = command(exe)
        .args(["-sIL", "--max-time", "30", url])
        .output()
        .ok()?;
    parse_content_length(&String::from_utf8_lossy(&out.stdout))
}

fn parse_content_length(headers: &str) -> Option<u64> {
    headers
        .lines()
        .filter_map(|l| {
            let (k, v) = l.split_once(':')?;
            k.trim()
                .eq_ignore_ascii_case("content-length")
                .then(|| v.trim().parse::<u64>().ok())?
        })
        .next_back()
        .filter(|n| *n > 0)
}

/// Scarica `url` in `dest` con curl, riprendendo un file a metà. `track`: il progresso va nella
/// barra (i file piccoli no).
fn download(url: &str, dest: &Path, track: bool) -> Result<(), String> {
    cancelled()?;
    let exe = curl()?;
    if let Some(dir) = dest.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    let size = |p: &Path| std::fs::metadata(p).map_or(0, |m| m.len());
    let expected = remote_size(exe, url);
    match expected {
        Some(e) if size(dest) == e => return Ok(()),
        Some(e) if size(dest) > e => {
            let _ = std::fs::remove_file(dest);
        }
        _ => {}
    }
    info!("[IA] scarico {url}");
    let mut child = command(exe)
        .args([
            "-fL",
            "--retry",
            "3",
            "--retry-delay",
            "2",
            "-sS",
            "-C",
            "-",
            "-o",
        ])
        .arg(dest)
        .arg(url)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("curl non parte: {e}"))?;
    let mut meter = Meter::new();
    let status = loop {
        if CANCEL.load(Ordering::Relaxed) {
            let _ = child.kill();
            let _ = child.wait();
            return Err("annullato".into());
        }
        match child.try_wait() {
            Ok(Some(st)) => break st,
            Ok(None) => {
                if track {
                    meter.report(size(dest), expected.unwrap_or(0));
                }
                std::thread::sleep(Duration::from_millis(250));
            }
            Err(e) => return Err(e.to_string()),
        }
    };
    if track {
        meter.report(size(dest), expected.unwrap_or(0));
    }
    let complete = expected.is_none_or(|e| size(dest) == e);
    // 33: si chiedeva il resto di un file già completo.
    if (status.success() || status.code() == Some(33)) && complete && size(dest) > 0 {
        return Ok(());
    }
    let mut err = String::new();
    if let Some(mut e) = child.stderr.take() {
        let _ = e.read_to_string(&mut err);
    }
    Err(format!(
        "scaricamento non riuscito ({}): {}",
        url.rsplit('/').next().unwrap_or(url),
        err.trim().lines().last().unwrap_or("errore di rete")
    ))
}

// --- Controllo e scompattamento -------------------------------------------------------------------

/// L'hash pubblicato per `file` in un `sha256sum.txt` (`<hash>  ./file`, `<hash> *file`…).
pub fn expected_hash(sums: &str, file: &str) -> Option<String> {
    sums.lines().find_map(|l| {
        let mut it = l.split_whitespace();
        let hash = it.next()?;
        let name = it.next()?;
        let name = name.trim_start_matches('*').trim_start_matches("./");
        (name == file).then(|| hash.to_lowercase())
    })
}

/// SHA-256 di un file, con il progresso nella barra.
fn sha256_file(path: &Path) -> Result<String, String> {
    use sha2::{Digest, Sha256};
    let mut f = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let total = f.metadata().map_or(0, |m| m.len());
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    let mut done = 0u64;
    let mut meter = Meter::new();
    loop {
        cancelled()?;
        let n = f.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
        done += n as u64;
        meter.report(done, total);
    }
    Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

/// Un lettore che conta i byte letti (per il progresso dello scompattamento).
struct Counting<R> {
    inner: R,
    read: u64,
    total: u64,
    meter: Meter,
}

impl<R: Read> Read for Counting<R> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if CANCEL.load(Ordering::Relaxed) {
            return Err(std::io::Error::other("annullato"));
        }
        let n = self.inner.read(buf)?;
        self.read += n as u64;
        if self.read % (4 << 20) < n as u64 {
            self.meter.report(self.read, self.total);
        }
        Ok(n)
    }
}

/// Più frame zstd uno dopo l'altro (un archivio può averne più d'uno).
struct ZstdFrames<R: Read> {
    dec: Option<ruzstd::decoding::StreamingDecoder<R, ruzstd::decoding::FrameDecoder>>,
}

impl<R: Read> Read for ZstdFrames<R> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        loop {
            let Some(dec) = self.dec.as_mut() else {
                return Ok(0);
            };
            let n = dec.read(buf)?;
            if n > 0 || buf.is_empty() {
                return Ok(n);
            }
            // Fine di un frame: ce n'è un altro?
            let src = self.dec.take().map(|d| d.into_inner()).expect("decoder");
            match ruzstd::decoding::StreamingDecoder::new_with_max_window_size(src, 1 << 31) {
                Ok(d) => self.dec = Some(d),
                Err(_) => return Ok(0),
            }
        }
    }
}

/// Scompatta `archive` (`.tar.zst`, `.tgz`/`.tar.gz`, `.zip`) in una cartella accanto a `dest`,
/// poi sposta il contenuto in `dest`: un'installazione a metà non lascia un programma rotto.
pub fn unpack_into(archive: &Path, dest: &Path) -> Result<(), String> {
    let name = archive
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or_default()
        .to_string();
    let staging = dest.join(".nuovo");
    let _ = std::fs::remove_dir_all(&staging);
    std::fs::create_dir_all(&staging).map_err(|e| e.to_string())?;
    let file = std::fs::File::open(archive).map_err(|e| e.to_string())?;
    let total = file.metadata().map_or(0, |m| m.len());
    let counting = |f| Counting {
        inner: std::io::BufReader::new(f),
        read: 0,
        total,
        meter: Meter::new(),
    };
    let result = if name.ends_with(".zip") {
        unzip(file, &staging, total)
    } else if name.ends_with(".tar.zst") {
        let dec =
            ruzstd::decoding::StreamingDecoder::new_with_max_window_size(counting(file), 1 << 31)
                .map_err(|e| format!("archivio zstd illeggibile: {e}"))?;
        untar(ZstdFrames { dec: Some(dec) }, &staging)
    } else if name.ends_with(".tgz") || name.ends_with(".tar.gz") {
        untar(flate2::read::GzDecoder::new(counting(file)), &staging)
    } else {
        Err(format!("archivio sconosciuto: {name}"))
    };
    if let Err(e) = result {
        let _ = std::fs::remove_dir_all(&staging);
        return Err(e);
    }
    for entry in std::fs::read_dir(&staging).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let to = dest.join(entry.file_name());
        if to.is_dir() {
            std::fs::remove_dir_all(&to).map_err(|e| e.to_string())?;
        } else if to.exists() {
            std::fs::remove_file(&to).map_err(|e| e.to_string())?;
        }
        std::fs::rename(entry.path(), &to).map_err(|e| e.to_string())?;
    }
    let _ = std::fs::remove_dir_all(&staging);
    Ok(())
}

fn untar(reader: impl Read, dir: &Path) -> Result<(), String> {
    let mut ar = tar::Archive::new(reader);
    ar.set_preserve_permissions(true);
    ar.unpack(dir).map_err(|e| {
        if CANCEL.load(Ordering::Relaxed) {
            "annullato".to_string()
        } else {
            format!("non sono riuscito a scompattare: {e}")
        }
    })
}

fn unzip(file: std::fs::File, dir: &Path, total: u64) -> Result<(), String> {
    let mut zip = zip::ZipArchive::new(file).map_err(|e| format!("zip illeggibile: {e}"))?;
    let mut meter = Meter::new();
    let mut done = 0u64;
    for i in 0..zip.len() {
        cancelled()?;
        let mut f = zip.by_index(i).map_err(|e| e.to_string())?;
        let Some(rel) = f.enclosed_name() else {
            continue;
        };
        let out = dir.join(rel);
        if f.is_dir() {
            std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
            continue;
        }
        if let Some(p) = out.parent() {
            std::fs::create_dir_all(p).map_err(|e| e.to_string())?;
        }
        let mut w = std::fs::File::create(&out).map_err(|e| e.to_string())?;
        std::io::copy(&mut f, &mut w).map_err(|e| e.to_string())?;
        w.flush().map_err(|e| e.to_string())?;
        done += f.compressed_size();
        meter.report(done, total);
    }
    Ok(())
}

/// Per i test: un percorso nella cartella temporanea.
#[cfg(test)]
fn path(p: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(p)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hashes_are_found_with_or_without_a_prefix() {
        let sums = "abc  ./ollama-linux-amd64.tar.zst\nDEF *ollama-darwin.tgz\n123 other.zip\n";
        assert_eq!(
            expected_hash(sums, "ollama-linux-amd64.tar.zst").as_deref(),
            Some("abc")
        );
        assert_eq!(
            expected_hash(sums, "ollama-darwin.tgz").as_deref(),
            Some("def")
        );
        assert_eq!(expected_hash(sums, "ollama-windows-amd64.zip"), None);
    }

    #[test]
    fn the_last_content_length_wins_after_redirects() {
        let h = "HTTP/2 302\r\ncontent-length: 0\r\n\r\nHTTP/2 200\r\nContent-Length: 1234\r\n";
        assert_eq!(parse_content_length(h), Some(1234));
        assert_eq!(parse_content_length("HTTP/2 200\r\n"), None);
    }

    /// Un archivio tar con `bin/ollama` (contenuto «ciao»).
    fn tar_bytes() -> Vec<u8> {
        let mut b = tar::Builder::new(Vec::new());
        let mut h = tar::Header::new_gnu();
        h.set_size(4);
        h.set_mode(0o755);
        h.set_cksum();
        b.append_data(&mut h, "bin/ollama", &b"ciao"[..]).unwrap();
        b.into_inner().unwrap()
    }

    #[test]
    fn tgz_and_zip_archives_unpack_into_place() {
        // .tgz
        let dir = path("planet-one-test-unpack-tgz");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("bin")).unwrap();
        std::fs::write(dir.join("bin").join("vecchio"), "x").unwrap();
        let arc = dir.join("a.tgz");
        let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        gz.write_all(&tar_bytes()).unwrap();
        std::fs::write(&arc, gz.finish().unwrap()).unwrap();
        unpack_into(&arc, &dir).unwrap();
        assert_eq!(
            std::fs::read_to_string(dir.join("bin/ollama")).unwrap(),
            "ciao"
        );
        // La cartella vecchia è sostituita intera, la cartella temporanea sparisce.
        assert!(!dir.join("bin/vecchio").exists());
        assert!(!dir.join(".nuovo").exists());
        // .zip
        let zdir = path("planet-one-test-unpack-zip");
        let _ = std::fs::remove_dir_all(&zdir);
        std::fs::create_dir_all(&zdir).unwrap();
        let zarc = zdir.join("a.zip");
        {
            let mut z = zip::ZipWriter::new(std::fs::File::create(&zarc).unwrap());
            z.start_file("ollama.exe", zip::write::SimpleFileOptions::default())
                .unwrap();
            z.write_all(b"ciao").unwrap();
            z.finish().unwrap();
        }
        unpack_into(&zarc, &zdir).unwrap();
        // .tar.zst
        let sdir = path("planet-one-test-unpack-zst");
        let _ = std::fs::remove_dir_all(&sdir);
        std::fs::create_dir_all(&sdir).unwrap();
        let sarc = sdir.join("a.tar.zst");
        let packed = ruzstd::encoding::compress_to_vec(
            &tar_bytes()[..],
            ruzstd::encoding::CompressionLevel::Fastest,
        );
        std::fs::write(&sarc, packed).unwrap();
        unpack_into(&sarc, &sdir).unwrap();
        assert_eq!(
            std::fs::read_to_string(sdir.join("bin/ollama")).unwrap(),
            "ciao"
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(sdir.join("bin/ollama"))
                .unwrap()
                .permissions()
                .mode();
            assert!(mode & 0o100 != 0, "eseguibile");
        }
        let _ = std::fs::remove_dir_all(&sdir);
        assert_eq!(
            std::fs::read_to_string(zdir.join("ollama.exe")).unwrap(),
            "ciao"
        );
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&zdir);
    }

    #[test]
    fn hashing_a_file_gives_the_known_digest() {
        let p = path("planet-one-test-sha.txt");
        std::fs::write(&p, "abc").unwrap();
        assert_eq!(
            sha256_file(&p).unwrap(),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        let _ = std::fs::remove_file(&p);
    }

    #[test]
    fn every_platform_we_ship_has_an_ollama_archive() {
        if cfg!(any(
            all(target_os = "linux", target_arch = "x86_64"),
            target_os = "macos",
            all(target_os = "windows", target_arch = "x86_64")
        )) {
            assert!(ollama_archive().is_some());
            assert!(piper_archive().is_some());
        }
    }
}
