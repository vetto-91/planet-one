//! L'hardware del PC e il consiglio sull'IA locale (ADR 0072).
//!
//! Al primo avvio il gioco chiede se installare l'IA dei dialoghi: per consigliare guarda la RAM,
//! la scheda video (e la sua memoria, se si sa), i core e lo spazio libero nella cartella dati.
//! Le soglie di ogni modello vengono da `assets/ai/modelli.txt` (`catalog`). Nessuna misura esce
//! dal PC.

use super::catalog::ModelInfo;
use one_engine::prelude::*;
use std::sync::{Mutex, OnceLock};

/// Il tipo di scheda video (da `RenderAdapterInfo`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum GpuKind {
    Discrete,
    Integrated,
    /// Disegno sul processore (llvmpipe e simili).
    Cpu,
    #[default]
    Unknown,
}

/// Ciò che si sa del PC.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Hardware {
    /// RAM totale (GB).
    pub ram_gb: Option<f32>,
    pub cores: usize,
    pub gpu_name: String,
    pub gpu_kind: GpuKind,
    /// Memoria della scheda video (GB), se si sa (`nvidia-smi`).
    pub vram_gb: Option<f32>,
    /// Spazio libero nella cartella dati (GB).
    pub disk_free_gb: Option<f32>,
}

/// Quanto è adatto il PC a un modello.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    /// Consigliata.
    Good,
    /// Possibile, con qualche avviso.
    Maybe,
    /// Sconsigliata.
    Bad,
}

impl Level {
    pub fn label(self) -> &'static str {
        match self {
            Level::Good => "consigliata",
            Level::Maybe => "possibile, con qualche rischio",
            Level::Bad => "sconsigliata",
        }
    }
}

/// Il consiglio per un modello, con le ragioni.
#[derive(Clone, Debug, PartialEq)]
pub struct Advice {
    pub level: Level,
    pub reasons: Vec<String>,
}

/// Il testo che accompagna un consiglio non pieno.
pub const RISK_NOTE: &str = "Potresti avere problemi (dialoghi lenti o gioco a scatti). In caso, \
spegni l'IA nelle Impostazioni (scheda Gioco) e riavvia il gioco.";

/// Ollama e il margine: lo spazio che serve oltre al modello (GB).
pub const OLLAMA_GB: f32 = 2.5;

/// Il consiglio per `model` su questo PC. `extra_gb`: altro da scaricare insieme (Ollama, voci).
pub fn advise(hw: &Hardware, model: &ModelInfo, extra_gb: f32) -> Advice {
    let mut level = Level::Good;
    let mut reasons = Vec::new();
    let mut worse = |l: Level, why: String, level: &mut Level| {
        *level = (*level).max(l);
        reasons.push(why);
    };
    match hw.ram_gb {
        Some(ram) if ram + 0.5 < model.ram_gb => worse(
            Level::Bad,
            format!(
                "RAM: {ram:.0} GB, questo modello ne vuole almeno {:.0}",
                model.ram_gb
            ),
            &mut level,
        ),
        Some(ram) if ram < model.ram_gb + 4.0 => worse(
            Level::Maybe,
            format!("RAM: {ram:.0} GB, appena sufficienti per il gioco e l'IA insieme"),
            &mut level,
        ),
        Some(_) => {}
        None => worse(
            Level::Maybe,
            "RAM: non sono riuscito a misurarla".into(),
            &mut level,
        ),
    }
    match hw.gpu_kind {
        GpuKind::Cpu => worse(
            Level::Bad,
            "la grafica è disegnata dal processore: con l'IA il gioco sarebbe lentissimo".into(),
            &mut level,
        ),
        GpuKind::Integrated => worse(
            Level::Maybe,
            "scheda video integrata: l'IA girerà sul processore, risposte lente (anche decine di \
             secondi)"
                .into(),
            &mut level,
        ),
        GpuKind::Discrete | GpuKind::Unknown => {
            if let Some(vram) = hw.vram_gb
                && vram + 0.3 < model.vram_gb
            {
                worse(
                    Level::Maybe,
                    format!(
                        "memoria video: {vram:.0} GB, il modello ne vorrebbe {:.0}: in parte \
                         girerà sul processore, più lento",
                        model.vram_gb
                    ),
                    &mut level,
                );
            }
        }
    }
    if hw.cores > 0 && hw.cores < 4 {
        worse(
            Level::Maybe,
            format!(
                "processore con {} core: le risposte saranno lente",
                hw.cores
            ),
            &mut level,
        );
    }
    if let Some(free) = hw.disk_free_gb {
        let need = model.size_gb + extra_gb;
        if free < need {
            worse(
                Level::Bad,
                format!("spazio libero: {free:.0} GB, ne servono circa {need:.0}"),
                &mut level,
            );
        }
    }
    Advice { level, reasons }
}

