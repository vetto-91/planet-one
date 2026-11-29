# ADR-0069: Una voce per personaggio

- Stato: accettato
- Data: 2026-11-29
- Versione: non ancora rilasciata

## Contesto

I 52 personaggi che parlano usavano due sole voci di Piper:
- `it_IT-riccardo-x_low` per tutti gli uomini;
- `it_IT-paola-medium` per tutte le donne e per il narratore.

Cambiava solo la velocità (`velocita:` nelle persone `assets/ai/<nome>.txt`). Undici guardie dell'isola
parlavano con la stessa voce. I saluti degli abitanti ignoravano anche la velocità. I congedi erano sei
in tutto per gli uomini e sei per le donne.

L'autore ha scelto di restare su Piper con delle variazioni, invece di aggiungere un secondo motore
(Kokoro):
- ogni personaggio con un timbro suo;
- lo stesso timbro nelle clip registrate e nella chat con la IA;
- solo voci libere, solo in locale (ADR 0005, 0006).

## Decisioni

- **Tre voci base**, tutte con licenza libera (tabella in `CREDITS.md`):
  - `it_IT-riccardo-x_low`: M-AILABS, licenza in stile BSD, per gli uomini;
  - `it_IT-paola-medium`: CC0, per le donne;
  - `it_IT-serena-medium`: CC-BY-4.0, per le donne e il narratore.
  `serena-high` non si usa: è più pesante e la chat deve rispondere svelta.
- **Profili** in `assets/audio/voci/profili.txt`, l'unica fonte, modificabile a mano. Una riga per
  personaggio: `nome | voce base | altezza | velocità | noise_scale | noise_w | genere`. `voce:` e
  `velocita:` sono state tolte dalle persone.
- **Altezza senza un secondo programma.** Piper non ha un parametro per l'altezza. Si genera con
  `length_scale × f`, dove f = 2^(semitoni/12). Poi l'audio si dichiara a `frequenza × f` Hz. La voce
  sale (o scende) di quei semitoni e la durata torna quella del profilo. Si spostano insieme anche le
  formanti: la voce cambia timbro, non solo nota, e −4 semitoni sembra davvero un uomo più grosso.
  Lo stesso calcolo si fa:
  - nel gioco, in `ai::tts::synthesize` (intestazione del WAV);
  - negli script, in `gen_tts_voci.py::synthesize` (intestazione del WAV prima di ffmpeg).
  Piper riceve anche `--noise_scale` (quanto varia l'intonazione) e `--noise_w` (quanto varia la
  durata dei suoni).
- **Assegnazione distanziata** (`scripts/assign_voci.py`), deterministica:
  - la griglia delle caselle (altezza, velocità) di ogni voce base è a nido d'ape, con le righe di
    velocità a passo 0,04 e le altezze a un semitono, spostate di mezzo nelle righe dispari;
  - un semitono vale quanto 0,08 di velocità, così due caselle distano almeno 0,7;
  - ogni personaggio prende la casella più lontana da quelle già prese con la stessa voce;
  - chi sta insieme conta il doppio e finisce più lontano: le guardie di una regione, chi vive nella
    stessa casa, i compagni;
  - la velocità preferita è quella che le persone avevano prima;
  - uomini da −4 a +3 semitoni; donne da −2,5 a +2,5, divise fra paola e serena; il narratore è fisso;
  - le righe già scritte restano: lo script assegna solo i personaggi nuovi (`--rifai` ricalcola tutto).
- **Le voci di Piper 1.5 col Piper del gioco.** Serena è addestrata con Piper 1.5: la sua mappa dei
  fonemi ha cinque dittonghi inglesi scritti con due caratteri (`aɪ`, `aʊ`, `ɔɪ`, `eɪ`, `oʊ`). Il Piper
  del gioco (2023.11.14-2) si rifiuta di caricarla («Phonemes must be one codepoint»). In italiano
  quei simboli non escono mai. Allora gioco e script scrivono accanto alla voce una copia della
  configurazione senza di loro (`<voce>.onnx.compat.json`) e la passano con `--config`. La frase di
  prova, trascritta con whisper, torna giusta. Aggiornare Piper a 1.5 (`piper1-gpl`, licenza GPL e in
  Python) sarebbe stato un cambiamento molto più grande.
- **Dove si legge il profilo**: `voice::profile`. Lo usano:
  - la chat con la IA;
  - le battute col nome del giocatore lette dal vivo;
  - i congedi.
  Ogni personaggio ha due congedi suoi (`congedo/<nome>-<n>`), scelti dal nome fra sei frasi. Il genere
  viene dal profilo, non dal nome della voce.
- **`tts_voice`**, la voce scelta dal giocatore nel menu, vale solo nella chat e cambia solo la voce
  base. Altezza e ritmo restano quelli del personaggio.
- **Voce mancante.** Se la voce base non è installata si usa un'altra voce dello stesso genere, poi la
  prima che c'è. `setup_ai --tts` ora scarica le tre voci dei profili (prima solo riccardo).
- **Ascolto prima di rigenerare.** `scripts/ascolto_voci.py` fa dire la stessa frase a tutti i
  personaggi e scrive `docs/voci/ascolto/index.html` (fuori da git). `--solo NOME` rifà la clip di
  un personaggio.

## Conseguenze

- Tutte le clip (`viandante/`, `ladro/`, `abitanti/`, `prologo/`, `congedo/`) sono state rigenerate
  con i profili. I congedi `m-*`/`f-*` sono spariti.
- Dei test controllano che:
  - ogni personaggio che parla abbia il suo profilo;
  - nessuna coppia con la stessa voce base sia più vicina di 0,7;
  - il genere del profilo e la voce base vadano d'accordo col modello;
  - ogni congedo esista.
- Un personaggio nuovo che parla ha bisogno di un profilo (`scripts/assign_voci.py`), altrimenti il
  test fallisce e gli script delle voci si fermano.
- Riccardo è una voce `x_low` (16 kHz). Agli estremi (−4, +3) si capisce un po' meno. Si può
  sostituire nei profili quando ci sarà una voce maschile italiana libera migliore.
