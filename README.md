# Planet One

> [!IMPORTANT]
> **Attenzione: uso esteso dell'IA.** Planet One è stato realizzato con un ricorso esteso a strumenti
> di intelligenza artificiale, sotto supervisione umana. Il creatore e manutentore del progetto non è
> un programmatore: la supervisione non equivale a una verifica completa o certificata del codice e
> non garantisce che il software sia privo di errori o adatto a ogni uso.
>
> Il software è fornito «così com'è». Usalo con prudenza, verificando che sia adatto al tuo sistema e
> alle tue esigenze; conserva copie di sicurezza dei dati e non affidarti al progetto in situazioni
> in cui un malfunzionamento potrebbe causare danni a persone o cose. Nei limiti consentiti dalla
> legge, gli autori e manutentori non assumono responsabilità per danni derivanti dall'uso del
> progetto. Questa avvertenza non limita diritti o responsabilità che la legge non consente di
> escludere.
>
> **Open source e gratuito.** Il codice e le versioni future di Planet One resteranno liberi, open
> source e disponibili gratuitamente. Acquisti o donazioni sono facoltativi: potrei offrire copie
> confezionate o iniziative a pagamento, ma non è necessario pagare per usare il software. Il **codice
> sorgente** del gioco e del motore `OneEngine` è rilasciato sotto licenza **[GNU GPLv3](LICENSE)**
> (`GPL-3.0-or-later`); la **storia, il marchio «Planet One» e gli asset** sono concessi per **uso
> personale e non commerciale** (non vendibili da terzi) secondo [LICENSE-ASSETS.md](LICENSE-ASSETS.md)
> e [CREDITS.md](CREDITS.md).

