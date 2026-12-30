# Crediti, Licenze e Fonti — Planet One

Riferimento completo delle licenze e delle fonti di codice, modelli 3D, texture, audio, voci, font dell'interfaccia e librerie software di **Planet One**.

- **Codice sorgente** del gioco (`Planet One`) e del motore 3D (`OneEngine`, `crates/one_engine/`): licenza libera copyleft **[GNU General Public License v3.0 o successiva (`GPL-3.0-or-later`)](LICENSE)**.
- **Storia, dialoghi, personaggi, marchio «Planet One» e asset del gioco** (`assets/`): **[Licenza per Uso Personale e Non Commerciale (`LICENSE-ASSETS.md`)](LICENSE-ASSETS.md)** — liberi per uso personale, studio e mod gratuite non commerciali; non vendibili né sfruttabili commercialmente da terzi.

> **Regola del progetto:** ogni asset presente nel repository è documentato in questo file con autore, origine e licenza, nel pieno rispetto dei diritti di ogni autore e titolare.

---

## Modelli 3D e Animazioni (100% Originali del Progetto)

Tutti i modelli 3D, gli scheletri e le animazioni di Planet One sono **creazioni originali generate interamente da zero dal codice del progetto** (nessun pacchetto 3D esterno di terze parti):

| Categoria | File / Modulo | Origine | Licenza |
|---|---|---|---|
| 11 Personaggi umanoidi 3D + texture di dettaglio | `assets/models/characters/*.gltf`, `*.bin`, `textures/*.png` | Generati proceduralmente da `examples/forge_assets.rs` (`examples/forge/characters_gen.rs`) | Codice generatore: GPLv3 (`LICENSE`); asset nel gioco: `LICENSE-ASSETS.md` |
| 16 Clip d'animazione scheletrica umanoide | `assets/models/characters/animations.gltf`, `animations.bin` | Sintetizzate biomeccanicamente da `examples/forge_assets.rs` (`examples/forge/characters_gen.rs`) | Codice generatore: GPLv3 (`LICENSE`); asset nel gioco: `LICENSE-ASSETS.md` |
| Erbivori animati (mucche e pecore, 6 clip ciascuno) | `assets/models/animals/cow.glb`, `sheep.glb` | Scolpiti e animati proceduralmente da `examples/forge_assets.rs` (`examples/forge/animals_gen.rs`) | Codice generatore: GPLv3 (`LICENSE`); asset nel gioco: `LICENSE-ASSETS.md` |
| Alberi botanici (conifere e latifoglie), rocce, erba 3D, fiori | nessun file esterno: generati a runtime | `src/trees.rs`, `src/nature.rs` | GPLv3 (`LICENSE`) |
| Galline, gabbiani, uccelli, pesci, farfalle | nessun file esterno: generati a runtime | `src/animals.rs`, `src/fish.rs` | GPLv3 (`LICENSE`) |
| Edifici, mura, faro, moli, barche, armi, mobili | nessun file esterno: generati a runtime | `src/buildings.rs`, `src/interiors.rs`, `src/village.rs`, `src/equipment.rs` | GPLv3 (`LICENSE`) |

---

## Texture e Immagini

### 1. Materiali PBR, Cartelli Vettoriali, Icone e Mappe (100% Originali del Progetto)

Tutti i materiali PBR, le insegne, le icone e le mappe sono **generati da zero dal codice del progetto** senza alcun campione fotografico esterno né font `.ttf` di terze parti:

- **14 set di materiali PBR `1024×1024` + copie `half/` `512×512`** (`assets/textures/pbr/`: `grass`, `sand`, `cobble`, `plaster`, `planks`, `stone`, `tiles`, `slate`, `thatch`, `cloth`, `iron`, `pebbles`, `fir_bark`, `fir_twig`, ciascuno con albedo `_diff`, normal map `_nor` e mappa `_arm`): sintetizzati proceduralmente da `examples/forge_assets.rs` (`examples/forge/pbr_gen.rs`).
- **Mappe PBR procedurali runtime** (sentieri di terra battuta, cortecce di betulla e quercia, atlanti fogliari di quercia, manti animali): generate all'avvio in `src/pbr.rs`.
- **24 cartelli del mondo e serranda** (`assets/textures/cartelli/*.png`, `assets/textures/serranda.png`): disegnati da `examples/forge_assets.rs` (`examples/forge/signs_gen.rs`) con un **motore tipografico vettoriale originale** scritto da zero in Rust (nessun font esterno).
- **Texture di muratura, selciato e heightmap del terreno** (`pietra.png`, `selciato.png`, `terrain_heightmap.png`): generate dagli script procedurali del progetto (`scripts/make_stone_texture.py`, `scripts/make_selciato_texture.py`, `scripts/gen_heightmap.py`).
- **58 icone dell'inventario** (`assets/textures/icone/*.png`): disegnate geometricamente da `scripts/make_item_icons.py`.
- **Mappe zenitali delle regioni** (`assets/textures/mappa/isola.jpg`, `nord.jpg`): fotografate direttamente dal motore del gioco con `scripts/make_region_maps.sh` (`prove/mappa-regioni.txt`), composte esclusivamente dagli asset originali del mondo.

