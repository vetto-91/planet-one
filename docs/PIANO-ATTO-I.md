# Piano dell'Atto I — La Piana delle Brume

Fonte: documenti della trama 10 (luoghi e mappa), 11 (trama principale), 12 (personaggi, segreti,
indizi) e 13 (secondarie ed eventi). Il gioco non ha game over né vittoria: finita la trama si
continua a giocare liberamente.

## Che cosa c'è già

- La regione `Nord` (ADR 0033): terreno, Grande Lago con l'isolotto, Rio delle Betulle, Fontebruma
  murata, i 17 luoghi del documento 10 con i loro nomi, la traversata nei due sensi (ADR 0054).
- I 23 abitanti del documento 12 (Fontebruma, Olmo e Nereo, i tre nuclei isolati, Barnaba), con le
  routine, Gaspare all'Approdo e i compagni che viaggiano (Silvia, Guardia Dino).
- La nebbia perenne del Nord (`weather.rs`), che la trama dirada nell'MP-A1-04.
- Il motore delle missioni a tappe (`missions.rs`) accetta già `regione: nord`: la storia si scrive
  in file di testo, come il Prologo.

## Le date

Il Prologo parte il 1° giugno (ADR 0074), quindi le date del documento 10 tornano:

| Missione | Quando | Tempo |
|---|---|---|
| MP-A1-01 Passi nella Bruma | arrivo, ~2 giugno, 07:00 → sera | nebbia e pioggia |
| MP-A1-02 Il Sussurro delle Nove Querce | ~12 giugno (+10 giorni), pomeriggio | pioggia |
| MP-A1-03 Lo Specchio Sommerso del Lago | 21 giugno, solstizio, 08:00 | nebbia sul lago |
| MP-A1-04 Sopra il Tetto delle Betulle | 5 luglio, tramonto → alba | la nebbia si apre, sereno |
| MP-A1-05 Oltre l'Arco del Bosco | fine luglio, 09:00 | sereno |

`tempo:` accetterà una data fissa qualunque (giorno e mese), con la regola già scelta per giugno:
una data passata porta all'anno dopo.

## Le fasi

### A1.1 — La trama principale (MP-A1-01 … 05) — fatta, ADR 0076

- `assets/quests/atto1/missioni.txt`, `dopo: mp05`, `regione: nord`.
- **Arrivo in due varianti** (via del mare o delle profondità) e battuta del compagno che viaggia.
- **Personaggi nuovi**, con modello, profilo di voce e battute: Elia (in soffitta alla locanda),
  Sergente Valerio e i disertori al Bivacco, Freydis «Vela-Bianca», Vago e due esploratori del
  Velo Spezzato, i predoni della nebbia e i saccheggiatori di reliquie.
- **Cose nel mondo:** l'altare delle Nove Querce col cilindro (si accorda con `Q`, come le stele
  del Cenote), i tre Nodi (forziere all'Acquedotto, cassa sul fondale del lago, casse
  dell'isolotto), la lanterna in cima alla Torre Muschiosa, le tende del Bivacco.
- **I bivi:** Nereo (tre scelte), l'isolotto (quattro rami, con la sorte di Renzo nel Prologo e la
  Moneta Madre), il Bivacco (cinque vie: segreti di Dalia e Corrado, credenziale di Aldo o carisma,
  furtività e borseggio, acciaio, patto del ferro), la soglia dell'Arco.
- **La nebbia che si apre** dopo l'MP-A1-04 e **l'alba dalla torre**, con l'isola a sud e la
  muraglia dell'Altopiano a nord.
- I segreti di Dalia e Corrado che servono al Bivacco (dal documento 12).
- Voci delle battute, voce narrante della scena finale, copioni del pilota per ogni missione.

### A1.2 — Fontebruma: segreti, indizi e pedinamenti — fatta, ADR 0077

Dal documento 12, §1 e §5: i segreti dei dodici abitanti, i sette indizi nei mobili, le quattro
carte da sfilare in tasca, i quattro pedinamenti serali nella nebbia.

### A1.3 — Le 19 secondarie (QS-A1-01 … 19)

In due o tre giri, partendo da quelle che legano l'isola al continente (Rosa e Lauro, Pietro e la
Bussola Gemella, la Fonte Grigia col pozzo di Fontevivo, il debito del Corriere in Rosso) e dalle
ricompense uniche (Corazza di Ferro Bruno, Cera d'Oro, Amuleto di Barnaba, la seconda casa).

- **Primo giro — fatto, ADR 0078:** QS-A1-04 (Lauro e Rosa), 08 (Corazza di Ferro Bruno), 11
  (Corriere in Rosso), 16 (Cera d'Oro), 17 (Rocco e Brenno), 18 (Bussola Gemella), 19 (Barnaba).
- **Secondo giro:** 01 (Dalia ed Elia), 02 (la segheria di Brando), 05 (il Ponte Coperto), 06
  (l'ambra), 07 (l'Acquedotto), 14 (la Fonte Grigia, dopo la 07) e 15 (la seconda casa, dopo la 02).
- **Terzo giro:** 03 (la lanterna di Olmo), 09 (le prove di Nereo), 10 (l'arco di Greta), 12 (i
  bracieri di Vespero), 13 (la corsa di Luce).

### A1.4 — I 12 eventi casuali (EC-A1-01 … 12) — fatta, ADR 0079

Come gli eventi del Prologo (`eventi.txt`, ADR 0037 e 0053).

## Scelte dell'autore (3 dicembre 2026)

- **Il primo rilascio** porta solo la trama principale (A1.1), con i segreti di Dalia e Corrado
  che servono al Bivacco; secondarie ed eventi nei rilasci dopo.
- **L'Arco:** chi sceglie di varcarlo vede la scena raccontata del passaggio e torna davanti
  all'Arco; il diario dice che l'Altopiano lo aspetta (Atto II in arrivo). Il gioco continua.
- **La nebbia** dopo l'MP-A1-04 si apre al centro (Fontebruma, il lago) e resta lungo i bordi
  della piana.
- **L'alba dalla torre:** sagome lontane all'orizzonte, l'isola col faro a sud e la muraglia di
  ghiaccio e basalto a nord, visibili solo a cielo aperto.

## Da controllare prima di cominciare

- La profondità del Grande Lago, per la cassa da prendere in apnea.
- La Torre Muschiosa: se ha già una scala interna fino in cima.
- Il passaggio all'Atto II, che ancora non c'è: che cosa succede varcando l'Arco.
