//! L'elenco delle IA che si possono scaricare per i dialoghi (`assets/ai/modelli.txt`, ADR 0072).
//!
//! Una sezione per modello: nome di Ollama fra parentesi quadre, poi `nome:`, `peso:` (GB da
//! scaricare), `ram:` e `vram:` (GB consigliati), `descrizione:`, e `predefinito: si` su uno solo.
//! Il file si modifica a mano; se manca, vale la copia incorporata nel gioco.

use one_engine::prelude::*;
use std::sync::OnceLock;

const BUILTIN: &str = include_str!("../../assets/ai/modelli.txt");

/// Un modello dell'elenco.
#[derive(Clone, Debug, PartialEq)]
pub struct ModelInfo {
    /// Nome per Ollama (`gemma4:e4b`).
    pub name: String,
    /// Nome da mostrare.
    pub label: String,
    /// GB da scaricare.
    pub size_gb: f32,
    /// RAM consigliata (GB).
    pub ram_gb: f32,
    /// Memoria video consigliata (GB) per farlo girare tutto sulla scheda.
    pub vram_gb: f32,
    pub description: String,
    pub default: bool,
}

/// Legge l'elenco; le sezioni incomplete si saltano (con un avviso nel log).
pub fn parse(text: &str) -> Vec<ModelInfo> {
    let mut out: Vec<ModelInfo> = Vec::new();
    let mut cur: Option<ModelInfo> = None;
    let finish = |m: Option<ModelInfo>, out: &mut Vec<ModelInfo>| {
        let Some(m) = m else {
            return;
        };
        if m.size_gb > 0.0 && m.ram_gb > 0.0 {
            out.push(m);
        } else {
            warn!("[IA] modelli.txt: {} senza peso o RAM, saltato", m.name);
        }
    };
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            finish(cur.take(), &mut out);
            cur = Some(ModelInfo {
                name: name.trim().to_string(),
                label: name.trim().to_string(),
                size_gb: 0.0,
                ram_gb: 0.0,
                vram_gb: 0.0,
                description: String::new(),
                default: false,
            });
            continue;
        }
        let (Some(m), Some((key, value))) = (cur.as_mut(), line.split_once(':')) else {
            continue;
        };
        let value = value.trim();
        let num = || value.replace(',', ".").parse::<f32>().unwrap_or(0.0);
        match key.trim() {
            "nome" => m.label = value.to_string(),
            "peso" => m.size_gb = num(),
            "ram" => m.ram_gb = num(),
            "vram" => m.vram_gb = num(),
            "descrizione" => m.description = value.to_string(),
            "predefinito" => m.default = matches!(value, "si" | "sì"),
            other => warn!("[IA] modelli.txt: chiave sconosciuta «{other}»"),
        }
    }
    finish(cur, &mut out);
    out
}

/// L'elenco del gioco (letto una volta).
pub fn models() -> &'static [ModelInfo] {
    static MODELS: OnceLock<Vec<ModelInfo>> = OnceLock::new();
    MODELS.get_or_init(|| {
        let rel = "assets/ai/modelli.txt";
        let mut candidates = vec![std::path::PathBuf::from(rel)];
        if let Some(root) = std::env::var_os("BEVY_ASSET_ROOT") {
            candidates.push(std::path::PathBuf::from(root).join(rel));
        }
        candidates.push(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(rel));
        let text = candidates
            .iter()
            .find_map(|p| std::fs::read_to_string(p).ok())
            .unwrap_or_else(|| BUILTIN.to_string());
        parse(&text)
    })
}

/// Un modello dell'elenco per nome.
pub fn find(name: &str) -> Option<&'static ModelInfo> {
    models().iter().find(|m| m.name == name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_builtin_list_is_complete_with_one_default() {
        let list = parse(BUILTIN);
        assert!(list.len() >= 5, "{} modelli", list.len());
        assert_eq!(list.iter().filter(|m| m.default).count(), 1);
        let default = list.iter().find(|m| m.default).unwrap();
        assert_eq!(default.name, crate::audio::DEFAULT_AI_MODEL);
        for m in &list {
            assert!(!m.description.is_empty() && m.label != m.name, "{}", m.name);
            assert!(m.vram_gb > 0.0 && m.ram_gb >= m.size_gb, "{}", m.name);
        }
    }

    #[test]
    fn incomplete_sections_are_skipped() {
        let list = parse("[a:1]\nnome: A\npeso: 2,5\nram: 8\n\n[b]\nnome: B\n");
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].size_gb, 2.5);
    }
}