/// Il modello consigliato: il più grande che va bene, poi il più piccolo possibile, poi quello
/// predefinito.
pub fn pick<'a>(hw: &Hardware, models: &'a [ModelInfo], extra_gb: f32) -> Option<&'a ModelInfo> {
    let level = |m: &ModelInfo| advise(hw, m, extra_gb).level;
    let mut good: Vec<&ModelInfo> = models.iter().filter(|m| level(m) == Level::Good).collect();
    good.sort_by(|a, b| a.size_gb.total_cmp(&b.size_gb));
    if let Some(m) = good.last() {
        return Some(m);
    }
    let mut maybe: Vec<&ModelInfo> = models.iter().filter(|m| level(m) == Level::Maybe).collect();
    maybe.sort_by(|a, b| a.size_gb.total_cmp(&b.size_gb));
    maybe
        .first()
        .copied()
        .or_else(|| models.iter().find(|m| m.default))
        .or(models.first())
}

/// Una scheda AMD dedicata (Radeon): l'IA la usa solo col supporto ROCm di Ollama.
pub fn amd_gpu(hw: &Hardware) -> bool {
    let name = hw.gpu_name.to_lowercase();
    hw.gpu_kind == GpuKind::Discrete && (name.contains("radeon") || name.contains("amd"))
}

/// Una riga per il menu: «NVIDIA GeForce RTX 3080 Ti · 12 GB · RAM 32 GB · 24 core · 400 GB liberi».
pub fn summary(hw: &Hardware) -> String {
    let mut parts = Vec::new();
    let gpu = if hw.gpu_name.is_empty() {
        "scheda video non nota".to_string()
    } else {
        let kind = match hw.gpu_kind {
            GpuKind::Integrated => " (integrata)",
            GpuKind::Cpu => " (sul processore)",
            _ => "",
        };
        format!("{}{kind}", hw.gpu_name)
    };
    parts.push(match hw.vram_gb {
        Some(v) => format!("{gpu} · {v:.0} GB"),
        None => gpu,
    });
    if let Some(r) = hw.ram_gb {
        parts.push(format!("RAM {r:.0} GB"));
    }
    if hw.cores > 0 {
        parts.push(format!("{} core", hw.cores));
    }
    if let Some(d) = hw.disk_free_gb {
        parts.push(format!("{d:.0} GB liberi"));
    }
    parts.join(" · ")
}

// --- Misure --------------------------------------------------------------------------------------

/// Nome e tipo della scheda video, messi da `read_adapter` all'avvio.
static GPU: Mutex<Option<(String, GpuKind)>> = Mutex::new(None);
/// Le misure lente (RAM, VRAM, disco): una volta sola, in una thread.
static MEASURED: OnceLock<Hardware> = OnceLock::new();

/// L'hardware del PC; la prima volta misura (qualche decimo di secondo con `nvidia-smi`).
pub fn get() -> Hardware {
    let mut hw = MEASURED.get_or_init(measure).clone();
    if let Ok(g) = GPU.lock()
        && let Some((name, kind)) = g.clone()
    {
        hw.gpu_name = name;
        hw.gpu_kind = kind;
    }
    // Lo spazio libero cambia con i download: si rimisura ogni volta (è immediato).
    hw.disk_free_gb = disk_free_gb(&super::tts::data_dir());
    hw
}

/// Avvia le misure lente in una thread, così quando serve il consiglio sono già pronte.
pub fn warm_up() {
    std::thread::spawn(|| {
        let hw = get();
        info!("[IA] hardware: {}", summary(&hw));
    });
}

