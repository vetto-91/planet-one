# ADR-0079: Atto I, i dodici eventi della Piana delle Brume

- Stato: accettato
- Data: 2026-12-04
- Versione: v0.0.99.0

## Contesto

Il documento 13 della trama, parte II, descrive dodici eventi casuali per la Piana delle Brume
(EC-A1-01 … 12). Come quelli del Prologo (ADR 0037 e 0053), capitano quando il giocatore passa da un
punto nelle condizioni giuste di ora e meteo, e si annotano nel diario a cose fatte. Rispetto al
Prologo, molti hanno persone di passaggio (un colportore, due passanti, un predone, un mercante, due
esploratori) e cose che ci sono solo in quel momento (un cervo bianco, una barca, una quercia spaccata
dal fulmine…).

## Decisione

**Il file.** `assets/quests/atto1/eventi.txt`: dodici missioni `tipo: evento`, con `regione: nord` e
`dopo: mpa101`. Il motore lo legge dopo gli eventi del Prologo.

**Chi passa per un evento.** I sette personaggi nuovi stanno in `assets/world/nord/abitanti.txt` con
`presenza:` sulla tappa del loro evento e due righe nuove:
- `presenza-ore: <dalle> <alle>`, anche a cavallo della mezzanotte;
- `presenza-meteo: <meteo>`.

Così Martino c'è solo nella nebbia di giorno, i passanti sotto la tettoia solo quando piove, il
predone della corda solo di sera e di notte. Chi ha `presenza-meteo:` non va al riparo quando piove,
come gli altri abitanti: è lì proprio per quel tempo, e senza casa resterebbe nascosto sotto terra.
Le tappe «parla» non chiedono il meteo, perché il dialogo non lo vede: basta la presenza. Ognuno ha il suo profilo di voce, la sua persona per la
chat con l'IA e i saluti.

**Le cose nel mondo** (`src/north_events.rs`). Come gli eventi dell'isola: ogni cosa c'è solo mentre
la sua tappa aspetta, nelle sue ore e col suo meteo, e solo vicino al giocatore.
- **Da guardare:** il cervo bianco all'alba.
- **Da toccare:** i tre funghi d'argento sotto la pioggia.
- **Da aprire:** il baule fra le radici della quercia antica, la cassa della barca alla deriva
  (chiusa a chiave), il cuore della quercia spaccata, il tronco cavo dei contrabbandieri, la cassetta votiva
  del cippo dei fondatori. I mobili hanno un tipo nuovo, `Hollow` («Apri tronco cavo»).
- **Di scena:** la corda tesa fra due paletti, il carretto del sale con la ruota nel fango, i tre
  fuochi azzurri che girano sopra l'Acquedotto.
- Il cervo, la barca e gli altri sono fatti di forme semplici: il gioco non ha un modello di cervo.

**Effetti.**
- **I fuochi azzurri** (si risponde con una magia, `quando: magia`) riportano al massimo vigore,
  magia e vita, una volta sola.
- **La campana nella nebbia:** dopo la prima tappa di EC-A1-12 un rintocco arriva ogni otto secondi
  dalla direzione della chiesa di Fontebruma (`bells::strike_at`), finché non si trova il cippo.
- **Voci di luoghi:** uno sblocco `voce-<nome del luogo>` annota il luogo sulla mappa con un «?»
  (`places::rumor_key`). Lo usano i passanti (Acquedotto e Podere) e Martino (la Capanna
  dell'eremita).
- **Il medaglione** di EC-A1-09 si sfila di tasca a Ivo con le Dita di Mercurio, come le carte dei
  segreti (`karma::POCKET_CLUES`).

**Eventi che si ripetono.** La corda tesa torna ogni 5 giorni, il nascondiglio sul Rio ogni 4. Quando
un evento ripetuto ricomincia, il motore lo annota (`Missions::take_restarted`) e `north_events` toglie
gli sblocchi che il mondo aveva dato (i predoni vinti, il tronco aperto) e fa dimenticare il mobile
(`Containers::forget`), che torna pieno.

**Scelte sul documento 13.**
- **Martino** non segue il giocatore fino al sentiero: la scelta di accompagnarlo chiude l'evento con
  il karma, le monete e il luogo annotato.
- **Il cervo** non scappa se si impugna un'arma: il gioco non controlla ancora l'arma in mano per gli
  eventi. Basta guardarlo da vicino all'alba.
- **La quercia spaccata** c'è solo durante il temporale, non «subito dopo».
- **I funghi d'argento** si raccolgono senza limite di tempo e senza Mirta sul posto; il pensiero la
  ricorda.
- **La barca** c'è dalle 18 alle 22, non anche dopo la pioggia.
- **La contesa al confine:** pacificare (Carisma 12) o smascherare Ivo col medaglione; il duello resta
  una scelta raccontata, senza combattimento.
- **L'Esperienza in Sapienza** degli eventi che la danno arriva dalla scoperta dei luoghi annotati.

**Script delle voci.** `scripts/gen_voci_abitanti.py` si fermava su `assets/ai/modelli.txt`, il
catalogo dei modelli dell'IA, che non è una persona: i personaggi dopo di lui in ordine alfabetico e i
congedi non venivano generati. Ora lo salta.

## Conseguenze

- Il Nord ha dodici eventi, due dei quali si ripetono.
- `prove/atto1-eventi.txt` li percorre tutti, forzando ora e meteo dalla shell.
- Gli sblocchi degli eventi che non hanno ancora un seguito (`fuochi-azzurri`, i funghi, il cervo) si
  annotano soltanto.