RPG 3D open source in terza persona, con grafica fotorealistica PBR HDR. Scritto in **Rust** con il
motore 3D proprietario **[OneEngine](https://github.com/vetto-91/One-Engine)** (`wgpu` Vulkan/DX12/Metal,
ECS sparse-set, fisica 3D `parry3d`, animazioni glTF + Foot-IK, audio spaziale `rodio`) e interfaccia
[egui](https://github.com/emilk/egui). Un naufrago si risveglia sulla spiaggia dell'Isola di Fontevivo
senza ricordare nulla: la storia del Prologo lo porta fino al Continente del Nord.

> **Stato**: ultimo rilascio **`v0.0.102.0`** (codice sorgente del gioco e di `OneEngine` sotto **GNU GPLv3**, storia/marchio/asset tutelati per uso personale e non commerciale in `LICENSE-ASSETS.md`, e tutti gli asset 3D, animazioni, materiali PBR e cartelli vettoriali ricreati 100% da zero dal generatore deterministico `examples/forge_assets.rs` senza alcun pacchetto esterno di terze parti; prima, `v0.0.101.0`: motore 3D proprietario `OneEngine` scritto da zero in Rust e revisione grafica fotorealistica HDR ad alto frame rate: ombre CSM 4K + cubemap puntiformi a 6 facce, terreno continuo a 5 biomi, 131.072 fili d'erba 3D su GPU, alberi botanici, acqua 3D Gerstner con riflessi SSR e caustiche, Foot-IK sui personaggi, nubi volumetriche 3D, raggi crepuscolari, GTAO, Dual-Kawase Bloom, tonemapping AgX e **212–326 FPS** a 1080p sul preset Alto; prima, `v0.0.100.0`: grafica realistica PBR e ottimizzazione del preset Alto: cielo atmosferico Rayleigh/Mie con stelle e luna 3D, mare con onde Gerstner e frangenti, mappe PBR procedurali e bagnato dinamico sotto la pioggia, vegetazione 3D mossa dal vento su GPU, tetti, conci, armi, forgia, falò e fumo volumetrico rifiniti, +22–30% di FPS di sera e negli interni sul preset Alto; prima, `v0.0.99.1`: la suite dell'Atto I: missioni, eventi, segreti, orizzonte e secondarie con i bivi, 34 foto di riferimento e i teletrasporti riportati sul terreno; prima, `v0.0.99.0`: i dodici eventi della Piana delle Brume: incontri che capitano al posto, all'ora e col meteo giusti, dal cervo bianco all'alba alla campana nella nebbia, con sette personaggi di passaggio; prima, `v0.0.98.0`: le prime sette secondarie dell'Atto I: le lettere di Lauro per Rosa, il bauletto del Corriere in Rosso, la Corazza di Ferro Bruno, i fratelli carbonai, la Cera d'Oro, la Bussola Gemella dei genitori di Pietro e i sassi di Barnaba; prima, `v0.0.97.0`: i segreti di Fontebruma: tutti gli abitanti della piana con il loro segreto, indizi nei mobili, carte da sfilare di tasca e pedinamenti serali; prima, `v0.0.96.0`: l'Atto I, la trama principale: cinque missioni sul continente, personaggi nuovi e bivi, la nebbia che si apre al centro e le sagome all'orizzonte; prima, `v0.0.95.0`: le richieste della beta 067: pugno destro, faro più alto con scala e riflettore a ingranaggi, mappa dei sotterranei, isola e continente in una mappa sola, elenco delle segnalazioni F12; prima, `v0.0.94.1`: giro completo dei copioni e Fase 5 rimisurata sulla RTX, senza cambi alla grafica; prima, `v0.0.94.0`: la partenza dal Prologo il 1° giugno e Gaspare ed Ettore che scendono sulla spiaggia al risveglio; prima, Fase 5, quarto giro: niente ombre del sole sulle schede integrate, e testi in pari con la trama riscritta; prima, Fase 5, terzo giro: molti più FPS sulle schede integrate Intel, la luce del cielo si calcola una volta sola; prima, Fase 5, secondo giro: misure e strumenti di profilazione; prima, Fase 5, primo giro: meno ombre delle luci, molti più FPS di sera e negli interni; prima, fase 15.33: TAB completa i comandi nella shell; prima, fase 15.32: supporto per le schede AMD e microfono installati dal gioco; prima, fase 15.31: l'IA dei dialoghi si installa dal gioco, con il consiglio sull'hardware e l'elenco dei modelli; prima, fase 15.30: la refurtiva dei bauli, confiscata all'arresto; prima, fase 15.29: la camera non finisce più sotto il tettino del pozzo; prima, fase 15.28: regali davanti, ronde che si fermano solo se ti vedono, copioni in pari; prima, fase 15.27: pesci veri nel laghetto, quattro specie; prima, fase 15.26: arrestato, perdi la refurtiva; prima, fase 15.25: il giocatore si lamenta quando viene colpito; prima,
> fase 15.24: il cavo della Luce Viva nella Camera di Risonanza; prima,
> fase 15.23: mucche e pecore spaventate scappano fuori dal pascolo e
> tornano; prima, fase 15.22: camini cavi, forgia del fabbro accesa, lampadari, grata e
> portoni sistemati; prima, fase 15.21: le guardie difendono il giocatore dai banditi e arrestano
> chi le aggredisce; prima, fase 15.20: il fuoco crepita e chi si scotta si lamenta; prima, fase 15.19: il faro con le finestre vere, la cabina di vetro col
> braciere e il fascio che illumina solo il mare; prima, fase 15.18: il ruscello in un canale fino al mare, con la schiuma
> che scorre, la sorgente fra le pietre, i pozzi profondi con l'acqua; prima, `v0.0.73.1`: grafica nitida dopo la
> scala ridotta, F12 con «Annulla», `installa_ia.bat` su Windows; fase 15.17: una voce per ogni personaggio, oggetti al loro posto
> dopo un cambio di regione, pacchetto Linux per glibc 2.35; prima, fase 15.16: movimento senza tremolio e scale a
> gradini, collisioni come si vedono, accovacciarsi e sdraiarsi con la barra Nascosto/Visto, karma
> nell'HUD, fondale fino a 30 m e nuoto sott'acqua). La IA locale è
> avviata e chiusa dal gioco (ADR 0063).
> L'Isola di Fontevivo ha la storia completa del Prologo: 5 missioni principali, 14 secondarie e 11 eventi.
> Il Continente del Nord è esplorabile.
> Fasi e programma: [docs/ROADMAP.md](docs/ROADMAP.md). Storia dei rilasci: [CHANGELOG.md](CHANGELOG.md).
> Crediti di modelli, texture, audio e voci: [CREDITS.md](CREDITS.md).

## Installazione

Dalla pagina [Releases](https://github.com/vetto-91/planet-one/releases) scarica l'archivio della tua
piattaforma ed estrailo. L'eseguibile e la cartella `assets/` devono restare insieme.

| Piattaforma | Archivio | Primo avvio |
|---|---|---|
| Linux x86_64 (glibc 2.35 o più nuova: Ubuntu 22.04, Debian 12, Fedora 36 e successivi) | `planet-one-vX-linux-x86_64.tar.gz` | `./planet-one` |
| Windows x86_64 | `planet-one-vX-windows-x86_64.zip` | doppio clic su `planet-one.exe`. Se SmartScreen avvisa: «Ulteriori informazioni» → «Esegui comunque» (eseguibile non firmato) |
| macOS (Intel e Apple Silicon) | `planet-one-vX-macos-universal.tar.gz` | eseguibile non firmato: tasto destro su `planet-one` → Apri, oppure `xattr -dr com.apple.quarantine <cartella>` e poi `./planet-one` |

Requisiti:
- **Linux**: `libudev`, `alsa` e un driver Vulkan, di solito già presenti.
- **Windows 10/11**: un driver video con Vulkan o DirectX 12.
- **macOS 11+**: Metal.

Sulle schede video integrate il gioco sceglie da solo il preset grafico «Integrata».

Il gioco parte a schermo intero; **F11** passa alla finestra. Le impostazioni stanno in `settings.txt`:
- Linux: `~/.config/planet-one/`;
- Windows: `%APPDATA%\planet-one\`;
- macOS: `~/Library/Application Support/planet-one/`.

Su Mac i tasti F richiedono Fn, oppure l'opzione «Usa F1, F2 ecc. come tasti funzione standard».

## Dialoghi con IA (solo locale)

I dialoghi e le missioni scritti hanno sempre la precedenza. Quando un dialogo finisce senza scelte di
missione in sospeso e la IA è pronta, compare **«Parliamo d'altro…»**: si apre una chat in cui il
personaggio risponde in italiano, con il suo carattere, e propone tre repliche (tasti 1–3 o clic). Si può
anche scrivere liberamente (Invio) e uscire con Esc. La IA non legge né cambia missioni, inventario o monete.

**Tutto gira sul tuo PC**: nessun servizio cloud, nessuna telemetria. Dopo i download iniziali funziona
anche offline (ADR 0005).

### Installare la IA

**Dal gioco** (ADR 0072). Al primo avvio il gioco chiede se installare l'IA dei dialoghi:
- mostra il tuo PC (scheda video e sua memoria, RAM, core, spazio libero);
- consiglia un modello e dice se è adatto. Se il PC è al limite avvisa: potresti avere problemi; in caso,
  spegni l'IA nelle Impostazioni (scheda Gioco) e riavvia il gioco;
- puoi scegliere un altro modello dall'elenco, e se scaricare anche le voci e il microfono (su
  macOS il microfono resta allo script). Con una scheda AMD Radeon propone anche il supporto ROCm, già
  spuntato: senza, l'IA girerebbe sul processore;
- con **Installa** scarica Ollama, il modello e le voci, con una barra per ogni passo (MB, velocità,
  tempo che manca). Puoi annullare, o chiudere la finestra e giocare mentre scarica;
- **Non ora** lo richiede al prossimo avvio; **No, non chiedere più** spegne l'IA.

Dopo, dal menu principale, **«IA per i dialoghi»** (o Impostazioni → Gioco → «Gestisci IA e modelli…»)
apre l'elenco dei modelli: per ognuno peso e consiglio per il tuo PC, e i pulsanti Scarica (con il
progresso), Usa e Togli. L'elenco sta in `assets/ai/modelli.txt` e si modifica a mano.

I programmi li scarica il `curl` del sistema (c'è su Linux, macOS e Windows 10 e successivi): il gioco
non ha connessioni cifrate proprie. Ollama arriva dalla sua release ufficiale ed è controllato con lo
SHA-256 pubblicato; i modelli li scarica Ollama dalla sua libreria.

**Con gli script**, la strada di prima, che vale ancora (e serve per il microfono su macOS).
Dalla cartella del gioco (o da `scripts/` se lavori sul codice):

```bash
./setup_ai.sh --ollama        # Ollama del gioco (~1,7 GB) e modello gemma4:e4b (~6,6 GB)
./setup_ai.sh --tts           # voce: Piper e le tre voci italiane dei personaggi (~150 MB)
./setup_ai.sh --stt           # microfono: whisper.cpp (serve cmake) e un modello da 148 MB
```

- **Windows**: doppio clic su `installa_ia.bat` nella cartella del gioco: installa Ollama, il modello e la
  voce (lancia `setup_ai.ps1 -Ollama -Tts` senza i blocchi di PowerShell). Il microfono a parte, con
  `setup_ai.ps1 -Stt`, che ha bisogno di cmake e Visual Studio.
- **Se manca qualcosa**: «IA per i dialoghi» nel menu principale e il log (righe `[AI]` e `[IA]`) dicono cosa installare.
- **Schede AMD**: aggiungi `--amd` (`-Amd`).
- **PC più deboli**: `MODEL=gemma4:e2b ./setup_ai.sh --ollama`, poi scegli il modello nel menu Esc.
- **Senza scaricare nulla**: `--dry-run` mostra cosa verrebbe scaricato.

Ogni download viene dalle fonti ufficiali, va confermato e finisce nella cartella dati del gioco:
- Linux: `~/.local/share/planet-one/ai/`;
- Windows: `%LOCALAPPDATA%\planet-one\ai\`;
- macOS: `~/Library/Application Support/planet-one/ai/`.

Niente viene installato nel sistema. Prima di scaricare una voce lo script mostra il link alla sua licenza.

### Come gira

**Ollama vive solo mentre giochi** (ADR 0063):
- Con la IA accesa, il gioco avvia il suo Ollama all'apertura e lo chiude all'uscita. Se spegni la IA dal
  menu, si chiude subito.
- Ascolta solo su `127.0.0.1`, su una porta diversa a ogni avvio, mai in rete.
- Se il gioco va in crash, un piccolo processo di guardia (su Windows il sistema stesso) chiude Ollama e
  il modello caricato. Così memoria e scheda video si liberano.

Se l'Ollama del gioco non c'è, il gioco usa un Ollama già avviato sul PC all'indirizzo `ai_host`
(`127.0.0.1:11434`). Il client rifiuta gli indirizzi non locali e non ha nemmeno il TLS.

**Voce e microfono**:
- Le risposte sono lette con [Piper](https://github.com/rhasspy/piper), con la stessa voce che il
  personaggio ha nei dialoghi scritti (il suo profilo, vedi «Musica, suoni e voci»). La voce scelta nel
  menu, se c'è, vale solo per la chat e cambia solo la voce base.
- In chat, tenendo premuto **F2** o «Parla», parli al personaggio. La trascrizione la fa
  [whisper.cpp](https://github.com/ggml-org/whisper.cpp) sul tuo PC e l'audio viene cancellato subito dopo.

**Menu Esc → «Dialoghi con IA»**: interruttore (spegnilo sui PC lenti, il gioco va come senza IA), stato,
modello, voce e microfono.

Richiede circa 6–8 GB di memoria video per `gemma4:e4b`. Con la IA in generazione la scheda video è
condivisa col gioco.

## Controlli

| Tasto | Azione |
|---|---|
| W/A/S/D o frecce | Movimento |
| Mouse | Orbita della camera (sensibilità nel menu) |
| Maiusc | Corsa |
| Spazio | Salto |
| C / X | Accovacciarsi / sdraiarsi (di nuovo per alzarsi): si va piano e ci si fa vedere meno (barra Nascosto/Visto) |
| Alt sinistro | Scatto in avanti (talento dell'Atletica, costa vigore) |
| C o Ctrl tenuto (in acqua profonda) | Ci si immerge e si nuota dove si guarda; Spazio per risalire. Il fiato dura 15 s, di più col Nuoto |
| E vicino a una panchina | Ci si siede; un tasto di movimento per alzarsi |
| V / tasto centrale tenuto | Prima persona fissa / prima persona finché lo tieni |
| E | Parla con chi hai vicino; guardando un oggetto col mirino lo usa (porte, finestre, stufe, luci, mobili, cancelli) |
| Invio, Su/Giù | Nel dialogo: continua, cambia scelta |
| Clic sinistro | Attacco con l'arma impugnata; con l'arco tira verso il mirino; a mani nude, pugno sinistro |
| Clic destro | A mani nude, pugno destro |
| 1–9, 0 | Usa o impugna l'oggetto dello slot (pozioni, cibo, armi, scudo, arco) |
| Z / Q | Sceglie l'incantesimo / lo lancia |
| F / G | Alle spalle di un abitante: borseggio / gli infili cinque monete. Di fronte, G: il regalo che gradisce |
| R | Spacca pietra e taglia legname; al Poggio del Naufrago costruisce la casa |
| Spazio (scasso) | Ferma l'ago sulla tacca d'oro, un perno alla volta |
| I | Inventario: categorie, ricerca, filtri, peso, tasti 1–9 e 0 |
| K | Personaggio: statistiche, abilità, talenti |
| J | Diario: missioni da fare e completate, «Volti e segreti» |
| Tab (tenuto) | Obiettivi della missione seguita |
| M | Mappa: rotella o +/- = zoom, frecce/WASD = sposta, C = su di te, clic su un luogo noto = viaggio veloce; sottoterra si apre sul sotterraneo, Tab passa alla mappa dell'isola e ritorno |
| T | Aspetta: fa passare ore o giorni |
| H | Nasconde / mostra l'interfaccia |
| F2 (tenuto, in chat) | Parla al personaggio col microfono |
| F5 / F9 | Salvataggio rapido / ricarica |
| F11 | Schermo intero sì/no (a schermo intero il cursore è catturato) |
| F12 | Segnala bug: schermo, stato, log e nota in una cartella; nella casella l'elenco delle segnalazioni salvate, da cancellare |
| Esc | Menu: salvataggi, impostazioni, grafica, audio, IA |
| \\ | Shell dei trucchi (vedi «Per sviluppatori») |

Con `debug on` nella shell si attivano F3 (collider), F4 (piazzamenti) e F6 (camera libera).

## Il gioco

### Il risveglio e il personaggio

Una partita nuova comincia sulla spiaggia a est del molo, tra i rottami, senza nome:
- guarda nella pozza d'acqua ferma tra le rocce per scoprire la tua età;
- raccogli tra i rottami la cosa che ti chiama: è la tua indole. Vale quella nel mirino; Esc o «Lascialo
  lì» la rimettono giù;
- di' il tuo nome a Gaspare, al molo.

Il personaggio cresce **facendo**: correre, nuotare, combattere, parlare ed esplorare allenano sedici
**abilità**, con un grado da 1 a 100.
- Gradi e missioni fanno salire il **livello**, che dà un punto statistica, un Nodo d'Oro e un po' di vita.
- Ai gradi 15, 30, 50, 75 e 100 un Nodo d'Oro attiva un rango del **talento** dell'abilità.
- Sopra la barra degli oggetti ci sono **magia**, **vita** e **vigore**. Il vigore cala correndo, saltando
  e colpendo e torna da solo.
- Si portano **30 kg**; i quattro zaini del fabbro arrivano a 60.

**Incantesimi**: da subito hai la Sfera di luce e il Dardo di Luce Viva. Con la pratica arrivano il Soffio
di cura, il Passo leggero e lo Scudo etereo.

### La storia del Prologo

La storia principale dell'isola è in cinque missioni (diario: `J`):

1. **Il Nome sulla Sabbia**: i rottami, Gaspare al molo, la salita a Fontevivo, il Viandante.
2. **Denaro Rubato**: il ladro ha preso dodici monete al Viandante. Con un'arma in pugno il ladro combatte;
   senz'armi gli si può parlare (ti ascolta se hai letto la tavoletta al suo campo) o stringere un patto e
   dividere l'oro.
3. **Le Voci delle Pietre Antiche**: Gino al mulino, le rovine, il santuario, la torre antica di notte.
4. **Sotto l'Arco dei Sei Gradoni**: Don Anselmo, poi la grotta a est fino al laghetto e in fondo al cunicolo.
5. **Oltre il Velo del Nord**: la Sera delle Lanterne in piazza (dopo le 20) e la partenza prima dell'alba.

Gli abitanti propongono **14 missioni secondarie** quando ci parli; si fanno in qualsiasi ordine. Girando
per l'isola capitano **11 eventi** legati a luogo, ora e meteo (una nave fantasma, una bottiglia sulla
spiaggia, il serpente di luce…). Un luogo compare sulla mappa quando ci arrivi; da allora un clic sul suo
nome ti ci riporta.

Alcune missioni hanno compagni, come Silvia e la Guardia Dino: ti seguono, combattono e viaggiano con te.

### Fontevivo e i suoi abitanti

Un paese murato con due cancelli. La Porta Nord e la Porta Sud sono aperte dalle 6 alle 21; di notte le
apre chi passa e si richiudono da sole.

Dentro ci sono la piazza col pozzo e il mercato, la chiesa col campanile che suona le ore, la locanda, il
forno, il fabbro, l'arciera e le case. Locanda e chiesa sono sempre aperte, le botteghe negli orari di
lavoro, le case sono chiuse a chiave. Fuori ci sono il faro di Ettore, il porticciolo di Gaspare, la casetta
del Viandante, campi, orti, mulino e fattoria.

Ci vivono **15 abitanti e 10 guardie**, oltre al Viandante:
- ognuno ha casa, lavoro, orari e un letto. Di sera si ritrovano in piazza e di notte dormono;
- le guardie fanno tre turni ai cancelli e la ronda sulle mura, con la lanterna di notte;
- con pioggia o neve forti gli abitanti si riparano in casa;
- chi ti parla si volta verso di te, e un passante si ferma se lo guardi;
- dopo il dialogo scritto, ognuno ha la sua chat con la IA.

**Negozi**: si paga con le monete. A fine dialogo con un venditore compare «Vorrei comprare qualcosa».
- Il **Viandante** vende pozioni.
- **Ferruccio** vende armi, scudo, zaini e grimaldelli.
- **Silvia** vende archi e frecce.
- Al mercato ci sono **Agnese**, **Tonio** e **Nina**.

**Armi**: spade, ascia e arco si impugnano col loro tasto; lo scudo riduce il danno. Con il talento della
Lama un nemico ferito gravemente getta l'arma e si arrende.

**Altre cose da fare**:
- **La tua casa**: a sud-ovest del paese, fuori dalle mura, c'è il Poggio del Naufrago. Con `R` raccogli
  pietra e legname (per il legname serve un'ascia), poi posi le fondamenta e alzi la casa. Dentro, i mobili
  sono il tuo deposito.
- **La Prova dell'Arco**: oltre il ponte a est del paese, tre anelli da centrare in fila con tre frecce.
  Silvia ti presta l'arco se non ne hai uno.
- **Scasso e borseggio**: i bauli chiusi si aprono col grimaldello. Alle spalle di un abitante, `F` gli
  sfila qualche moneta; se se ne accorge paghi una multa.
- **Karma e segreti**: quello che fai pesa sulla Bilancia di Ma'at e cambia i prezzi. Ogni abitante si fida
  di te a modo suo: parlagli, portagli il regalo che gradisce, aiutalo. A un amico confida il suo segreto.
- **Mobili**: bauli, armadi, botti, casse e scaffali si aprono con E, con una capienza secondo la
  grandezza. Un mobile vuoto lo dice già nel prompt, «(Vuoto)».

### L'isola

Fuori dalle mura ci sono:
- alture con la vista sul paese, scogliere, spiagge, il ruscello col laghetto, sentieri;
- boschi di abeti e latifoglie, radure, fiori ed erba alta;
- posti da scoprire: il campo del ladro, la torre in rovina (si sale fino in cima), le rovine del tempio, la
  grotta nella scogliera, l'accampamento dei banditi, il santuario;
- animali: mucche e pecore al pascolo, galline in paese, gabbiani al porto, uccelli, pesci, farfalle;
- in acqua: con l'apnea si raggiunge la cassa sommersa al largo del relitto.

**Giorno e notte**: un giorno di gioco dura 24 minuti reali e si parte il 21 marzo dell'anno 0. Sole e luna
seguono le stagioni.

**Meteo**: cambia ogni giorno secondo il mese (sereno, nuvoloso, pioggia, temporale, nebbia, neve), con
temperatura e vento.

**Stagioni**: si vedono su erba, chiome, fiori, foglie che cadono e neve su tetti e alberi.

### Il Continente del Nord

Finita la storia del Prologo, Gaspare ti porta in barca alla **Piana delle Brume**. In alternativa c'è la
via sotto il mare, oltre la Porta Sommersa. La traversata è letta da una voce narrante.

Dall'Approdo delle Brume il sentiero attraversa il bosco di querce e betulle, costeggia il Grande Lago e
arriva a **Fontebruma**. Ci vivono 22 abitanti, fra il paese, il lago, l'eremo, le famiglie del bosco e la
collina.

Inventario, missioni, data e ora viaggiano con te; ogni regione resta com'era. Le missioni del continente
arrivano nei prossimi passi.

### Musica, suoni e voci

- **Musiche**: due, create dall'autore con Gemini, una di giorno e una di notte, con dissolvenza.
- **Brusio del mercato**: generato con l'IA di Google.
- **Altri suoni**: tutti sintetizzati dal gioco. Onde, ruscello, vento, uccelli, grilli, pioggia, tuoni,
  campane, incantesimi e passi diversi su erba, terra, sabbia, pietra, legno, acqua e neve.
- **Voci dei personaggi**: generate in locale con Piper. Ognuno dei 52 personaggi che parlano ha un timbro
  suo (ADR 0069), da tre voci italiane libere: `riccardo` per gli uomini, `paola` e `serena` per le donne
  e il narratore. Il profilo di ogni personaggio, in `assets/audio/voci/profili.txt`, dice voce base,
  altezza in semitoni, velocità e variazioni d'intonazione. È lo stesso per le clip registrate e per
  la chat con la IA.
- **Volumi**: musica, ambiente e voci si regolano nel menu Esc.

Dettagli e licenze in [CREDITS.md](CREDITS.md).

### Salvataggi

Il menu principale ha Continua, Nuova partita, Carica partita e Impostazioni. Il gioco salva da solo ogni
5 minuti e all'uscita; **F5** salva al volo e **F9** ricarica.

Ogni salvataggio è un file di testo modificabile in `saves/<personaggio>/`, nella cartella dati:
- Linux: `~/.local/share/planet-one/`;
- Windows: `%LOCALAPPDATA%\planet-one\`;
- macOS: `~/Library/Application Support/planet-one/`.

## Per sviluppatori

### Compilare

Serve Rust stable 1.97 o più recente ([`rustup`](https://rustup.rs)). Su Linux servono anche gli header
di `libudev` e `alsa`.

```bash
git clone git@github.com:vetto-91/planet-one.git
cd planet-one
cargo run --release  # la prima compilazione scarica e compila Bevy: alcuni minuti
cargo run            # dev (codice a opt-level 1, dipendenze a 3)
cargo test           # test logici e geometrici, con la prova di camminata in fisica vera
cargo fmt            # obbligatorio prima di ogni commit
cargo clippy         # deve essere pulito prima di ogni commit
```

Regole di lavoro, branch, commit e l'elenco commentato di tutti i moduli: [AGENTS.md](AGENTS.md). Le scelte di
progetto sono negli ADR di [docs/decisions/](docs/decisions/README.md).

### Struttura

```
src/        codice del gioco (ECS Bevy): un modulo per sistema (scena, terreno, giocatore, camera, abitanti,
            missioni, meteo, audio, IA locale in src/ai/…); l'elenco commentato è in AGENTS.md
assets/     modelli glTF, texture, audio, voci, mondo (assets/world/*.txt) e testi delle missioni (assets/quests/)
scripts/    generatori degli asset e strumenti (beta_check.sh, setup_ai.sh, package_linux.sh, gen_*.py, make_*.py)
prove/      copioni del pilota automatico (scripts/beta_check.sh)
docs/       ROADMAP, versioni, decisioni (ADR), piano beta, battute per le voci
debug/      piazzamenti dell'isola e del continente (modalità F4)
.github/    template di issue e PR, rilascio di Windows e macOS
```

### Modificare il mondo e i testi

I testi sono file di testo modificabili a mano, ognuno col suo formato descritto nell'intestazione.

**Storia e personaggi**:
- **Missioni**: `assets/quests/prologo/missioni.txt` (principali), `secondarie.txt` ed `eventi.txt`.
  Shell: `missioni` mostra lo stato, `missione mp03 2` salta a una tappa.
- **Dialoghi**: `assets/quests/<quest>/dialoghi.txt`. Dopo una modifica basta «Reset scena» dal menu Esc.
- **Abitanti**: posto, orari, aspetto e letto in `assets/world/abitanti.txt`; carattere per la IA in
  `assets/ai/<nome>.txt`; voce in `assets/audio/voci/profili.txt`.
- **Fumetti e segreti**: battute fuori dalle missioni in `assets/world/battute.txt`; segreti e regali in
  `assets/world/segreti.txt`.

**Luoghi**:
- **Isola**: forma, boschi, animali e luoghi in `assets/world/isola.txt`.
- **Paese**: nome, cancelli e strade in `assets/world/villaggio.txt`.
- **Edifici e oggetti**: case, mura, lampioni e oggetti sono piazzamenti di `debug/placements.txt`
  (modalità F4). Gli script `gen_villaggio.py`, `gen_mercato.py` e `gen_porto.py` generano il layout
  iniziale.
- **Continente**: `assets/world/nord/` e `debug/placements-nord.txt`, generati da `scripts/gen_nord.py`.
- **Terreno**: è la heightmap `assets/textures/terrain_heightmap.png` (`scripts/gen_heightmap.py`). Si
  ricostruisce da sola se la modifichi a gioco aperto.

**Voci**: dopo aver cambiato le battute si rigenerano con `scripts/gen_voci_prologo.py`,
`gen_tts_voci.py` e `gen_voci_abitanti.py`. Per cambiare la voce di un personaggio si modifica la sua
riga in `assets/audio/voci/profili.txt`, si ascolta con `scripts/ascolto_voci.py --solo NOME` (pagina
`docs/voci/ascolto/index.html`) e si rifanno le sue clip con `--force --solo NOME`. Un personaggio
nuovo prende un profilo da `scripts/assign_voci.py`.

### Shell dei trucchi (tasto `\`)

Giocando normalmente non ci sono trucchi. Il tasto `\` apre una shell; Esc o `\` la chiudono. A ogni avvio
si riparte con tutto spento. `aiuto` mostra i comandi. **TAB completa** il comando e i suoi argomenti:
`on`/`off`, le parti fisse (`meteo pio` → `meteo pioggia`) e i nomi del mondo (abitanti e luoghi per
`tp`, `vai`, `dove`, `dietro`; oggetti per `dai`; abilità, incantesimi, missioni, modelli dell'IA). Se
le scelte sono più d'una, completa la parte comune e le elenca. Freccia su e giù richiamano i comandi
già dati.

| Comando | Effetto |
|---|---|
| `god`, `noclip`, `invisibile` | Nessun danno; volo senza collisioni (Spazio sale, Ctrl scende); invisibile ai nemici |
| `tp x y z`, `tp chiesa`, `tp porta nord`, `tp marta`, `tp casa-media 1` | Teletrasporto |
| `salta <ore>` | Fa passare ore e giorni come «Aspetta» (T) |
| `appoggi` | Controlla che oggetti, mura e piante poggino sul terreno: conta i sospesi e i sepolti e scrive i casi peggiori nel log |
| `diagnosi` | Spegne una parte del gioco alla volta (ombre, luci, particelle, vegetazione, animazioni, acqua, effetti, scala al 50%) e scrive nel log quanto costa ognuna; circa un minuto, da fermi. «Ombre» spegne insieme quelle del sole e quelle delle luci: per separarle e per confronti precisi c'è `scripts/misura_fps.sh` (ADR 0073) |
| `passepartout [off]`, `chiavi`, `dai mela 3` | Chiave che apre tutto, chi ha quali chiavi, oggetti |
| `f3`, `f4`, `debug on`, `coordinate` | Collider, piazzamenti, tasti di debug, coordinate nell'HUD |
| `ora 21.5`, `meteo neve`, `meteo auto` | Ora e meteo |
| `missioni`, `missione <id> <tappa>`, `veloce [luogo]`, `regione <isola\|nord>` | Storia, viaggio veloce e regioni |
| `abilita`, `livello <n>`, `talento <abilità>`, `stat forza 15` | Personaggio |
| `ia [on\|off]`, `ia modelli`, `ia modello <nome>` | Dialoghi IA, sempre e solo locali |
| `ia installa [modello] [voci] [amd] [microfono]`, `ia scarica\|elimina <modello>`, `ia amd`, `ia microfono`, `ia hardware`, `ia finestra` | Installazione dell'IA dal gioco (ADR 0072) |
| `tts [on\|off]`, `tts voci`, `tts voce <nome\|auto>` | Voce IA |
| `stt [on\|off]`, `stt modelli`, `stt modello <nome>` | Microfono nella chat |
| `vai`, `dove`, `guarda`, `foto`, `dump`, `copione <file>` | Comandi del pilota automatico |

### Debug piazzamenti (F4)

F4, attivo dopo `debug on`, apre il pannello per mettere alberi, case o qualunque oggetto. In 3D il punto è
quello del mirino; nella mappa (M) si sceglie col clic.

Comandi:
- clic sinistro conferma, trascinare dà la direzione;
- **R** ruota di 15°, **X** elimina;
- **Tab** o la rotella passano fra gli oggetti vicini;
- **Ctrl tenuto** libera il mouse per usare il pannello;
- **Ctrl+Z** e **Ctrl+Y** annullano e ripetono, senza limite di passi.

Strumenti:
- **Piazza**: singolo, gruppo, rettangolo, cerchio o poligono, con distribuzione regolare o casuale.
- **Gomma**, **Sposta** e **Ruota**.

**F6** accende la camera libera. Nell'elenco si cerca per id, tipo o nota.

Ogni modifica riscrive `debug/placements.txt` (blocchi `[P-nnnn]`; il nord è −Z), che viene riletto
all'avvio.

### Variabili d'ambiente

Con una qualunque di `POS`, `HOUR`, `LOOK`, `SHELL`, `SCRIPT` si entra subito in partita, a finestra.

| Variabile | Effetto |
|---|---|
| `PLANET_ONE_HOUR=21.5`, `PLANET_ONE_DATE=0,12,21` | Ora e data iniziali (`anno,mese,giorno`) |
| `PLANET_ONE_WEATHER=neve` | Meteo forzato (`sereno`, `nuvoloso`, `pioggia`, `temporale`, `nebbia`, `neve`) |
| `PLANET_ONE_POS=x,y,z`, `PLANET_ONE_LOOK=yaw,pitch[,dist[,1]]` | Posizione del giocatore e camera (1 = prima persona) |
| `PLANET_ONE_SHELL="god on;ora 22"` | Comandi della shell all'avvio |
| `PLANET_ONE_SCRIPT=prove/giro.txt` | Pilota automatico (vedi sotto) |
| `PLANET_ONE_SPEED=4` | Tempo di gioco accelerato |
| `PLANET_ONE_SIZE=1280x720`, `PLANET_ONE_HEADLESS=1` | Finestra fissa; senza finestra (la camera disegna in un'immagine, a 60 Hz) |
| `PLANET_ONE_HEADLESS=libero` | Senza finestra e senza limite di FPS: misura quanto costa davvero un fotogramma |
| `PLANET_ONE_GFX=basso` | Grafica delle prove (`basso`, `medio`, `alto`) senza toccare le impostazioni |
| `PLANET_ONE_DATA_DIR=/tmp/prova`, `PLANET_ONE_OUT=cartella` | Dati di una partita di prova; dove il pilota scrive foto e rapporto |
| `PLANET_ONE_GIVE=1` | Tutte le armi, frecce e 200 monete |
| `PLANET_ONE_SESSION=Nome`, `PLANET_ONE_MENU=1`, `PLANET_ONE_WINDOWED=1` | Partita senza menu; menu comunque; a finestra |
| `PLANET_ONE_AI_MOCK`, `PLANET_ONE_TTS_MOCK`, `PLANET_ONE_PIPER`, `PLANET_ONE_STT_MIC` | Prove dell'IA senza modello, senza Piper, con un altro Piper, con un WAV al posto del microfono |
| `PLANET_ONE_OLLAMA=/percorso/ollama` | Ollama da avviare al posto di quello nella cartella dati |
| `PLANET_ONE_ANIM=sprint`, `PLANET_ONE_DELAY_SCALE=0.1`, `PLANET_ONE_SCAN_WALLS=1` | Animazione forzata del giocatore; ritardi del Viandante; diagnostica delle mura (`[SCAN]`) |

I log di riferimento sono `[INPUT]`, `[EVENT]`, `[CURSOR]`, `[QUEST]` e `[AI]`. Ogni minuto la riga
`[PERF]` dice FPS, entità, ora, meteo, regione, luci, mesh, materiali e suoni: dopo un calo di FPS, un F12
porta con sé queste righe.

```bash
cargo run 2>&1 | tee run.log
grep "\[QUEST\]" run.log
```

### Pilota automatico e segnalazioni

Il gioco si può giocare da un **copione** di testo, senza tastiera né mouse: serve a riprodurre un bug
sempre allo stesso modo. Si scrive un comando per riga (`#` = commento); ogni riga che non è del pilota va
alla shell.

```text
god on
attendi npc:viandante:modo = Ready 90
vai viandante
guarda viandante
premi e
avanza
scegli 1
verifica quest = SeekThief
foto dopo
esci
```

| Comando | Effetto |
|---|---|
| `vai <x> <z>`, `vai <nome>`, `corri …` | Cammina davvero (fisica vera); se resta bloccato lo scrive |
| `guarda <yaw> <pitch>`, `guarda <nome> [distanza]`, `mira <oggetto>` | Mette il mirino su un punto, un abitante, un edificio o un oggetto |
| `premi <tasto> [s]` | Tiene premuto un tasto (`w`, `spazio`, `shift`, `e`, `invio`, `f5`, `click`, `+`, `-`…) |
| `avanza`, `scegli <n o testo>` | Fa scorrere il dialogo; sceglie una risposta |
| `aspetta <s>`, `attendi … [s]`, `mai … [s]` | Attende; la condizione diventa vera entro `s` secondi / non lo diventa mai |
| `verifica <campo> <op> <valore>` | Controllo (`=`, `!=`, `<`, `>`, `contiene`) su `vita`, `x/y/z`, `quest`, `monete`, `dialogo`, `ora`, `fps`, `npc:<nome>:<campo>`, `prop:<id>:<campo>`, `/puntatore/json`… |
| `foto [nome]`, `dump [nome]`, `giro-foto <nome> <n>` | Screenshot; stato del gioco in JSON; foto tutt'attorno |
| `camera <yaw> <pitch> [dist]`, `ruota <gradi>`, `prima-persona [off]` | Punto di vista |
| `compra`, `prendi`, `chiudi`, `di <frase>` | Negozi, mobili, frase nella chat con la IA |
| `registra <nome>`, `ferma` | Registra l'audio (Linux); `scripts/ascolta.py` lo descrive |
| `esci` | Rapporto e codice d'uscita 1 se qualcosa è fallito |

```bash
scripts/beta_check.sh                      # tutti i copioni di prove/, rapporto in prove/out/RAPPORTO.md
scripts/beta_check.sh prove/giro.txt       # uno solo
scripts/beta_check.sh --aggiorna           # le foto di questa corsa diventano i riferimenti
scripts/beta_check.sh --con-finestra       # con la finestra vera (foto con HUD e pannelli)
scripts/beta_check.sh --con-casse          # l'audio esce dalle casse
scripts/beta_check.sh --risoluzioni 4k     # 720p, 1080p, 1440p, 4k, LxA o «tutte»
```

Le prove non disturbano chi usa il PC: girano senza finestra e con l'audio in una scheda virtuale di
PulseAudio. Un copione può chiedere variabili proprie con righe `# env: CHIAVE=valore`.

Le foto si confrontano con quelle di `prove/riferimento/`: una differenza RMSE oltre `SOGLIA=0.12` è un
fallimento. Per ogni bug riprodotto si scrive un copione nuovo.

**F12, «Segnala bug»**: salva in `~/.local/share/planet-one/segnalazioni/<data-ora>/` lo schermo, lo stato
del gioco, le ultime righe del log, `prestazioni.txt` (scheda video, impostazioni e lo storico delle righe
`[PERF]`, `[EVENTO]` e `[DIAGNOSI]` della partita) e una `nota.txt` da compilare. Percorsi della cartella
utente, nome del personaggio e chat con la IA vengono tolti (ADR 0065). La cartella resta sul PC: basta
mandarla. Se gli FPS calano, prima `diagnosi` nella shell e poi F12. Nella casella della nota c'è anche
l'elenco delle segnalazioni già salvate, con «Cancella» (chiede conferma) per quelle sbagliate;
nella shell, `segnalazioni` le elenca e `segnalazioni cancella <n>|tutte` le cancella.

### Rilasci

Le versioni hanno il formato `vMAJOR.MINOR.FEATURE.BUGFIX` ([docs/VERSIONING.md](docs/VERSIONING.md)). I
tag si mettono solo su `main`, dopo la verifica manuale della build.

- **Linux**: lo costruisce GitHub Actions su Ubuntu 22.04 (`-f linux=true`), perché l'eseguibile chiede la
  glibc del sistema su cui è compilato. In locale, su un sistema più nuovo,
  `scripts/package_linux.sh vX.Y.Z.W --glibc-2.35` costruisce lo stesso pacchetto contro un sysroot di
  Ubuntu 22.04: lo scarica una volta `scripts/sysroot_jammy.sh`, verificando firme e hash, senza
  installare nulla nel sistema. Senza l'opzione lo script usa la glibc della macchina e avvisa se è più
  nuova della 2.35.
- **Windows e macOS**: li costruisce GitHub Actions a richiesta (`.github/workflows/release.yml`, ADR 0004).

Ogni pacchetto contiene il gioco, `assets/`, README, CREDITS, le licenze e lo script `setup_ai` della sua
piattaforma.

## Contribuire

Progetto realizzato con un ricorso esteso all'IA e supervisione umana. Apri una issue con i template
di `.github/ISSUE_TEMPLATE/`.

## Licenza

Il **codice sorgente** di Planet One e del motore 3D `OneEngine` è rilasciato come software libero
copyleft sotto **[GNU General Public License v3.0 o successiva (`GPL-3.0-or-later`)](LICENSE)**.

La **storia, i dialoghi, i personaggi, il marchio «Planet One» e gli asset** (`assets/`) sono
concessi per **uso personale e non commerciale** (liberi per giocare, studiare e creare mod gratuite;
non vendibili né sfruttabili commercialmente da terzi) secondo
**[LICENSE-ASSETS.md](LICENSE-ASSETS.md)**. Tutte le fonti e le attribuzioni legali (incluse le voci
locali di Piper e le librerie software) sono elencate in **[CREDITS.md](CREDITS.md)**.

L'elenco completo di autori, licenze e link è in [CREDITS.md](CREDITS.md).