### 2. Immagini create dall'Autore con Gemini

Immagini create direttamente dall'autore di Planet One con **Gemini** (Google), soggette ai [termini d'uso di Google per i contenuti generati](https://policies.google.com/terms/generative-ai) e distribuite come parte degli asset dell'autore sotto [`LICENSE-ASSETS.md`](LICENSE-ASSETS.md):

| File | Descrizione |
|---|---|
| `assets/textures/sky.png` | Panorama di nuvole del cielo (convertito in cubemap da `src/sky.rs`) |
| `assets/textures/capanna.png` | Facciata della casetta-chiosco del Viandante (scritta vettoriale rifinita da `examples/forge/signs_gen.rs`) |
| `assets/textures/porta.png`, `assets/textures/imposte.png` | Porta e scuri in legno della casetta del Viandante |

---

## Audio e Voci

| Elemento | File / Modulo | Autore / Origine | Licenza / Termini |
|---|---|---|---|
| Musiche di sottofondo | `assets/audio/music/legacy_of_the_first_light.ogg`, `lanterns_in_the_grove.ogg` | Create dall'autore con **Gemini** (Google) | `LICENSE-ASSETS.md` ([termini Google contenuti generati](https://policies.google.com/terms/generative-ai)) |
| Brusio del mercato «Vita tra i banchi» | `assets/audio/ambience/vita_tra_i_banchi.ogg` (e copia sorgente `Vita_tra_i_banchi.mp3`) | Creato dall'autore con l'**IA di Google** (porta filigrana SynthID) | `LICENSE-ASSETS.md` (come sopra) |
| Effetti sonori e ambienti (pioggia, vento, tuoni, mare, uccelli, gabbiani, passi, campane, fuoco, incantesimi, serrature…) | Nessun file esterno: sintetizzati in locale all'avvio | Codice del progetto (`src/weather.rs`, `src/ambience.rs`, `src/bells.rs`, `src/sfx.rs`) | GPLv3 (`LICENSE`) |
| Voci dei personaggi | `assets/audio/voci/**` (`viandante/`, `ladro/`, `prologo/`, `abitanti/`, `congedo/`, `giocatore/`) | Sintetizzate **in locale** sui testi originali dell'autore con [Piper](https://github.com/rhasspy/piper) da tre modelli vocali italiani liberi con profili dedicati (`assets/audio/voci/profili.txt`, ADR 0069) | Testi recitati: `LICENSE-ASSETS.md`; attribuzioni obbligatorie dei dataset vocali Piper nella tabella sottostante |

### Attribuzioni legali dei dataset delle voci italiane di Piper

Model card ufficiali in [rhasspy/piper-voices](https://huggingface.co/rhasspy/piper-voices/tree/main/it/it_IT):

| Modello Piper | Dataset di addestramento | Licenza e Avviso di Copyright / Attribuzione | Note |
|---|---|---|---|
| `it_IT-riccardo-x_low` | [M-AILABS Speech Dataset](https://www.caito.de/2019/01/03/the-m-ailabs-speech-dataset/) (sezione italiana da audiolibri LibriVox di pubblico dominio) | Licenza M-AILABS in stile BSD (consente ogni uso, previa conservazione dell'avviso): **«Copyright (c) 2017-2019 by the original creators @ M-AILABS. All rights reserved.»** (senza usare il nome M-AILABS per promuovere prodotti) | Addestrata da zero |
| `it_IT-paola-medium` | [OHF-Voice/voice-datasets](https://github.com/OHF-Voice/voice-datasets) (raccolta Nabu Casa / Home Assistant «Year of Voice») | **CC0 1.0** (dominio pubblico) | Rifinita dalla voce inglese `hifi_tts_92` (Cori Samuel, Hi-Fi TTS) |
| `it_IT-serena-medium` | [serena-synthetic-it-27h](https://huggingface.co/datasets/committa/serena-synthetic-it-27h) di Marco Baccarani | **[CC-BY-4.0](https://creativecommons.org/licenses/by/4.0/)**: attribuzione a **«serena-synthetic-it-27h by Marco Baccarani»** | Dataset sintetico generato con Qwen3-TTS (Apache-2.0); frasi in parte da Tatoeba (CC-BY 2.0 FR) |

Le voci si rigenerano in locale con `scripts/gen_tts_voci.py`, `gen_voci_prologo.py`, `gen_voci_abitanti.py` e `gen_voci_giocatore.py`.

---

## Font dell'Interfaccia Utente (`egui`)

Per l'interfaccia utente 2D (menu, HUD, diario, inventario) il gioco utilizza esclusivamente i font predefiniti incorporati nella libreria [egui](https://github.com/emilk/egui) (crate `epaint_default_fonts`), tutti sotto licenze libere compatibili con la distribuzione GPLv3:

| Font | Autore | Licenza |
|---|---|---|
| Ubuntu Light | Canonical Ltd. | [Ubuntu Font Licence 1.0](https://ubuntu.com/legal/font-licence) |
| Hack | Source Foundry / Chris Simpkins | MIT + Bitstream Vera License |
| Noto Emoji | Google LLC | [SIL Open Font License 1.1](https://openfontlicense.org) |
| emoji-icon-font | Jake Jarvis (distribuito con egui) | MIT |

---

## Motore 3D (`OneEngine`) e Librerie Software (`Cargo.toml`)

- **`OneEngine`** (`crates/one_engine` e `crates/one_engine/macros`, repository [One-Engine](https://github.com/vetto-91/One-Engine)): motore 3D scritto interamente da zero per il progetto, rilasciato sotto **[GNU GPLv3 (`GPL-3.0-or-later`)](crates/one_engine/LICENSE)**.

Librerie Rust esterne utilizzate tramite Cargo (tutte sotto licenze permissive MIT / Apache-2.0 pienamente compatibili con **GNU GPLv3**; elenco completo verificabile con `cargo tree`):

| Crate | Versione | Licenza | Progetto |
|---|---|---|---|
| `wgpu` | 30.0.1 | MIT OR Apache-2.0 | https://wgpu.rs |
| `winit` | 0.30.13 | Apache-2.0 | https://github.com/rust-windowing/winit |
| `glam` | 0.33.12 | MIT OR Apache-2.0 | https://github.com/bitshifter/glam-rs |
| `parry3d` | 0.31.1 | Apache-2.0 | https://parry.rs |
| `egui` | 0.36.2 | MIT OR Apache-2.0 | https://github.com/emilk/egui |
| `gltf` | 1.4.1 | MIT OR Apache-2.0 | https://github.com/gltf-rs/gltf |
| `image` | 0.25.10 | MIT OR Apache-2.0 | https://github.com/image-rs/image |
| `rodio` | 0.22.2 | MIT OR Apache-2.0 | https://github.com/RustAudio/rodio |
| `cpal` | 0.17 | Apache-2.0 | https://github.com/RustAudio/cpal |
| `rayon` | 1.12.0 | MIT OR Apache-2.0 | https://github.com/rayon-rs/rayon |
| `ureq` | 2.12 | MIT OR Apache-2.0 | https://github.com/algesten/ureq |
| `serde`, `serde_json` | 1.0 | MIT OR Apache-2.0 | https://serde.rs |
| `libc` (solo Unix) | 0.2 | MIT OR Apache-2.0 | https://github.com/rust-lang/libc |
| `windows-sys` (solo Windows) | 0.61 | MIT OR Apache-2.0 | https://github.com/microsoft/windows-rs |

---

## Strumenti di IA Locale (Opzionali, Installati dal Giocatore, NON Distribuiti col Gioco)

Il gioco usa l'IA **esclusivamente in locale** (ADR 0005, 0006, 0022, 0063, 0072). Questi componenti non sono inclusi nei pacchetti di Planet One: il giocatore può sceglierli e scaricarli direttamente dalle fonti ufficiali dal menu del gioco o con `setup_ai.sh` / `setup_ai.ps1`, accettandone le rispettive licenze:

| Strumento | Versione di riferimento | Licenza | Fonte |
|---|---|---|---|
| Ollama (avviato e chiuso in locale dal gioco) | v0.40.18 | MIT | https://github.com/ollama/ollama/releases |
| Modello linguistico `gemma4:e4b` / `gemma4:e2b` | — | [Termini d'uso di Gemma](https://ai.google.dev/gemma/terms) | https://ollama.com/library/gemma4 |
| Piper (sintesi vocale locale) | 2023.11.14-2 | MIT | https://github.com/rhasspy/piper/releases |
| Voci italiane di Piper (`riccardo`, `paola`, `serena`) | — | M-AILABS (stile BSD), CC0, CC-BY-4.0 (vedi tabella in «Audio e Voci») | https://huggingface.co/rhasspy/piper-voices/tree/main/it/it_IT |
| whisper.cpp (riconoscimento vocale locale) | v1.9.5 | MIT | https://github.com/ggml-org/whisper.cpp |
| Modello Whisper `ggml-base.bin` | — | MIT (OpenAI Whisper) | https://huggingface.co/ggerganov/whisper.cpp |

---

## Storia e Testi

- Trama, universo narrativo, personaggi, missioni e dialoghi sono opera originale dell'autore di Planet One e sono protetti da [`LICENSE-ASSETS.md`](LICENSE-ASSETS.md) (uso personale e non commerciale; vietata la vendita da parte di terzi).
- Alcuni riferimenti letterari richiamano l'**Odissea** di Omero (opera classica di pubblico dominio): Odisseo «dai molti modi» e la prova dell'arco attraverso i dodici anelli.
