# ADR-0073: Fase 5, le ombre delle luci e le luci spente

- Stato: accettato
- Data: 2026-12-01
- Versione: v0.0.90.0

## Contesto

La Fase 5 (prestazioni) parte dalle misure di [docs/perf/NOTE-FASE-5.md](../perf/NOTE-FASE-5.md). La
diagnosi diceva che le «ombre del sole» costavano il 20–43% del fotogramma nel paese. Separando le
voci, con interruttori di misura e corse alternate con e senza nello stesso eseguibile
(`scripts/misura_fps.sh`, copione `prove/fps-fase5.txt`, RTX 3080 Ti, 1920×1080, preset Medio), è
venuto fuori altro:

| prova | paese giorno | paese sera | porto sera | forno | campagna |
|---|---|---|---|---|---|
| tutto come prima | ~115 | ~82 | ~87 | ~82 | ~135 |
| senza ombre delle luci puntiformi | 144 | 147 | 158 | 154 | 150 |
| senza ombre del sole | +13% | +7% | +10% | +12% | +4% |
| sole: 2 cascate, mappa 1024 o 60 m | ±5% | ±5% | ±6% | ±6% | ±5% |
| luci puntiformi: mappa 512 invece di 1024 | −1% | −1% | −4% | +4% | −4% |

Il costo vero erano le **ombre delle luci puntiformi**: ogni luce che fa ombra ridisegna la scena sei
volte, una per faccia del cubo, e il Medio ne permetteva tre entro 30 m dalla camera. La diagnosi le
spegneva insieme al sole (con le ombre spente il budget delle luci va a zero), da qui l'equivoco. La
grandezza della mappa non conta: il costo è ridisegnare la geometria, non riempire i pixel.

Inoltre, di giorno in piazza c'erano 55 luci puntiformi visibili e solo 19 accese: i lampioni spenti
hanno intensità zero ma il render li estrae lo stesso.

## Decisioni (scelta dell'autore per le ombre)

- **Meno luci con ombra, e più vicine** (`graphics::point_shadow_budget`, `point_shadow_range`):
  - Medio: 1 luce (prima 3), entro 12 m (prima 30);
  - Alto: 2 luci (prima 4), entro 20 m;
  - Basso e Integrata: nessuna (prima 2 e 1).
  Le altre luci illuminano come prima, senza ombra. A vedere si perde poco: in piazza la sera le foto
  sono quasi uguali; vicino a una lampada manca l'ombra delle persone sul muro.
- **Le luci spente si nascondono** (`graphics::hide_dark_lights`): una luce puntiforme con intensità
  zero diventa invisibile e torna visibile appena si riaccende. Si toccano solo le luci nascoste da lì
  (`DarkHidden`), non quelle con una mesh o dei figli, né quelle che fanno ancora ombra.
- **Le stagioni aggiornano solo ciò che cambia** (`seasons::apply_season`): la neve che si scioglie non
  riscrive più i materiali dell'erba e le trasformazioni dei fiori. Nella misura del cambio di tempo
  (`prove/fps-meteo-cambio.txt`) il calo dopo la nevicata non si è visto né prima né dopo: la
  correzione toglie lavoro inutile, ma il guadagno non è misurabile.
- **Strumenti di misura che restano** per le prossime volte: `scripts/misura_fps.sh` (mediana per
  vista, corse alternate con e senza), `PLANET_ONE_SENZA=luci-spente,stagioni-mirate` (spegne
  un'ottimizzazione), e solo per le misure `PLANET_ONE_OMBRE=cascate,mappa,distanza` (0 cascate = sole
  senza ombre), `PLANET_ONE_OMBRE_PUNTI`, `PLANET_ONE_MAPPA_PUNTI`, `PLANET_ONE_RAGGIO_PUNTI`. Stato
  del pilota `/luci` (totali, visibili, accese, con ombra).

## Risultato

Preset di prima (3 luci entro 30 m) contro i nuovi, a corse alternate:

| vista | prima | ora | guadagno |
|---|---|---|---|
| dentro il forno | 79,0 | 125,5 | +59% |
| paese di sera | 84,0 | 132,5 | +58% |
| porto di sera | 83,5 | 117,5 | +41% |
| paese di giorno | 116,5 | 155,5 | +33% |
| campagna di giorno | 133,5 | 145,0 | +9% |