fn measure() -> Hardware {
    Hardware {
        ram_gb: ram_gb(),
        cores: std::thread::available_parallelism().map_or(0, |n| n.get()),
        vram_gb: nvidia_vram_gb(),
        ..Default::default()
    }
}

/// Sistema (avvio): nome e tipo della scheda video dal renderer.
pub fn read_adapter(info: Option<Res<one_engine::render::renderer::RenderAdapterInfo>>) {
    let Some(info) = info else {
        return;
    };
    // Come `graphics::pick_preset_for_adapter`: il tipo si legge dal nome della variante.
    let kind = match format!("{:?}", info.device_type).as_str() {
        "DiscreteGpu" => GpuKind::Discrete,
        "IntegratedGpu" => GpuKind::Integrated,
        "Cpu" => GpuKind::Cpu,
        _ => GpuKind::Unknown,
    };
    if let Ok(mut g) = GPU.lock() {
        *g = Some((info.name.clone(), kind));
    }
}

#[cfg(target_os = "linux")]
fn ram_gb() -> Option<f32> {
    let text = std::fs::read_to_string("/proc/meminfo").ok()?;
    parse_meminfo(&text)
}

/// `MemTotal:       32601640 kB` → GB.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn parse_meminfo(text: &str) -> Option<f32> {
    let line = text.lines().find(|l| l.starts_with("MemTotal:"))?;
    let kb: f32 = line.split_whitespace().nth(1)?.parse().ok()?;
    Some(kb / 1024.0 / 1024.0)
}

#[cfg(target_os = "macos")]
fn ram_gb() -> Option<f32> {
    let mut size: u64 = 0;
    let mut len = std::mem::size_of::<u64>();
    let name = c"hw.memsize";
    // SAFETY: `sysctlbyname` scrive al più `len` byte in `size`, che è un u64.
    let ok = unsafe {
        libc::sysctlbyname(
            name.as_ptr(),
            (&mut size as *mut u64).cast(),
            &mut len,
            std::ptr::null_mut(),
            0,
        )
    } == 0;
    ok.then(|| size as f32 / 1024.0 / 1024.0 / 1024.0)
}

#[cfg(target_os = "windows")]
fn ram_gb() -> Option<f32> {
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    // SAFETY: la struttura è inizializzata a zero con la sua dimensione, come chiede l'API.
    unsafe {
        let mut st: MEMORYSTATUSEX = std::mem::zeroed();
        st.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
        (GlobalMemoryStatusEx(&mut st) != 0)
            .then(|| st.ullTotalPhys as f32 / 1024.0 / 1024.0 / 1024.0)
    }
}

#[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
fn ram_gb() -> Option<f32> {
    None
}

/// Memoria della scheda NVIDIA, se c'è `nvidia-smi` (MiB → GB).
fn nvidia_vram_gb() -> Option<f32> {
    let mut cmd = std::process::Command::new("nvidia-smi");
    cmd.args(["--query-gpu=memory.total", "--format=csv,noheader,nounits"]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let out = cmd.output().ok()?;
    if !out.status.success() {
        return None;
    }
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|l| l.trim().parse::<f32>().ok())
        .reduce(f32::max)
        .map(|mib| mib / 1024.0)
}

/// Spazio libero sul disco di `dir` (o della prima cartella che esiste sopra).
fn disk_free_gb(dir: &std::path::Path) -> Option<f32> {
    let mut p = dir;
    while !p.exists() {
        p = p.parent()?;
    }
    free_bytes(p).map(|b| b as f32 / 1024.0 / 1024.0 / 1024.0)
}

#[cfg(unix)]
fn free_bytes(p: &std::path::Path) -> Option<u64> {
    use std::os::unix::ffi::OsStrExt;
    let c = std::ffi::CString::new(p.as_os_str().as_bytes()).ok()?;
    // SAFETY: `statvfs` riempie la struttura; il percorso è una stringa C valida.
    unsafe {
        let mut st: libc::statvfs = std::mem::zeroed();
        (libc::statvfs(c.as_ptr(), &mut st) == 0).then(|| st.f_bavail as u64 * st.f_frsize as u64)
    }
}

