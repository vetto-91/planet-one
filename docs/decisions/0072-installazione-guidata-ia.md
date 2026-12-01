# ADR-0072: Installazione guidata dell'IA dal gioco

- Stato: accettato
- Data: 2026-12-01
- Versione: v0.0.87.0

## Contesto

Fino a qui l'IA dei dialoghi (ADR 0005, 0006, 0063) si installava solo con gli script
`setup_ai.sh`/`setup_ai.ps1` o `installa_ia.bat`, lanciati a mano. Il gioco diceva soltanto «IA non
installata: lancia lo script». L'autore vuole che sia il gioco a proporlo, con un consiglio
sull'hardware, con il progresso dei download e con un elenco di altri modelli da scaricare quando si
vuole.

Il vincolo dell'ADR 0005 resta: il gioco non ha TLS e parla solo col loopback.

## Decisioni (scelte dall'autore)

- **Download con il `curl` di sistema.** Il gioco lancia `curl` (`curl.exe` su Windows 10 e
  successivi) per Ollama, Piper e le voci, dalle stesse fonti fissate degli script:
  - Ollama `v0.40.18` dalla release ufficiale su GitHub, controllato con lo SHA-256 del
    `sha256sum.txt` della release (crate `sha2`);
  - Piper `2023.11.14-2` e le tre voci base dei personaggi da huggingface (rhasspy/piper-voices),
    con i link alle schede di licenza mostrati prima (ADR 0006).

  Il progresso viene dalla dimensione del file (`curl -sIL` per il totale); un file a metà si riprende
  (`-C -`). Il gioco scompatta da sé (`ruzstd` + `tar`, `flate2` + `tar`, `zip`), prima in una cartella
  temporanea e poi con uno spostamento: un'installazione interrotta non lascia un Ollama rotto. Nessuna
  libreria TLS entra nel gioco.
- **I modelli li scarica Ollama**, chiesti dal gioco sul loopback (`POST /api/pull` con lo stream del
  progresso; `DELETE /api/delete` per toglierli).
- **L'installazione comprende le voci** (casella già spuntata). Il microfono (whisper, da compilare)
  resta allo script.
- **L'elenco dei modelli lo scegliamo noi**: `assets/ai/modelli.txt`, con nome, peso (dal registro di
  Ollama), RAM minima, memoria video consigliata e descrizione. Il predefinito resta `gemma4:e4b`.
- **Consiglio sull'hardware** (`src/ai/hardware.rs`): RAM (`/proc/meminfo`, `GlobalMemoryStatusEx`,
  `sysctl hw.memsize`), core, tipo di scheda video (`RenderAdapterInfo`), memoria video se c'è
  `nvidia-smi`, spazio libero nella cartella dati. Tre livelli: consigliata, possibile (con le
  ragioni) e sconsigliata. Il modello proposto è il più grande «consigliato», altrimenti il più
  piccolo «possibile». Se non è consigliato del tutto il gioco avvisa: «Potresti avere problemi… In
  caso, spegni l'IA nelle Impostazioni (scheda Gioco) e riavvia il gioco.» Nessuna misura esce dal PC.
- **Primo avvio**: la chiave `ai_offered` in `settings.txt` ricorda che la domanda è stata fatta. Chi ha
  già Ollama (installato con lo script) non viene interrogato. Il pilota automatico e le prove senza
  finestra non la vedono.
- **Un Ollama installato a gioco aperto** parte da solo: con l'IA accesa e Ollama mancante il gioco
  ricontrolla ogni 10 secondi (`server::follow_ai_switch`).
- **Prove senza internet**: `PLANET_ONE_AI_MIRROR` sostituisce le fonti con un server locale;
  `scripts/prova_ia_installa.sh` prepara un finto Ollama (`prove/ia-installa/ollama_finto.py`) e lancia
  `prove/ia-installa/copione.txt`, che sta fuori da `prove/*.txt` perché il giro completo non scarichi
  nulla da internet.

## Aggiunta (v0.0.88.0): schede AMD e microfono

- **Schede AMD.** Su una Radeon dedicata (nome della scheda con «AMD» o «Radeon», tipo dedicata) la
  proposta offre, già spuntato, il supporto ROCm di Ollama: l'archivio `-rocm` della stessa release
  (`ollama-linux-amd64-rocm.tar.zst`, circa 1,06 GB; `ollama-windows-amd64-rocm.zip`, circa 0,27 GB),
  controllato con lo stesso `sha256sum.txt`. Si scompatta **unendolo** alla cartella di Ollama
  (`lib/ollama/rocm_v7_2/` accanto alle altre librerie: `install::Unpack::Merge`); chi ha già Ollama
  lo aggiunge dalla gestione dei modelli, e Ollama riparte per caricare le librerie della scheda.
- **Microfono.** whisper.cpp già compilato dalle release `b…` del progetto (`b5454`, uscita con la
  v1.9.5): `whisper-bin-ubuntu-x64.tar.gz`, `whisper-bin-ubuntu-arm64.tar.gz`, `whisper-bin-x64.zip`
  (Windows), con gli SHA-256 pubblicati da GitHub fissati nel gioco. L'archivio ha una cartella in
  cima, che si toglie (`Unpack::MergeContents`): `whisper-cli` finisce in `<dati>/ai/stt/` con le sue
  librerie (cerca accanto a sé, `RUNPATH $ORIGIN`; su Linux chiede al più glibc 2.34). Poi il modello
  `ggml-base.bin` da huggingface, con lo stesso hash dello script. Il microfono installato su
  richiesta si accende (prima restava spento finché non lo si accendeva, ADR 0022). Su macOS non c'è
  un whisper pronto: resta lo script (`setup_ai.sh --stt`), che compila.

## Conseguenze

- Gli script restano, con gli stessi percorsi: servono per il microfono su macOS e per chi preferisce
  il terminale.
- La release resta leggera: Ollama e i modelli si scaricano solo se il giocatore lo chiede.
- Shell: `ia installa [modello] [voci] [amd] [microfono]`, `ia amd`, `ia microfono`,
  `ia scarica|elimina <modello>`, `ia annulla`, `ia hardware`, `ia finestra`. Stato del pilota:
  `/ia/installazione`, `/ia/consiglio`, `/ia/finestra`, `/ia/amd`, `/ia/microfono`,
  `/ia/microfono_acceso`.

## Da provare

- Windows e macOS non si provano dal container: `curl.exe`, `GlobalMemoryStatusEx`,
  `GetDiskFreeSpaceExW`, lo zip di Ollama per Windows e il `.tgz` per macOS, `sysctl hw.memsize`,
  whisper per Windows (`Release/whisper-cli.exe` con le sue DLL).
- Una scheda AMD vera: qui c'è una NVIDIA, quindi si prova solo che ROCm si scarica, si controlla e
  si unisce alla cartella di Ollama senza rompere il resto.
