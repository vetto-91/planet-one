# ADR-0071: Le guardie difendono il giocatore e arrestano chi le aggredisce

- Stato: accettato
- Data: 2026-11-29
- Versione: v0.0.77.0

## Contesto

Segnalazione 2026-11-28_19-44-18: le guardie non attaccavano i banditi che inseguivano il giocatore,
nemmeno dentro il villaggio. Chi attacca una guardia dovrebbe essere arrestato, non ucciso.

Prima le guardie non combattevano mai (lo facevano solo i compagni, ADR 0049), e il giocatore non
poteva colpirle: i colpi raggiungevano solo i nemici.

## Decisioni (scelte dall'autore)

- **Chi corre**: le guardie a piedi e sveglie (`Villager::guard_on_foot`). Quelle di ronda sulle mura
  restano al loro posto, chi riposa alla caserma dorme, Ettore (guardiano del faro) non combatte.
- **Contro i banditi**: una guardia vede un bandito che insegue il giocatore entro 28 m, corre (4,8 m/s)
  e lo colpisce con la lancia (12 di danno ogni 1,2 s) finché non cade. Battuta `aiuto`.
- **Ostilità al primo colpo**: un colpo su una guardia (mischia, freccia, dardo) mette in allarme tutte
  le guardie: chi è entro 32 m insegue il giocatore e lo colpisce (9 ogni 1,2 s). Battuta `aggredita`,
  karma −4. Le guardie non muoiono: la loro vita non scende sotto 30 su 120.
- **Arresto**: con la vita sotto il 30% e una guardia a meno di 3 m, il giocatore è arrestato (le guardie
  non uccidono). Scena raccontata (`Narratore`, `arresto-1..3`); a schermo nero: multa di metà delle
  monete (arrotondata in su), 6 ore che passano, vita almeno al 60%, karma −2; poi in strada davanti
  alla porta della caserma.
- **Fuga**: lontano più di 45 m da ogni guardia per 20 s, l'allarme cessa.
- **Refurtiva** (v0.0.82.0): le monete sfilate di tasca agli abitanti sono segnate come rubate
  (`Thievery.stolen_coins`, nei salvataggi `refurtiva`). All'arresto si tolgono per prime, poi la multa
  è la metà delle monete che restano.
- **Refurtiva dei bauli** (v0.0.86.0): ciò che si prende dal baule di qualcuno è rubato. Un baule ha
  un padrone con la stessa regola del karma dello scasso (ADR 0046): chiuso a chiave, in una casa
  altrui o nella sacrestia (`thievery::owned_chest`); le casse senza padrone e la casa del
  giocatore no. Le monete vanno in `stolen_coins`, gli oggetti in `Thievery.stolen_items` (nei
  salvataggi `refurtiva-oggetti`); rimessi nel baule non contano più. All'arresto le guardie
  confiscano gli oggetti rubati che si hanno ancora (quelli venduti o usati sono persi). Gli oggetti di
  trama (`Relic`: indizi, ricordi) non sono mai refurtiva: servono alle missioni.

## Conseguenze

- `src/guards.rs`: allarme, colpi, arresto; il movimento delle guardie in `villagers::charge`.
- Battute nuove in `assets/world/battute.txt` (ogni guardia: `aiuto`, `aggredita`, `arresto`; il
  narratore: `arresto-1..3`), voci generate con `scripts/gen_voci_prologo.py`.
- Shell: `bandito` fa comparire un bandito già all'inseguimento (prove); stato del pilota `/guardie`
  (`allarme`, `arresto`, `inseguono`). Copione `prove/guardie.txt`.
