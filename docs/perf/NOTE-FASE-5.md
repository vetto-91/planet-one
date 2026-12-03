# Note per la Fase 5 (prestazioni)

> **Aggiornamento del 2026-12-01 (v0.0.90.0, [ADR 0073](../decisions/0073-fase-5-ombre-e-luci.md)).**
> Separando le voci si è visto che le «ombre del sole» della diagnosi erano soprattutto le **ombre
> delle luci puntiformi** (la diagnosi spegne le due cose insieme). Ora fa ombra una sola luce entro
> 12 m nel Medio, e le luci spente si nascondono: +33–59% in paese, al porto e negli interni. Le
> misure si fanno con `scripts/misura_fps.sh` e `prove/fps-fase5.txt`, a corse alternate. Il resto di
> questa nota è com'era prima.
>
> **Secondo giro (2026-12-02):** sulla RTX il limite è il processore e non c'è più una voce dominante.
> **Terzo giro:** sulla Intel integrata il costo nascosto era la luce del cielo, rifiltrata da Bevy a
> ogni fotogramma; ora si filtra una volta (+21–65% sulla Intel, fino a +18% sulla RTX). Non erano né
> la geometria né i personaggi. Dettagli nell'ADR 0073; profilazione con `--features profiling` e
> `scripts/riassumi_trace.py`, conto degli oggetti mossi con `PLANET_ONE_CONTA_MOSSI=1`.
>
> **Quinto giro (2026-12-03, RTX):** in piazza le ombre del sole costano il 10–13% di giorno e il 7–11%
> di sera, le luci puntiformi niente; cascate più leggere non guadagnano oltre il rumore. Il Medio resta
> com'è (ADR 0073). I punti 1 e 2 qui sotto sono chiusi per la RTX.

Le regole del progetto rimandano le ottimizzazioni alla Fase 5 (AGENTS.md). Questa nota raccoglie
ciò che le misure di fine novembre 2026 hanno già detto, così la Fase 5 parte da dati e non da
impressioni. Non c'è nessuna modifica al gioco: solo misure e ipotesi da verificare.

## Come si misura

- `diagnosi` nella shell (`src/diagnosis.rs`, ADR 0065): undici prove da 3 secondi, spegnendo una
  parte alla volta; per ognuna il tempo del fotogramma e la percentuale di tempo risparmiato.
  Personaggio fermo, inquadratura fissa.
- Copioni del pilota senza limite di FPS (`PLANET_ONE_HEADLESS=libero`): `prove/fps-pioggia.txt`,
  `prove/fps-faro.txt`, `prove/fps-nel-tempo.txt`. Le misure scritte in testa ai copioni sono
  mediane di 24 misure per vista.
- Riga `[PERF]` nel log: tempi del fotogramma, tick del render, viste estratte.

Le percentuali della diagnosi cambiano molto da un punto all'altro e fra giorno e sera: si confronta
sempre lo stesso copione, alla stessa ora, con la stessa scheda video.

## Cosa costa

### Nel paese: ombre del sole e luci dei lampioni

Diagnosi del 30 novembre (v0.0.81.0), in piazza (`tp -1.2 3 14`, `camera 0 15 6`), alle 11 con la
neve, 1920×1080, preset Medio, RTX 3080 Ti su Linux:

| parte spenta | tempo | FPS | risparmio |
|---|---|---|---|
| tutto acceso | 10,5 ms | 95 | — |
| ombre del sole | 6,4 ms | 156 | **+39%** |
| luci puntiformi (lampioni, torce, lanterne) | 7,8 ms | 128 | **+26%** |
| luci negli edifici | 11,0 ms | 91 | −5% |
| pioggia, neve e particelle | 10,5 ms | 95 | 0% |
| vegetazione | 10,6 ms | 95 | −1% |
| animazioni dei personaggi | 10,9 ms | 91 | −4% |
| onde e schiuma, SSAO, bloom, antialiasing | 10,8–11,1 ms | 90–93 | da −3% a −6% |
| scala di rendering al 50% | 11,1 ms | 90 | −6% |

Le voci fra −6% e +0% sono rumore di misura. Contano soltanto le ombre del sole e le luci
puntiformi; la scala al 50% non aiuta, quindi in piazza il limite non è il numero di pixel.