Le luci spente nascoste valgono da sole circa +4–5% di giorno (paese e campagna).

## Secondo giro (2026-12-02)

Misure con la stessa procedura, più una traccia di Bevy (feature `profiling`, riassunta da
`scripts/riassumi_trace.py`) e il conto degli oggetti mossi (`PLANET_ONE_CONTA_MOSSI`):

- **Sulla RTX il limite è il processore, non la scheda**: la scala al 50% non cambia gli FPS (±10%). Il
  thread principale è occupato al 92% (`PostUpdate` con la propagazione delle trasformazioni, il passo
  fisso con la fisica, `Update`), il render al 70%.
- **Le ossa animate** sono 2.000 delle 2.300 trasformazioni cambiate a ogni fotogramma (una trentina di
  personaggi in piazza la sera), e Avian rifà la propagazione anche prima di ogni passo fisico. Ma con
  tutte le animazioni ferme si guadagna al più il 9%: animare meno spesso i lontani non vale la
  complicazione. Spegnere la propagazione di Avian (`propagate_before_physics`) non è sicuro: la fisica
  legge la `GlobalTransform` e annullerebbe i teletrasporti fatti in `Update`.
- **I nostri sistemi** pesano poco (circa il 5% in tutto, in parallelo). Tre correzioni senza effetti
  visibili restano, ma il guadagno non è misurabile: i raggi dell'occlusione delle targhette solo per
  chi può averne una (`occlusione-vicina`), la pioggia ferma col sereno (`precip-ferma`), le animazioni
  ferme per i personaggi nascosti (`animazioni-nascoste`).
- **Sulla Intel integrata** (preset Integrata, 1280×720, `WGPU_ADAPTER_NAME=Intel`): 44–55 FPS in
  paese, campagna e forno. La diagnosi è piatta (ombre del sole +10–13%, il resto sotto il 5%) e la
  scala al 50% non aiuta: il limite è la geometria da disegnare. Il primo indiziato sono gli interni
  degli edifici, fusi nella stessa mesh dell'esterno e quindi disegnati anche da fuori.

## Terzo giro: la Intel integrata (2026-12-02)

L'ipotesi del secondo giro (geometria, a partire dagli interni) era sbagliata. Le prove:

- **Interni**: mobili e scale sono circa 500 triangoli per casa contro i 1.000 dell'esterno. Ora stanno
  in mesh a parte (`Building::inner`, `graphics::InnerMesh`), nascoste oltre 30 m dal centro
  dell'edificio (`hide_far_interiors`, `PLANET_ONE_RAGGIO_INTERNI`, interruttore `interni-lontani`):
  non costa niente e non si vede, ma il guadagno da solo non si misura.
- **Personaggi**: in piazza sono 674.000 dei triangoli contati (`PLANET_ONE_CONTA_MESH=1`; le mesh
  solo GPU non si contano). Ma nasconderli tutti, o togliere loro l'ombra
  (`PLANET_ONE_PERSONAGGI=nascosti|senza-ombra`, solo per le misure), sulla Intel non cambia gli FPS
  oltre il rumore.
- **La traccia** sulla Intel ha dato la risposta: il thread del render passa metà del tempo ad
  aspettare che la scheda accetti i fotogrammi (`submit_pending_command_buffers`), e ogni fotogramma
  ripassava `light_probe::generate`. Con `GeneratedEnvironmentMapLight` Bevy **rifiltra la cubemap del
  cielo (512 px per faccia) a ogni fotogramma**, con riduzioni e passate di calcolo: un costo fisso,
  uguale a ogni risoluzione, proprio quello che si vedeva.

**Decisione.** Il nostro cielo non cambia mai, cambia solo la luminosità (`EnvironmentMapLight::intensity`,
`daynight::update_sky`). `sky::freeze_sky_light` toglie la versione «generata» 4 secondi dopo che le
mappe filtrate esistono (il tempo di compilare le pipeline di calcolo): le mappe restano sulla camera e
non si rifanno più. Interruttore `cielo-fermo`. Le foto della piazza di giorno e al tramonto, con e
senza, sono uguali.

