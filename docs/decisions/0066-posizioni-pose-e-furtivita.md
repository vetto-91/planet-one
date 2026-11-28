# ADR-0066: Posizioni, pose dal codice e furtività

- Stato: accettato
- Data: 2026-11-28
- Versione: v0.0.72.0

## Contesto

L'autore ha chiesto di potersi accovacciare e sdraiare per non farsi vedere, con una barra
Nascosto/Visto, e un indicatore generale del karma: azzurro se buono, grigio chiaro se neutro, rosso
se cattivo. Nelle stesse segnalazioni F12 del 28 novembre c'erano altri difetti di animazione:
- in acqua il personaggio camminava inclinato;
- a letto gli abitanti stavano rigidi come in piedi;
- sulle panchine non ci si poteva sedere.

I modelli hanno solo le clip del pacchetto CC0 (camminare, correre, saltare…). Il pacchetto di
origine non è su ogni PC, e ricomporre i modelli richiede Blender. Prima di questa decisione non
c'era nessuna misura di quanto si è visti: ogni controllo era un sì o un no istantaneo, cioè il
raggio fisso dei nemici, il cono del pedinamento e la distanza delle guardie per il borseggio.

## Decisioni

- **Posizioni** (`src/stance.rs`):
  - C accovacciati, X sdraiati; lo stesso tasto fa rialzare.
  - La capsula si accorcia (1,15 m e 0,6 m) restando con i piedi 0,85 m sotto il centro, così
    appoggio, gradini e acqua non cambiano.
  - Non ci si alza se sopra c'è qualcosa.
  - Velocità ×0,55 accovacciati e ×0,25 sdraiati; niente corsa, salto, scatto né armi in mano.
  - Gli occhi e la camera si abbassano.
  - In acqua profonda si torna in piedi: si nuota.
- **Tasti spostati:** la scheda Personaggio passa da C a K, lo scatto da X ad Alt sinistro.
- **Pose dal codice** (`src/pose.rs`): dopo le animazioni e prima della propagazione, si girano le
  ossa sopra la clip in corso, nello spazio del modello. Le operazioni sono tre:
  - `Turn`: rotazione attorno a un asse;
  - `Aim`: punta l'osso verso una direzione e si può ripetere senza accumulare;
  - `Shift`: sposta il bacino.

  Le pose sono accovacciato, sdraiato (anche strisciando), a galla, bracciata, seduto e a letto, e
  cambiano con una dissolvenza di 0,2 s. Con la clip ferma (personaggi lontani) valgono solo le
  pose idempotenti, cioè quella del sonno.
- **Panchine:** E vicino a una panchina fa sedere; un tasto di movimento fa alzare un passo davanti.
- **Consapevolezza** (`src/stealth.rs`): ogni nemico, guardia e abitante sveglio ha un valore da 0
  a 1, che sale secondo:
  - il campo visivo: pieno entro ±60°, ridotto di lato, nullo alle spalle;
  - la linea di vista;
  - la distanza (fino a 22 m, meno al buio e sdraiati);
  - la luce: giorno, lampade accese vicine, lume e lanterna;
  - la posizione;
  - la corsa, che si sente anche alle spalle e dietro un muro.

  La Furtività e il Mantello del Navigatore la rallentano. Quando nessuno vede, il valore scende.
  - I nemici inseguono quando arriva a 1, invece del raggio fisso di 14 m.
  - Il colpo a chi non ti ha ancora visto fa danno doppio, una volta sola.
  - Borseggio: +12% se nessun altro guarda, −25% sotto gli occhi di qualcuno. La multa delle
    guardie arriva solo da chi ti stava guardando (barra a metà) o da chi è a un passo.
  - Pedinamento: si viene scoperti quando chi segui arriva a 1, o se gli si arriva addosso in piedi.
  - Muoversi nascosti vicino a chi guarda allena la Furtività.
- **HUD:**
  - la barra «Nascosto → Sospetto → Visto», dal grigio al giallo al rosso, sopra il vigore; si vede
    da accovacciati o sdraiati, o quando qualcuno ti sta notando;
  - il karma accanto alle monete, con colore e parola: Buono da +15, Cattivo da −15, Neutro in mezzo.
- **Borseggio:** gli abitanti guardano verso il loro −Z, come dicono `villagers::yaw_towards` e lo
  «sguardo» del pilota automatico. Il controllo «alle spalle» usava +Z, cioè il davanti: corretto.

## Conseguenze

- Le pose sono meno naturali di clip vere, ma funzionano subito su ogni PC e su tutti i modelli,
  che hanno lo stesso scheletro.
- La consapevolezza costa un raggio per osservatore vicino e nel campo visivo, a ogni fotogramma.
  Gli osservatori sono decine, solo entro 29 m.
- Lo stato del pilota automatico ha i campi nuovi `/giocatore/postura`, `/giocatore/posa`,
  `/giocatore/seduto`, `/giocatore/nascosto` e `/giocatore/luce`.
