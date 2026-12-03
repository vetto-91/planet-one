# Verifica della trama (2 dicembre 2026, v0.0.92.0)

> **Decisioni dell'autore (2 dicembre).** Tiro-Scheria, Hanna e Cassia vanno **a sud** (strada 2 qui
> sotto); Agnese viene **da ovest**, e la via sotto il mare aveva più rami; il Viandante dice
> «Fermalo» e chiude la quest secondo com'è finita col ladro. Testi e voci sono già cambiati: le
> tabelle qui sotto descrivono com'era prima.
>
> **Decisioni del 3 dicembre (ADR 0074).** La partenza è il **1° giugno**, alla fine della primavera
> (se quella data è già passata, quella dell'anno dopo). **Gaspare ed Ettore scendono sulla spiaggia**
> al risveglio, e il nome si dice lì. Le due «piccole differenze» qui sotto sono risolte.

Confronto fra i documenti di trama in `docs/Trama-Planet-One/` (riscritti il 1° e il 2 dicembre) e
ciò che è già nel gioco: missioni principali e secondarie (`assets/quests/prologo/`), «Denaro Rubato»,
eventi, abitanti e segreti (`assets/world/`), persone della IA (`assets/ai/`), il Continente del Nord
(`assets/world/nord/`), età e classi (`src/character.rs`).

I documenti 06–08 e 11–17 descrivono cose non ancora costruite (Atto II, gli altri continenti, i
finali): di quelli si è controllato solo che il gioco non li contraddica.

## Coerente

- **Missioni principali del Prologo** (MP-01…MP-05): titoli, tappe, luoghi, Disco di Tiro, Quipu
  Maestro, Porta Sommersa, Sera delle Lanterne, le tre scelte della partenza (mare, profondità,
  rimandare). Le battute di Gaspare sul nome («Nessuno») sono quelle del documento 01.
- **«Denaro Rubato»**: tavoletta del ladro, le quattro vie (spada, grazia con la Moneta Madre, patto,
  tenere le monete), «Ci rivedremo a nord».
- **Abitanti dell'isola**: i 26 personaggi del documento 04 ci sono tutti, con ruolo, casa, turni e
  orari uguali; i segreti di `segreti.txt` sono quelli della tabella del documento 04 (Viandante con
  Renzo e Cassia, Gaspare e il timone di cedro, Gino e Marta, il campanaccio di Ida, il Libro degli
  Approdi, lo Scudo dell'Orlo, Lauro, l'anfora, l'astrolabio, la chiave di rame, le dieci guardie).
- **Secondarie** QS-01…QS-17 (più QS-18 «L'Accordo») ed **eventi** EC-01…EC-12: tutti presenti, con
  gli stessi titoli e lo stesso senso.
- **Età e classi**: Giovane 18–26, Adulto 27–45, Maturo 46–70; Guerriero, Esploratore, Studioso,
  Mercante, Personalizzato, come nel documento 02.
- **Continente del Nord**: i 22 abitanti di `nord/abitanti.txt` sono quelli del documento 12 (Vieri,
  Dalia, Brando, Mirta, Corrado, Luce, Sereno, Capitano Dario, le tre guardie, Olmo, Nereo, Giona,
  Ada, Milo, Rocco, Brenno, Tullio, Sira, Nonna Calliope, Barnaba) più Gaspare all'approdo.
- **Il segreto finale (documento 99)**: nessun testo del gioco nomina la Terra, la fisica o i 48°.

## Da decidere: dove sta Tiro-Scheria

I documenti nuovi mettono **Tiro-Scheria, Hanna di Sidone e Cassia nel Continente del Sud**
(documenti 04, 07). Il gioco li mette **a nord**:

| Dove | Testo nel gioco |
|---|---|
| `segreti.txt`, Ettore | «una luce che viene dal nord… Hanna, guardiana di un faro sul continente» |
| `secondarie.txt` QS-02 | «Guarda a nord, oltre la nebbia… un punto color ambra che risponde» |
| `secondarie.txt` QS-11, Tonio | «Questo è un porto del nord. Tiro-Scheria.» |
| `segreti.txt`, Viandante | «Cassia ha passato lo Stretto anni fa» (lo Stretto è a nord) |

Anche i documenti non sono d'accordo fra loro: il 09 (QS-02) dice ancora che Hanna risponde «dal buio
settentrionale». Il documento 00 propone due strade:

1. **Cambiare le parole** quando si faranno gli altri continenti: «oltre il mare / a sud» al posto di
   «a nord» (il fascio del faro di Ettore, dalla v0.0.75.0, illumina già solo il mare a sud).
2. **Lasciarle**: i Fenici hanno stazioni lungo tutte le rotte, e la luce di Hanna a nord è una di
   quelle; Tiro-Scheria resta la loro patria a sud.

## Da decidere: da dove viene Agnese

- Documento 04: Agnese viene dal **Continente dell'Ovest** (Nepantla, allieva di Tlacaelel) ed è
  arrivata dalla grotta.
- Gioco (`segreti.txt`, MP-03, QS-18): «sono nata in alto, in una città piena di fiori… sugli
  altopiani del continente», scesa dal cunicolo della grotta.
- Ma il cunicolo della grotta, nel gioco, porta alla Porta Sommersa che «guarda a nord» e sbuca sul
  Continente del Nord. Chi gioca capisce che Agnese viene dal nord.

Basterebbe dire «di un continente lontano, a ovest» nel segreto di Agnese, e spiegare perché la via
della grotta porta a nord (per esempio: la via sotto il mare ha più rami, e quello dell'ovest è
crollato).

## Piccole differenze

- **Il Viandante chiede di uccidere il ladro** («Uccidilo e riporta qui il mio denaro», «Il ladro non
  darà più fastidio a nessuno»), mentre la trama lo vuole mite e contento se il ladro è risparmiato.
  Si potrebbe dire «Fermalo» e cambiare la battuta finale secondo l'esito.
- **La data della partenza**: il documento 09 vuole la fine del Prologo a fine maggio / inizio
  giugno, ancora in primavera; il gioco salta al primo giorno d'estate (21 giugno, ADR 0055).
- **Chi trova il naufrago**: per il documento 01 Gaspare ed Ettore lo raggiungono sulla spiaggia; nel
  gioco Ettore scende dal faro e il giocatore va da Gaspare al molo. Il senso è lo stesso.
