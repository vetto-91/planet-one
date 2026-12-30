//! Completamento col TAB nella shell dei trucchi (`shell.rs`).
//!
//! Il primo TAB completa il comando o l'argomento, fin dove le scelte vanno d'accordo; se ne restano
//! più d'una, la shell le elenca. Si completano i comandi dell'aiuto, `on`/`off`, le parti fisse
//! (`meteo pioggia`, `ia scarica`…) e i nomi del mondo: abitanti e luoghi (`tp`, `vai`, `dove`…),
//! oggetti (`dai`), abilità, statistiche, incantesimi, missioni, modelli dell'IA.

/// I nomi del mondo che cambiano con la partita (raccolti dalla shell quando si preme TAB).
#[derive(Clone, Debug, Default)]
pub struct Vocab {
    /// Abitanti in scena (in minuscolo).
    pub people: Vec<String>,
    /// Edifici e porte (`chiesa`, `porta nord`…).
    pub places: Vec<String>,
    /// Identificativi delle missioni (`mp01`, `qs12`…).
    pub missions: Vec<String>,
    /// Luoghi scoperti (viaggio veloce).
    pub known: Vec<String>,
}

/// Il risultato di un TAB: la riga nuova e, se le scelte sono più d'una, l'elenco da mostrare.
#[derive(Clone, Debug, PartialEq)]
pub struct Completion {
    pub line: String,
    pub options: Vec<String>,
}

/// I comandi, dalla tabella dell'aiuto (`vai|corri` sono due, `tts voci · tts voce` uno).
pub fn commands(help: &[(&str, &str)]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for (usage, _) in help {
        let first = usage.split_whitespace().next().unwrap_or_default();
        for name in first.split('|') {
            if !name.is_empty() && !out.iter().any(|c| c == name) {
                out.push(name.to_string());
            }
        }
    }
    out.sort();
    out
}

/// Comandi il cui argomento è un nome, anche di più parole: si completa tutto il resto della riga.
fn name_options(cmd: &str, vocab: &Vocab) -> Option<Vec<String>> {
    let both = || {
        let mut v = vocab.people.clone();
        v.extend(vocab.places.iter().cloned());
        v
    };
    Some(match cmd {
        "tp" | "teletrasporto" | "vai" | "corri" | "dove" | "guarda" => both(),
        "dietro" | "davanti" => vocab.people.clone(),
        "veloce" | "fast" => vocab.known.clone(),
        "dai" | "give" => crate::inventory::ItemKind::ALL
            .iter()
            .map(|k| k.name().to_lowercase())
            .collect(),
        _ => return None,
    })
}

fn words(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| s.to_string()).collect()
}

