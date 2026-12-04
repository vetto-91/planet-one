# ADR-0077: Atto I, i segreti di Fontebruma e della piana

- Stato: accettato
- Data: 2026-12-04
- Versione: in sviluppo

## Contesto

L'Atto I è uscito con la sola trama principale (ADR 0076). Dei 22 abitanti stabili della Piana delle
Brume solo Dalia e Corrado avevano un segreto, perché servono al Bivacco. Il documento 12 della trama
(§1–3 e §5) dà a ognuno un segreto con dono, valori e confidenza, e aggiunge tre vie per scoprirli
senza la confidenza:
- sette indizi nei mobili;
- quattro carte da sfilare di tasca;
- quattro pedinamenti serali.

## Decisione

**Segreti.** Gli altri 20 abitanti stabili hanno la loro voce in `assets/world/segreti.txt`, con le
battute del documento 12. Gaspare resta uno solo, quello dell'isola: il karma vale in tutte e due le
regioni. Un test controlla che ogni abitante del continente con una casa abbia un segreto. Le 59
battute nuove hanno la loro voce Piper, con i profili che c'erano già.

Gli sblocchi (`camera-fonte-grigia`, `doppio-fondo-ponte`, `frecce-fischianti`…) per ora si
annotano soltanto: li useranno le secondarie della fase A1.3. Due confidenze danno un oggetto:
- Ada dà la Cera d'Oro delle Querce;
- Barnaba dà l'amuleto di rame.

I loro effetti arriveranno con le secondarie che li danno come ricompensa (QS-A1-16 e quella di
Barnaba).

**Indizi nei mobili e regione.** Sull'isola e sul continente ci sono edifici con lo stesso tipo
(«locanda», «caserma», «casa-grande 0»). Per questo `karma::CLUES` porta anche la regione, e
`clue_in` cerca solo nella regione corrente. Nel primo mobile della locanda del Nord ci sono le bende
di Dalia, non la lettera del nonno di Osvaldo. I sette indizi:

| Indizio | Segreto | Dove |
|---|---|---|
| Diario dei primi fondatori | Anziano Vieri | casa-grande 0 |
| Bende e razioni nascoste | Dalia | locanda |
| Disegno del doppio fondo | Brando | casa-grande 1 |
| Lettera allo Jarl Sigurd | Capitano Dario | caserma |
| Cassetta di cedro di Lauro | Luce | casa-media 2 (la Lanterna Spezzata) |
| Taccuino delle stelle del Nord | Nereo | casa-piccola 7 |
| Schema elettrico a carboncino | Barnaba | casa-piccola 10 |

**Carte in tasca.** Con le Dita di Mercurio vengono via, insieme alle monete:
- il cifrario porpora di Sereno;
- il fiore secco di Brenno;
- la nota degli scudi di Corrado;
- il biglietto dell'otre della Guardia Tancredi.

Le carte del Nord si aggiungono a `POCKET_CLUES` e usano lo stesso meccanismo dell'isola.

**Pedinamenti.** Il documento 12 manda Mirta al ponte sul Rio e Barnaba fino al bivio dei
sentieri, a 230–440 m: con l'ora di gioco da 60 s sarebbero passeggiate di ore. Restano i quattro
abitanti e il senso di ciascun pedinamento, con posti più vicini:
- **Mirta** (19:18–20:48) va fuori Porta Sud a liberare un uccello di passo per Agnese;
- **Corrado** (20:30–21:48) lascia uno scudo fuori Porta Nord;
- **Luce** (20:00–21:18) va al lampione fuori Porta Sud;
- **Barnaba** (21:30–22:48) scende dalla collina lungo il sentiero ovest.

Le icone degli oggetti nuovi sono quelle che c'erano già (lettera, taccuino, pagine, scatola,
amuleto): niente asset nuovi.

## Conseguenze

- Ogni abitante della piana si può conoscere fino al segreto. Il diario «Volti e segreti» si riempie
  anche sul continente.
- Le secondarie della fase A1.3 possono contare sugli sblocchi dei segreti.
- Verifica: `prove/atto1-segreti.txt` prova la confidenza di Barnaba col dono, le bende nella locanda
  del Nord, il cifrario sfilato a Sereno e il pedinamento di Luce.
