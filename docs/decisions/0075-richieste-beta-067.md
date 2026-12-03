# ADR-0075: Le funzioni chieste nella beta 067

- Stato: accettato
- Data: 2026-12-03
- Versione: v0.0.95.0

## Contesto

Le segnalazioni F12 della beta 067 (18 e 19 novembre) contenevano, oltre ai bug corretti con l'ADR
0062, cinque richieste di funzioni nuove, rimaste nel backlog della ROADMAP:

- 2026-11-18_22-53-59: il pugno è sempre il sinistro; pugno sinistro col tasto sinistro, destro col
  destro, e la prima persona veloce sul tasto centrale;
- 2026-11-18_23-31-54 e 23-34-43: il faro più alto, con la luce più in alto, una porta e una scala
  dietro per raggiungere la «serra» della luce, un grande riflettore che gira su ingranaggi;
- 2026-11-19_22-12-47: sottoterra la mappa è tutta grigia; mappe dei sotterranei che si attivano
  entrando, con la possibilità di tornare alla mappa globale;
- 2026-11-19_22-37-08: isola e continente in un'unica mappa, con coordinate comuni (il continente a
  nord dell'isola, con del mare in mezzo);
- 2026-11-19_22-41-00: in F12 l'elenco per cancellare le segnalazioni sbagliate, e un tasto per
  annullare (questo c'era già dalla v0.0.71).

## Decisione

**I pugni.** Il modello ha un solo jab, col sinistro. Il destro è la sua copia speculare,
`Punch_Jab_R`, fatta da `scripts/mirror_clip.py`. Gli assi locali delle ossa sinistre e destre non
sono speculari, quindi non basta scambiare i canali. Per ogni fotogramma si prende la variazione
globale dell'osso gemello rispetto al suo riposo, la si riflette sul piano di mezzo e la si applica
al riposo dell'osso; poi si torna alle rotazioni locali. Specchiando due volte si ritrova
l'originale.
- A mani nude il tasto sinistro tira il jab sinistro e il destro il jab destro (`SwingTimer.1`); con
  un'arma il tasto destro non fa niente.
- La prima persona finché si tiene premuto passa al tasto centrale (`camera::mmb_raw`).

**Il faro.**
- Sette sezioni invece di cinque: la stanza di guardia è a 19,45 m, il fuoco a 23,6 m.
- La chiocciola deve partire dallo stesso angolo di prima, lontano dalla rampa del piano terra:
  `interiors::helix_plan` sceglie quanti gradini fare per partire dalla cella `first` e arrivare
  alla cella `last`. Fa giri interi in più, con gradini appena più bassi.
- Dalla balconata una scala di pietra sale lungo il retro fino al terrazzo sul tetto, con ringhiera
  e pianerottolo. Sul retro della stanza di guardia non c'è più la finestra.
- La cabina di vetro è più grande e ha una porta sul lato −X. Ogni vetro è un muro.
- Dentro, attorno al braciere, gira un riflettore concavo (`dish_mesh`, un paraboloide) su due
  bracci, fissato a una corona dentata. Tutto è figlio della testa del faro (`LighthouseHead`), che
  già girava col fascio. Il pignone (`LighthousePinion`) sta nel suo castello e gira al contrario,
  più svelto secondo il rapporto dei raggi.
- La prova di camminata `the_lighthouse_balcony_stair_reaches_the_lantern` va dalla balconata alla
  cabina.

**La mappa dei sotterranei.**
- Si è sottoterra quando il terreno, o il fondale, sta più di 2,5 m sopra la testa
  (`map::underground_camera`).
- Lì la mappa si apre con la camera ortografica 2,2 m sopra i piedi, sotto la volta, e si vedono i
  pavimenti e i muri delle gallerie.
- La superficie alla stessa quota (terreno, mare, schiuma, boschi a riquadri) si nasconde finché si
  guarda il sotterraneo (`map_hide_surface`).
- Tab passa alla mappa dell'isola col segnalino e ritorno.
- Non servono mappe disegnate a parte: come il resto della mappa, è la scena vera.

**La mappa comune.** Le coordinate dei dati non cambiano: ogni regione resta un mondo a sé,
caricato da solo (ADR 0033).
- Ogni regione ha un'origine nel mondo comune (`Region::origin`, `point_in`): il continente è a
  (0, −1000), con la costa sud a circa 400 m dalla punta nord dell'isola.
- In mappa le altre regioni compaiono al loro posto con un'immagine dall'alto, sopra un piano di
  mare. Le immagini le fotografa il gioco stesso con la sua mappa senza scritte
  (`scripts/make_region_maps.sh`, `mappavista … nuda` nel pilota) e si rifanno quando una regione
  cambia.
- Sulla mappa ci sono anche il nome della regione e i luoghi noti; la vista si sposta su tutte le
  regioni.
- Il viaggio veloce resta dentro la regione in cui si è: dall'altra parte si arriva con la
  traversata.
- La bussola continua a non indicare punti dell'altra regione (ADR 0062).

**L'elenco delle segnalazioni.**
- La casella di F12 elenca le segnalazioni salvate su questo PC, dalla più recente, con data, numero
  di foto e inizio della nota, e un «Cancella» che chiede conferma.
- Si cancellano solo le cartelle col nome delle segnalazioni dentro la loro cartella
  (`bugreport::delete_report`).
- Quella in corso non si cancella dall'elenco: per quella c'è «Annulla».
- Nella shell: `segnalazioni [cancella <n>|tutte]`.

## Conseguenze

- Rifacendo i personaggi con `build_characters.py` va rilanciato `mirror_clip.py`.
- Le immagini delle regioni vanno rifatte quando cambia un terreno o un paese.
- Il quadrato dell'immagine di un'altra regione si intravede appena sul mare: il mare fotografato
  vicino alle coste è un po' più chiaro.
- I copioni: `beta067-pugni`, `beta067-faro`, `beta067-mappa-sotterraneo`, `beta067-mappa-comune` e
  `f12` (con l'elenco).