/// Le scelte per l'argomento numero `index` (dopo `args`) di `cmd`.
fn token_options(cmd: &str, args: &[&str], index: usize, vocab: &Vocab) -> Vec<String> {
    let on_off = || words(&["on", "off"]);
    let models = || {
        crate::ai::catalog::models()
            .iter()
            .map(|m| m.name.clone())
            .collect::<Vec<_>>()
    };
    let first = args.first().map(|a| a.to_lowercase()).unwrap_or_default();
    match (cmd, index) {
        (
            "god" | "godmode" | "noclip" | "invisibile" | "invis" | "debug" | "coordinate"
            | "coords" | "hud" | "interfaccia" | "missioni",
            0,
        ) => on_off(),
        ("passepartout", 0) => words(&["off"]),
        ("ia" | "ai", 0) => words(&[
            "on",
            "off",
            "modelli",
            "modello",
            "installa",
            "scarica",
            "elimina",
            "annulla",
            "hardware",
            "finestra",
            "amd",
            "microfono",
        ]),
        ("ia" | "ai", _) => match first.as_str() {
            "modello" | "scarica" | "elimina" | "togli" if index == 1 => models(),
            "installa" => {
                let mut v = words(&["voci", "amd", "microfono"]);
                if index == 1 {
                    v.extend(models());
                }
                v
            }
            _ => Vec::new(),
        },
        ("tts", 0) => words(&["on", "off", "voci", "voce"]),
        ("tts", 1) if first == "voce" => words(&["auto"]),
        ("stt", 0) => words(&["on", "off", "modelli", "modello"]),
        ("meteo", 0) => words(&[
            "sereno",
            "nuvoloso",
            "pioggia",
            "temporale",
            "nebbia",
            "neve",
            "auto",
        ]),
        ("stat", 0) => crate::character::Stat::ALL
            .iter()
            .map(|s| s.name().to_lowercase())
            .collect(),
        ("abilita" | "abilità" | "talento", 0) => crate::skills::Skill::ALL
            .iter()
            .map(|s| s.key().to_string())
            .collect(),
        ("incantesimo", 0) => crate::magic::Spell::ALL
            .iter()
            .map(|s| s.key().to_string())
            .collect(),
        ("volume", 0) => words(&["musica", "ambiente", "voci"]),
        ("scala", 0) => words(&["100", "75", "50"]),
        ("regione" | "region" | "viaggia", 0) => words(&["isola", "nord"]),
        ("risveglio", 0) => words(&["nuovo", "sesso", "eta", "classe", "nome"]),
        ("risveglio", 1) if first == "sesso" => words(&["donna", "uomo"]),
        ("risveglio", 1) if first == "eta" => words(&["giovane", "adulto", "maturo"]),
        ("risveglio", 1) if first == "classe" => crate::character::Class::ALL
            .iter()
            .map(|c| c.name().to_lowercase())
            .collect(),
        ("quest", 0) => words(&["inizio", "cerca", "raccogli", "torna", "completata"]),
        ("casa", 0) => words(&["0", "1", "2", "3"]),
        ("scocca", 0) => words(&["1", "2", "3"]),
        ("effetto", 0) => words(&["peso", "via"]),
        ("missione", 0) => vocab.missions.clone(),
        ("segui", 0) => {
            let mut v = vocab.missions.clone();
            v.push("auto".into());
            v
        }
        ("fiducia", 0) => vocab.people.clone(),
        _ => Vec::new(),
    }
}

/// Il prefisso comune più lungo (senza badare a maiuscole), tagliato su un confine di carattere.
fn common_prefix(options: &[String]) -> String {
    let Some(first) = options.first() else {
        return String::new();
    };
    let mut end = first.len();
    for o in &options[1..] {
        let same = first
            .char_indices()
            .zip(o.chars())
            .take_while(|((_, a), b)| a.to_lowercase().eq(b.to_lowercase()))
            .last()
            .map_or(0, |((i, a), _)| i + a.len_utf8());
        end = end.min(same);
    }
    first[..end].to_string()
}

/// Completa `line` (il cursore sta in fondo). `None`: niente da completare.
pub fn complete(line: &str, help: &[(&str, &str)], vocab: &Vocab) -> Option<Completion> {
    let trailing = line.ends_with(' ');
    let parts: Vec<&str> = line.split_whitespace().collect();
    // Il comando.
    if parts.is_empty() || (parts.len() == 1 && !trailing) {
        let typed = parts.first().copied().unwrap_or_default();
        return finish("", typed, commands(help));
    }
    let cmd = parts[0].to_lowercase();
    // Un nome di più parole: tutto quel che segue il comando.
    if let Some(options) = name_options(&cmd, vocab) {
        let rest = line[line.find(parts[0]).unwrap_or(0) + parts[0].len()..].trim_start();
        // Dopo il nome c'è già un numero (`tp chiesa 2`, `fiducia`…): niente da fare.
        if !rest.split_whitespace().any(|w| w.parse::<f32>().is_ok()) {
            return finish(&format!("{} ", parts[0]), rest, options);
        }
        return None;
    }
    // Una parola alla volta.
    let (head, typed, index) = if trailing {
        (line.to_string(), "", parts.len() - 1)
    } else {
        let last = parts[parts.len() - 1];
        let cut = line.rfind(last).unwrap_or(line.len());
        (line[..cut].to_string(), last, parts.len() - 2)
    };
    let args = &parts[1..1 + index];
    finish(&head, typed, token_options(&cmd, args, index, vocab))
}

