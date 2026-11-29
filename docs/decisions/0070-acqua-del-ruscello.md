# ADR-0070: Il ruscello in un canale, sempre visibile, fino al mare

- Stato: accettato
- Data: 2026-11-29
- Versione: v0.0.74.0

## Contesto

Segnalazioni del 2026-11-28 sull'acqua:

- 20-44-01: l'acqua del ruscello «sparisce da certe angolazioni e non raggiunge il mare»;
- 20-46-08: «si vede sotto tra l'acqua e il terreno»; serve un canale vero e l'acqua che scorre;
- 20-46-26: manca la sorgente;
- 20-39-30 e 19-57-43: il pozzo della spiaggia è poco profondo, in quello della piazza non c'è acqua.

Le cause trovate:

- **Ordine dei trasparenti.** Bevy disegna le superfici trasparenti dal centro del riquadro della mesh
  più il `depth_bias`. Gli strati del terreno (sabbia, strade, terra, roccia, neve) hanno il riquadro
  di tutto il terreno (`build_sand_mesh` tiene i vertici estremi). Il nastro del ruscello aveva il
  suo: secondo la posizione della camera finiva disegnato prima di uno strato, che lo copriva perché
  l'acqua non scrive la profondità.
- **Il fondo non scendeva sotto −0,25 m** (`MIN_BED`), per non far scambiare il letto per riva di
  mare. Vicino alla spiaggia la superficie scendeva fino al livello del mare (−1 m) e restava sotto
  il fondo: l'acqua spariva prima di arrivare.
- **Il pozzo della piazza**: il piano dell'acqua stava 1 cm sotto la pietra della vasca.

## Decisioni

- **Il nastro ha il riquadro del terreno.** `water::water_mesh` aggiunge due vertici senza triangoli
  agli estremi della mesh del terreno. Così decide solo il `depth_bias` (3,0, dopo tutti gli strati e
  prima del mare), da ogni angolazione. È la stessa regola degli strati.
- **Canale con le sponde**: profondità 0,75 m, sponde ripide (1,6 m di raccordo), fondo piatto
  (profilo t⁴). L'acqua sta 45 cm sotto il terreno su cui scorre. Ai lati il nastro ha una «gonna»
  che scende di 60 cm sotto la sponda, così non si vede la fessura fra acqua e terreno nelle curve.
- **Alla foce il fondo scende sotto il mare**: dove l'acqua è al livello del mare, il limite
  `MIN_BED` non vale. Il mare risale nel canale e il nastro si ferma dove comincia il mare. Se la
  linea del file finisse prima del mare, `water::to_the_sea` la allunga (al massimo 80 m).
- **Letto di sassi** (texture CC0 Poly Haven `river_small_rocks`): uno strato come gli altri, sulle
  celle bagnate, con `depth_bias` 2,0.
- **Shader del ruscello** (`assets/shaders/stream.wesl`, `terrain::StreamMaterial`): strisce di schiuma
  che scendono a valle, tante quanto è ripido il tratto (pendenza media su ±3 m) e un filo lungo le
  sponde. Usa l'ora della GPU (`globals.time`): il materiale cambia solo quando si accendono o
  spengono le onde nel menu Grafica (ADR 0056).
- **Sorgente** (`src/spring.rs`): una polla tonda in cima al ruscello, pietre attorno, bolle e anelli
  che si allargano, goccioline e un gorgoglio sintetizzato in locale e posizionale
  (`ambience::synth_spring`).
- **Pozzi**:
  - quello della spiaggia ha una canna quadrata di pietra fino all'acqua, 2,8 m sotto il terreno. Il
    terreno ha un buco sotto il parapetto (`awakening::POOL_HOLE`), coperto da una base di pietra. Il
    pozzo resta anche dopo il risveglio;
  - sotto quello della piazza la vasca ha un bordo, e l'acqua sta sopra il fondo: si vede dalla canna e
    dalla Camera di Risonanza.

## Conseguenze

- Uno strato trasparente nuovo sul terreno deve avere anch'esso il riquadro del terreno, e un
  `depth_bias` scelto rispetto agli altri: sabbia 0,5, roccia 0,8, terra 1,2, strade 1,5, letto 2,0,
  neve 2,5, ruscello 3,0, mare 4,0, schiuma del mare 5,0 e oltre.
- Copione `prove/acqua.txt`: foto del ruscello, della foce, della sorgente e dei due pozzi.
