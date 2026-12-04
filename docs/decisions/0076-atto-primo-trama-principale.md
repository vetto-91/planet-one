# ADR-0076: Atto I, la trama principale della Piana delle Brume

- Stato: accettato
- Data: 2026-12-03
- Versione: v0.0.96.0

## Contesto

Il Prologo finisce con la partenza per il Continente del Nord (ADR 0054, 0074). Sul continente c'erano
già il terreno, Fontebruma, i 23 abitanti e i 17 luoghi dei documenti 10 e 12 della trama, ma nessuna
storia. Il piano è in `docs/PIANO-ATTO-I.md`. L'autore ha scelto:
- un primo rilascio con la sola trama principale, cioè le cinque missioni del documento 11;
- secondarie, eventi, indizi e pedinamenti nei rilasci dopo.

Il gioco non ha game over né schermata di vittoria: finita la trama si continua a giocare.

## Decisione

**La storia nei file.** Le cinque missioni (`mpa101`…`mpa105`) stanno in
`assets/quests/atto1/missioni.txt`, con `regione: nord`, e partono dopo l'MP-05. Il motore ha
qualche aggiunta generale, che servirà anche alle secondarie.

Negli abitanti:
- `presenza: <missione> <da> [<a>]` e `assenza: sbloccato <cosa>`: una persona c'è solo in una parte
  della storia (`story::story_presence`). Contano solo le missioni già cominciate.
- `chiamata: <missione> <tappa> x z dx dz`: durante una tappa l'abitante va in un posto.
  - Se il posto è oltre 80 m e il giocatore non vede né lui né il posto, ci compare subito.
  - Esempio: Vieri dalla piazza all'Arco.

Nelle tappe:
- `nemici: <n> <x> <z> <nome> [se <cosa>]`: un gruppo esce quando ci si avvicina.
  - Abbattuti tutti, si sblocca `<nome>-vinti`.
  - Se la tappa passa prima, perché li si è aggirati, se ne vanno.
- `quando: magia <x> <z> <r>`: un incantesimo lanciato lì (l'altare delle Nove Querce).
- `quando: sbloccato a | b`: basta una delle due cose.
- `racconto:`: una scena raccontata a tappa fatta, senza viaggio.
- `tempo: <ora> <giorno>-<mese>`: un salto fino a una data fissa. Una data passata porta all'anno
  dopo, come per giugno (ADR 0074).

Nei dialoghi:
- `> [se <cosa>]` e `> [se non <cosa>]`: battute che dipendono da ciò che è sbloccato.
- Le risposte possono chiedere un oggetto (`[ha moneta 40]`) o più sblocchi insieme
  (`[sbloccato segreto-dalia+segreto-corrado]`).
- Le condizioni dei dialoghi vedono anche gli sblocchi dei segreti e la sorte del ladro di «Denaro
  Rubato»: `ladro-ucciso`, `ladro-risparmiato`, `ladro-patto`, `moneta-madre` (`karma::story_flags`).

**Le date.** Con la partenza il 1° giugno (ADR 0074) le date del documento 10 tornano:
- arrivo verso il 2 giugno;
- dieci giorni dopo le Nove Querce;
- il lago il 21 giugno, al solstizio;
- la torre il 5 luglio.

Il Bivacco segue subito la torre, non a fine luglio: Luce dice che i disertori scendono «entro
domattina».

**Le persone e le cose nuove.**
- **Persone:** Freydis e Vago sull'isolotto, il Sergente Valerio e due soldati al Bivacco.
  - Riusano modelli che c'erano già: l'arciera, il ladro (Vago è della compagnia di Renzo), la guardia.
  - Hanno persona, profilo di voce e voci generate come gli altri.
  - Elia, nascosto nella soffitta di Dalia, per ora è solo nel suo segreto: arriva con la QS-A1-01.
- **Segreti:** quelli di Dalia e Corrado (documento 12) aprono la prima via del Bivacco.
- **Oggetti di trama**, con le icone: Cilindro delle Nove Querce, Nodo di Risonanza (tre), Pietra del
  Sole, Olio di Luce Bianca, Chiave della Torre Muschiosa, Ordini Sigillati, Corno Runico di Passo,
  Mappe dei passi glaciali.
- **Casse e luoghi** (`act_one.rs`):
  - le casse dei tre nodi (Acquedotto, fondale del lago, isolotto) e il forziere del Bivacco con gli
    Ordini Sigillati, ognuna dalla sua tappa in poi;
  - il cilindro che resta sull'altare, il lume in cima alla Torre Muschiosa;
  - il Bivacco che dopo la torre passa dai predoni ai disertori: lì i banditi non tornano più.
- **La Torre Muschiosa** sul continente è alta 16 m invece di 8, così sporge dalle chiome
  (`places::ruined_tower_top`).

**Il cielo che si apre.**
- Dopo la torre (`cielo-aperto`) la nebbia perenne resta solo oltre 410 m dal centro, lungo i crinali
  est e ovest (`story::veiled`).
- Al centro torna il meteo del calendario.
- All'orizzonte compaiono due sagome:
  - a sud l'isola col faro, nella direzione giusta della mappa comune ma più vicina del vero e ridotta
    in proporzione, perché la camera vede fino a 1 km;
  - a nord la muraglia di basalto e neve dell'Altopiano, senza la nebbia di distanza del
    motore (colori già velati), altrimenti la neve non si vedrebbe.

**I bivi.**
- **Nereo:** tre risposte (equilibrio, luce aperta, velo selettivo).
- **L'isolotto:** quattro rami: tregua con la Moneta Madre o col carisma, duello al fianco di
  Freydis, furto silenzioso, accordo col Velo Spezzato. Le prime battute di Vago cambiano secondo la
  sorte di Renzo.
- **Il Bivacco:** cinque vie, ognuna con i suoi sblocchi per l'Atto II:
  - i segreti di Dalia e Corrado;
  - il contrassegno di Aldo oppure il carisma;
  - gli Ordini Sigillati presi dal forziere;
  - l'acciaio, con Valerio e i suoi che diventano nemici;
  - quaranta monete.

**La soglia dell'Arco (scelta dell'autore).** L'Atto II non c'è ancora.
- Passando sotto l'Arco parte la scena raccontata del passaggio, con la voce narrante, e si resta lì.
- Il diario chiude l'Atto I: l'Altopiano arriverà con l'Atto II.
- Chi non è pronto semplicemente non ci passa.

**Correzioni trovate giocando.**
- **Le strade di Fontebruma.** Gli abitanti usavano il grafo delle strade dell'isola. Era costruito una
  volta sola e non si rifaceva cambiando regione, così a Fontebruma ogni percorso partiva verso le
  strade di Fontevivo e usciva da Porta Sud.
  - Il grafo ora si rifà quando cambia il paese.
  - Anche i capi della strada grande sono stati spostati dentro le due porte.
  - Ci sono un test (`fontebruma_routes_stay_inside_the_walls`) e un copione (`nord-mattino`).
- **Le chiamate in piazza.** Luce e il Capitano Dario hanno una `chiamata:` in piazza per le tappe in
  cui li si cerca, così il giocatore li trova subito.

## Conseguenze

- I copioni `atto1-a`, `atto1-b` e `atto1-c` giocano le cinque missioni dall'approdo all'Arco;
  `nord-mattino` controlla Fontebruma all'alba, `atto1-orizzonte` le sagome dalla torre.
- Con l'Atto II la tappa dell'Arco diventerà un viaggio (`viaggio`) invece di un racconto.
- `scripts/assign_voci.py` aveva perso il profilo del Giocatore: ora è fra i personaggi extra.