fn finish(head: &str, typed: &str, options: Vec<String>) -> Option<Completion> {
    let low = typed.to_lowercase();
    let mut found: Vec<String> = options
        .into_iter()
        .filter(|o| o.to_lowercase().starts_with(&low))
        .collect();
    found.sort();
    found.dedup();
    match found.len() {
        0 => None,
        1 => Some(Completion {
            line: format!("{head}{} ", found[0]),
            options: Vec::new(),
        }),
        _ => {
            let common = common_prefix(&found);
            let fill = if common.chars().count() > typed.chars().count() {
                common
            } else {
                typed.to_string()
            };
            Some(Completion {
                line: format!("{head}{fill}"),
                options: found,
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HELP: &[(&str, &str)] = &[
        ("god [on|off]", ""),
        ("meteo <tempo|auto>", ""),
        ("missioni [on|off]", ""),
        ("missione <id> <tappa>", ""),
        ("vai|corri <x> <z>", ""),
        ("tp <x> <y> <z>", ""),
        ("tts voci · tts voce <nome|auto>", ""),
        ("ia [on|off]", ""),
    ];

    fn vocab() -> Vocab {
        Vocab {
            people: vec![
                "marta".into(),
                "guardia mario".into(),
                "guardia gino".into(),
            ],
            places: vec!["chiesa".into(), "porta nord".into(), "porta sud".into()],
            missions: vec!["mp01".into(), "qs12".into()],
            known: vec!["mulino".into()],
        }
    }

    fn tab(line: &str) -> Option<Completion> {
        complete(line, HELP, &vocab())
    }

    #[test]
    fn commands_come_from_the_help_table() {
        assert_eq!(
            commands(HELP),
            [
                "corri", "god", "ia", "meteo", "missione", "missioni", "tp", "tts", "vai"
            ]
        );
    }

    #[test]
    fn a_single_choice_is_completed_with_a_space() {
        assert_eq!(tab("me").unwrap().line, "meteo ");
        assert_eq!(tab("meteo pio").unwrap().line, "meteo pioggia ");
        assert_eq!(tab("god o").unwrap().options, ["off", "on"]);
        assert_eq!(
            tab("ia scarica gemma4:e4").unwrap().line,
            "ia scarica gemma4:e4b "
        );
    }

    #[test]
    fn several_choices_fill_the_common_part_and_are_listed() {
        let c = tab("mis").unwrap();
        assert_eq!(c.line, "mission");
        assert_eq!(c.options, ["missione", "missioni"]);
        // Dopo lo spazio: tutte le scelte dell'argomento.
        let c = tab("meteo ").unwrap();
        assert_eq!(c.line, "meteo ");
        assert_eq!(c.options.len(), 7);
    }

    #[test]
    fn names_of_several_words_complete_the_rest_of_the_line() {
        assert_eq!(tab("tp porta n").unwrap().line, "tp porta nord ");
        let c = tab("tp guardia ").unwrap();
        assert_eq!(c.line, "tp guardia ");
        assert_eq!(c.options, ["guardia gino", "guardia mario"]);
        assert_eq!(tab("vai mar").unwrap().line, "vai marta ");
        assert_eq!(tab("TP Chie").unwrap().line, "TP chiesa ");
        assert_eq!(tab("tp chiesa 2"), None);
    }

    #[test]
    fn nothing_to_complete_gives_nothing() {
        assert_eq!(tab("xyz"), None);
        assert_eq!(tab("meteo grandine"), None);
        assert_eq!(tab("missione qs1").unwrap().line, "missione qs12 ");
    }

    #[test]
    fn the_common_prefix_respects_accents() {
        assert_eq!(
            common_prefix(&["abilità".into(), "abilita".into()]),
            "abilit"
        );
        assert_eq!(
            common_prefix(&["città".into(), "cittàdella".into()]),
            "città"
        );
    }
}