Rifatta il 1° dicembre con la v0.0.86.0, stesso punto e stessa scheda, col sereno e il preset Medio
(`PLANET_ONE_GFX=medio`), lasciando 25 secondi alla scena prima della diagnosi:

| ora | tutto acceso | ombre del sole | luci puntiformi | il resto |
|---|---|---|---|---|
| 11 (due prove) | 8,7–9,1 ms (109–115 FPS) | **+20%, +26%** | **+12%, +16%** | fra −9% e +3% |
| 21 | 12,1 ms (83 FPS) | **+43%** | −7% | fra −5% e −1% |

Le ombre del sole restano la voce più grande, e di sera pesano il doppio. Le luci puntiformi costano
di giorno e non di sera: da capire (di sera molte sono dentro le case o dietro i muri?). Il resto
non costa niente.

**Attenzione alla prima misura.** Una diagnosi lanciata dopo soli 6 secondi in piazza ha dato
12,9 ms con tutto acceso e risparmi del 20–30% per *ogni* voce, perché la scena si stava ancora
assestando (materiali e ombre preparati la prima volta). Prima della `diagnosi` vanno lasciati almeno
20 secondi.

### Sul PC Windows: ombre del sole, più di sera

Dal [resoconto della prova su Windows](../beta/RESOCONTO-WINDOWS-FPS.md) (28 novembre, v0.0.71.0,
2560×1440, preset Medio, RTX 3080 Ti): le ombre del sole fanno risparmiare il 7–16% di giorno e il
30–33% di sera, quando il sole è basso e le ombre sono lunghe. Col preset Alta (lampioni con
ombra) la stessa diagnosi dava +65% per le ombre del sole e +40% per le luci negli edifici.

### Cosa non costa

- **Il meteo**, a tempo fermo: pioggia, temporale e neve costano lo 0% (`fps-pioggia`). Costa il
  passaggio da un tempo all'altro: subito dopo un cambio il paese scende a 80–90 FPS e un minuto dopo
  torna a 100 e oltre.
- **Il faro nuovo**: 143 FPS di notte dal mare prima, 154 dopo; ai piedi del faro 78 e 80
  (`fps-faro`).
- **Vegetazione, acqua, SSAO, bloom e antialiasing**: sotto il 6% in tutte le diagnosi.

## Dove guardare nella Fase 5

Ipotesi, in ordine di guadagno atteso. Ognuna va misurata con la stessa diagnosi in piazza, di
giorno e di sera, prima e dopo.

1. **Ombre del sole nel paese** (20–43% del fotogramma, di sera il doppio che di giorno). Distanza delle cascate, numero di cascate e risoluzione della mappa
   d'ombra per preset (`src/graphics.rs`). Nel paese gli edifici sono vicini: forse bastano cascate
   più corte. Di sera il costo raddoppia: da provare un limite alla lunghezza delle ombre col sole
   basso.
2. **Luci puntiformi.** Quante luci dei lampioni e delle torce sono accese insieme e quanto arrivano
   lontano. Ipotesi: spegnere quelle lontane dalla camera, o limitarne il numero, come già si fa per
   quelle con ombra (al più 3 nel preset Medio).
3. **Cambio di tempo.** Il calo per un minuto dopo un cambio di meteo fa pensare a materiali,
   particelle o luci create e preparate di nuovo a ogni cambio: da guardare con la riga `[PERF]`.
4. **Viste d'ombra.** Il difetto di Bevy 0.20.1 sulle viste d'ombra che restano nel render è aggirato da
   `graphics::drop_stale_light_views`. Va ricontrollato a ogni aggiornamento di Bevy: se Bevy lo
   corregge, l'aggiramento si toglie.

## Attenzione alla scheda video del container

Il pomeriggio del 30 novembre la RTX 3080 Ti del container ha smesso di rispondere (`nvidia-smi`:
«Failed to initialize NVML: Unknown Error») e il gioco è passato da solo alla Intel integrata: una
diagnosi in piazza così dava 26 FPS di giorno e percentuali diverse, da non confrontare con quelle
sopra. Il 1° dicembre la scheda è tornata. Prima di misurare per la Fase 5, controllare nel log la
riga `AdapterInfo` (deve dire NVIDIA).