#[cfg(windows)]
fn free_bytes(p: &std::path::Path) -> Option<u64> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
    let wide: Vec<u16> = p.as_os_str().encode_wide().chain([0]).collect();
    let mut free: u64 = 0;
    // SAFETY: percorso terminato da zero; gli altri puntatori possono essere nulli.
    let ok = unsafe {
        GetDiskFreeSpaceExW(
            wide.as_ptr(),
            &mut free,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        )
    } != 0;
    ok.then_some(free)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn model(size: f32, ram: f32, vram: f32) -> ModelInfo {
        ModelInfo {
            name: format!("m{size}"),
            label: String::new(),
            size_gb: size,
            ram_gb: ram,
            vram_gb: vram,
            description: String::new(),
            default: false,
        }
    }

    fn pc(ram: f32, kind: GpuKind, vram: Option<f32>, disk: f32) -> Hardware {
        Hardware {
            ram_gb: Some(ram),
            cores: 8,
            gpu_name: "scheda".into(),
            gpu_kind: kind,
            vram_gb: vram,
            disk_free_gb: Some(disk),
        }
    }

    #[test]
    fn a_strong_pc_is_advised_and_a_weak_one_is_warned() {
        let m = model(9.6, 16.0, 8.0);
        let strong = pc(32.0, GpuKind::Discrete, Some(12.0), 500.0);
        assert_eq!(advise(&strong, &m, OLLAMA_GB).level, Level::Good);
        // RAM appena sufficiente, scheda integrata: si può, con avvisi.
        let laptop = pc(16.0, GpuKind::Integrated, None, 500.0);
        let a = advise(&laptop, &m, OLLAMA_GB);
        assert_eq!(a.level, Level::Maybe);
        assert_eq!(a.reasons.len(), 2, "{:?}", a.reasons);
        // Poca RAM o poco disco: sconsigliata.
        assert_eq!(
            advise(&pc(8.0, GpuKind::Discrete, None, 500.0), &m, OLLAMA_GB).level,
            Level::Bad
        );
        assert_eq!(
            advise(&pc(32.0, GpuKind::Discrete, None, 5.0), &m, OLLAMA_GB).level,
            Level::Bad
        );
        // Memoria video sotto il consigliato.
        assert_eq!(
            advise(
                &pc(32.0, GpuKind::Discrete, Some(6.0), 500.0),
                &m,
                OLLAMA_GB
            )
            .level,
            Level::Maybe
        );
    }

    #[test]
    fn the_pick_is_the_largest_model_that_fits() {
        let models = vec![
            model(3.0, 8.0, 4.0),
            model(9.6, 16.0, 8.0),
            model(20.0, 32.0, 16.0),
        ];
        let mid = pc(32.0, GpuKind::Discrete, Some(12.0), 500.0);
        assert_eq!(pick(&mid, &models, OLLAMA_GB).unwrap().size_gb, 9.6);
        // Su un portatile con la scheda integrata, il più piccolo possibile.
        let laptop = pc(16.0, GpuKind::Integrated, None, 500.0);
        assert_eq!(pick(&laptop, &models, OLLAMA_GB).unwrap().size_gb, 3.0);
    }

    #[test]
    fn only_discrete_radeon_cards_count_as_amd() {
        let mut hw = pc(32.0, GpuKind::Discrete, Some(16.0), 500.0);
        hw.gpu_name = "AMD Radeon RX 7800 XT".into();
        assert!(amd_gpu(&hw));
        hw.gpu_kind = GpuKind::Integrated;
        assert!(!amd_gpu(&hw), "le grafiche integrate AMD non usano ROCm");
        hw.gpu_kind = GpuKind::Discrete;
        hw.gpu_name = "NVIDIA GeForce RTX 3080 Ti".into();
        assert!(!amd_gpu(&hw));
    }

    #[test]
    fn meminfo_is_read_in_gigabytes() {
        let gb = parse_meminfo("MemTotal:       33554432 kB\nMemFree: 1 kB\n").unwrap();
        assert!((gb - 32.0).abs() < 0.01);
    }
}
