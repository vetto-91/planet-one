# ADR-0078: Atto I, le secondarie del primo giro

- Stato: accettato
- Data: 2026-12-04
- Versione: v0.0.98.0

## Contesto

Il documento 13 della trama descrive 19 missioni secondarie per la Piana delle Brume (QS-A1-01 … 19).
Il piano dell'Atto I (`docs/PIANO-ATTO-I.md`, fase A1.3) le divide in giri. Il primo comincia da
quelle che legano l'isola al continente e da quelle che danno le ricompense uniche.

Alcune secondarie dipendono da altre che non ci sono ancora:
- la seconda casa (QS-A1-15) vuole i progetti di Brando (QS-A1-02);
- la Fonte Grigia (QS-A1-14) vuole l'Acquedotto (QS-A1-07).

## Decisione

**Il primo giro: sette secondarie** in `assets/quests/atto1/secondarie.txt`. Il file è nuovo e ha lo
stesso formato delle altre missioni; il motore lo legge dopo le secondarie del Prologo. Tutte hanno
`regione: nord` e `dopo: mpa101`: cominciano quando si è arrivati a Fontebruma.

| Missione | Chi la dà | Ricompensa |
|---|---|---|
| qsa104 Il Diario nella Stazione Abbandonata | Luce → Rosa sull'isola | karma, fiducia di Rosa e Luce, 25 monete |
| qsa111 Il Debito del Corriere in Rosso | Sereno | la lettera dei tre allievi (`lettera-tre-allievi`) o l'oro antico |
| qsa108 La Corazza di Ferro Bruno | Corrado | Corazza di Ferro Bruno |
| qsa117 Due Fuochi nella Stessa Cenere | Rocco e Brenno | Campana d'Elettro, carbone in regalo (`fratelli-riconciliati`) |
| qsa116 Il Canto Cieco e la Cera d'Oro | Mirta, poi Ada, Giona e Milo | Cera d'Oro, `canzone-di-leandro` |
| qsa118 Le Case sull'Acqua che Non Affonda | Tullio e Sira → Beppe e Pietro sull'isola | Mantello di giunchi, `genitori-pietro-vivi` |
| qsa119 Il Cucchiaio di Barnaba e i Sassi che Parlano | Barnaba | Mappa a carboncino, amuleto di rame |

Il secondo giro avrà Dalia ed Elia, la segheria di Brando, il Ponte Coperto, l'ambra di Mirta,
l'Acquedotto, la Fonte Grigia e la seconda casa. Il terzo avrà la lanterna di Olmo, le prove di
Nereo, l'arco di Greta, i bracieri di Vespero e la corsa di Luce.

**Oggetti.**
- Un'armatura nuova, la Corazza di Ferro Bruno: lascia passare il 65% del danno, pesa 7 kg (fra il
  cuoio e la maglia) e non si compra.
- Dodici oggetti di trama per le tappe: la Bussola Gemella, i cunei di quercia, il mantello di
  giunchi, il bauletto cifrato, il ferro lacustre, il carbone vivo, la sbarra di rame, l'unguento,
  la Campana d'Elettro, il collirio, il cucchiaio di Barnaba e la sua mappa.
- Le icone sono quelle che c'erano già: niente asset nuovi.

**Effetti delle ricompense.**
- Il **mantello di giunchi** allunga il fiato sott'acqua di 6 secondi (`diving::BREATH_CLOAK`).
- La **mappa di Barnaba** annota con un «?» tutti i luoghi della piana non ancora scoperti
  (`places::barnaba_map`). La annota anche il segreto di Barnaba, che sblocca la stessa cosa.
- La Cera d'Oro e l'amuleto di Barnaba sono già una confidenza (ADR 0077); le missioni li danno
  solo a chi non li ha (`dai-se-manca:`). Pioggia e temporale non penalizzano ancora l'arco, la
  lanterna o chi sta all'aperto, quindi i due oggetti restano ricordi finché non lo faranno.

**Cose nel mondo** (`src/act_one.rs`).
- Le casse della trama hanno un aspetto: cassa, cassa sul fondale, nido, mucchietto.
- I mobili hanno due tipi nuovi, `Nest` e `Heap` («Apri nido», «Apri mucchio»).
- Le casse nuove compaiono dalla tappa che le chiede:
  - il bauletto sulla riva del Rio;
  - tre mucchietti di ferro sulla riva sud del lago;
  - la cassa stagna sotto la palafitta;
  - il nido della gazza.
- I tre sassi parlanti di Barnaba stanno sulla collina, con un'asta di rame piegata dalla burrasca
  che la sua tappa raddrizza.

**Scelte sul documento 13.**
- **Cassetta di Lauro.** Resta l'indizio nel baule della Lanterna Spezzata (ADR 0077). La missione
  di Luce chiede di prenderla e di portarla a Rosa; Rosa tiene l'anello e le lettere.
- **Corrado e Rocco.** Il doc 13 vuole il carbone comprato o regalato. Il sacco si dà sempre: se i
  fratelli non sono ancora riconciliati, Rocco lo segna sul conto di Corrado. Così la corazza non si
  blocca per mancanza di monete.
- **La campana.** Il doc 13 offre tre vie: i Guanti Isolanti, l'Intelligenza 13 o la sbarra di
  Corrado. Tutte e tre restano come risposte a Rocco, e la sbarra di Corrado arriva comunque: le
  tappe a file di testo non saltano un passo secondo una scelta. Corrado commenta la via scelta.
- **Il mantice.** Si sta accanto alla forgia di Corrado, senza un gioco di ritmo.
- **Il temporale di Barnaba** arriva con un salto `tempo: 18 0 temporale`: l'ora, il giorno stesso,
  il meteo. Il fulmine è raccontato nel pensiero della tappa.
- **I genitori di Pietro.** La cassa stagna sta sul fondale accanto alla prua spezzata, come dice
  il segreto di Tullio. La bussola passa da Beppe e resta a Pietro.

## Conseguenze

- Sette secondarie del Nord, quattro delle quali portano sull'isola (Rosa, Beppe e Pietro) o
  ricordano il Prologo (la sorte di Renzo, i Guanti Isolanti).
- Le voci delle battute nuove sono generate con Piper e i profili che c'erano già.
- `prove/atto1-secondarie.txt` percorre le sette missioni.
- Gli sblocchi `lettera-tre-allievi`, `canzone-di-leandro`, `genitori-pietro-vivi` e
  `lettere-di-lauro` per ora si annotano soltanto: li useranno l'Atto II e i finali.
