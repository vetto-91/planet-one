# ADR-0074: Trama: la partenza il 1° giugno e i soccorritori in spiaggia

- Stato: accettato
- Data: 2026-12-03
- Versione: v0.0.94.0

## Contesto

Nella verifica della trama riscritta (`docs/VERIFICA-TRAMA.md`) restavano due differenze piccole.

- **La data della partenza.** Il documento 09 vuole il Prologo tutto in primavera, dal 21 marzo a
  «fine maggio / inizio giugno», con l'estate che si apre durante l'Atto I. L'MP-05, invece, portava
  al 21 giugno, il primo giorno d'estate (ADR 0055, scritta quando il documento diceva «inizio
  dell'estate»).
- **Chi trova il naufrago.** Nel documento 01 Ettore vede il corpo dal faro, avverte Gaspare, e
  tutti e due scendono sulla spiaggia. Nel gioco Gaspare aspettava al molo e il giocatore andava da
  lui, mentre Ettore scendeva solo fino al molo (ADR 0047).

## Decisione

**La partenza il 1° giugno.**
- L'effetto `tempo:` accetta `giugno` al posto dei giorni e porta al 1° giugno (`UNTIL_JUNE`).
  L'MP-05 ora fa `tempo: 19.5 giugno sereno`.
- Il 1° giugno, per il calendario del gioco, è ancora primavera: l'estate comincia il 21 giugno,
  quando il giocatore è già sul continente.
- **Data già passata.** Se il giocatore ha già superato la data fissata (per esempio perché ha
  aspettato fino ad agosto), si va alla stessa data dell'anno dopo. Prima il salto non c'era.
  - Vale per `giugno` e per `estate`.
  - Nel giorno esatto si resta lì.
  - I salti in giorni non cambiano.
- Sostituisce la parte «L'estate» dell'ADR 0055.

**Gaspare ed Ettore scendono in spiaggia.**
- Dal risveglio fino al nome (tappe 1–4 dell'MP-01), Gaspare ed Ettore stanno sulla sabbia accanto
  ai rottami (`awakening::RESCUERS`). Non coprono la pozza né gli oggetti.
- Ti salutano quando sei vicino; Gaspare dice di guardarti nell'acqua ferma.
- Detto il nome, tornano al molo e al faro.
- La terza tappa diventa «Parla con Gaspare, il pescatore sceso sulla spiaggia», con la bussola su
  di lui. Dove prima c'era «Raggiungi il pescatore al molo» cambia solo il testo, quindi i salvataggi
  vecchi trovano la stessa tappa.
- Aggiorna l'ADR 0047 sul posto dove aspetta Ettore.

## Conseguenze

- Le battute di Gaspare (`arrivo`, `ritorno`) sono in `assets/world/battute.txt`, con le voci di
  `scripts/gen_voci_prologo.py`.
- Il copione `zzzzzzzzzzz-risveglio` controlla che i due siano scesi e li fotografa (`soccorritori`);
  `z-prologo` controlla la data della partenza.
- Se piove, gli abitanti chiamati dalla storia vanno al riparo (`villagers`, `weather.shelter`), e
  questo vale anche per i soccorritori: al risveglio del 21 marzo il tempo è sereno.