| vista | Intel prima | Intel dopo | | RTX prima | RTX dopo | |
|---|---|---|---|---|---|---|
| campagna, giorno | 53,5 | 67 | +25% | 154 | 165 | +7% |
| forno, dentro | 49,5 | 60 | +21% | 128 | 141 | +10% |
| paese, giorno | 53,5 | 70,5 | +32% | 152,5 | 151,5 | −1% |
| paese, sera | 50,5 | 83,5 | +65% | 142 | 168 | +18% |
| porto, sera | 59 | 93 | +58% | 134,5 | 148 | +10% |

Intel: preset Integrata, 1280×720, quattro corse per parte; RTX: preset Medio, 1920×1080, due corse.
Se un giorno il cielo cambiasse (nuvole vere, un cielo per regione), bisognerà rimettere la versione
generata per qualche fotogramma dopo ogni cambio.

## Quarto giro: le ombre del sole nell'Integrata (2026-12-02)

La RTX del container ha smesso di nuovo di rispondere («Failed to initialize NVML»): le misure di
questo giro sono tutte sulla Intel, col preset Integrata a 1280×720 e corse alternate.

| vista | senza ombre del sole, rispetto alle ombre minime |
|---|---|
| campagna, giorno | +71% |
| forno, dentro | +40% |
| paese, giorno | +27% |
| paese, sera | +12% |
| porto, sera | +26% |

Ombre più leggere delle minime (mappa 512 a 40 m, 1024 a 25 m, 512 a 25 m, quattro corse per parte)
non danno un guadagno sicuro: da una corsa all'altra la stessa vista cambia fino al 25%, e solo in
campagna la mappa piccola guadagna ogni volta (+20–33%).

**Decisione (dell'autore).** Il preset Integrata non ha più le ombre del sole (`Shadows::Off`). Chi
vuole le ombre le rimette dal menu Esc → Grafica; chi ha già salvato le sue impostazioni le tiene. Le
ombre del sole nel Medio sulla RTX restano da misurare quando la scheda torna.

## Quinto giro: di nuovo sulla RTX (2026-12-03)

Tornata la RTX 3080 Ti, il terzo e il quarto giro sono stati rimisurati con la v0.0.94.0
(`scripts/misura_fps.sh`, `prove/fps-fase5.txt`, preset Medio, 1920×1080, quattro corse alternate per
prova). Rispetto al secondo giro tutte le viste guadagnano il 10–15% (campagna 170, forno 143, paese
di giorno 173, paese di sera 159, porto di sera 150 FPS).

| vista | interni lontani nascosti | senza ombre del sole | 2 cascate, 2048, 100 m | 3, 2048, 60 m | 3, 1024, 100 m |
|---|---|---|---|---|---|
| campagna, giorno | +3% | +3% | +7% | −5% | −5% |
| forno, dentro | +1% | +6% | +7% | +6% | +2% |
| paese, giorno | +2% | +27% | −3% | +1% | −4% |
| paese, sera | +1% | +18% | −2% | +4% | +9% |
| porto, sera | −4% | +11% | −5% | −5% | −3% |

La `diagnosi` in piazza (alle 11 e alle 21, due prove) dà: ombre del sole +10–13% di giorno e +7–11%
di sera (erano il 20–43% prima della Fase 5); **luci puntiformi −3% / +2%, cioè niente** (erano il
12–16% di giorno: le luci spente nascoste e una sola ombra di luce puntiforme hanno già tolto quel costo).

**Decisione.** Sulla RTX il Medio resta com'è:
- le ombre del sole costano ancora qualcosa, ma a 170 FPS;
- le cascate più corte o più piccole non danno un guadagno che superi il rumore delle corse (±5–9%);
- spegnere le ombre del sole del tutto cambierebbe l'aspetto per un guadagno che su questa scheda non
  serve;
- nascondere gli interni lontani, pensato per la Intel, sulla RTX è neutro e resta.

Le due voci aperte delle note della Fase 5, ombre del sole nel paese e luci puntiformi, sono chiuse
per la RTX.

## Da provare

- Il PC Windows dell'autore e le schede integrate: le percentuali cambiano con la macchina.
