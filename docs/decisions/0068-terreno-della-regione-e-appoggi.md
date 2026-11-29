# ADR-0068: Il terreno appartiene a una regione, e il controllo degli appoggi

- Stato: accettato
- Data: 2026-11-29
- Versione: non ancora rilasciata

## Contesto

L'autore ha caricato dal menu un salvataggio fatto sul continente: il muro di Fontebruma era sospeso.
Poi, con una partita nuova senza uscire dal gioco, sull'isola era in aria tutto. A gioco appena aperto
invece tutto era a posto.

Gli oggetti non hanno la quota salvata: la prendono dal campo delle altezze, `TerrainField`, quando
nascono. I modi sono tre: `props::SnapToGround`, le mura in `village::sync_village`, le piante in
`nature::sync_nature`/`stream_nature`.

Al cambio di regione `scene::reset_scene` cambia subito la regione, e quindi misura e passo della
griglia, ma il campo dell'altra regione restava finché `terrain::update_terrain` non metteva il nuovo.
In quel momento mura, piante e piazzamenti si appoggiavano sulle quote sbagliate, lette con
coordinate riscalate. Il copione `prove/appoggi-cambio-regione.txt`, senza la correzione, trova il muro
di Fontebruma 9,6 m sopra il terreno e un orto sepolto di 11,5 m.

## Decisioni

- **Il campo vecchio va tolto**: al cambio di regione `reset_scene` toglie `TerrainField`. Chi
  appoggia oggetti aspetta il campo nuovo, come al primo avvio.
- **Il campo sa di quale regione è**: `TerrainField::is_current`. `snap_to_ground`,
  `sync_world_props`, `sync_village`, `sync_nature` e `stream_nature` non usano un campo di un'altra
  regione. È una rete di sicurezza se in futuro un percorso dimenticasse di toglierlo.
- **Controllo degli appoggi** (`props::audit`). Ogni oggetto appoggiato ricorda come
  (`GroundCheck`: `Snap` con area e scarto, oppure `Points` con i punti d'appoggio) e cosa è
  (`GroundLabel`: tipo e id `P-nnnn`, «muro di …», «vegetazione x,z»). Il controllo rifà il conto
  col terreno di adesso e conta quanti oggetti sono sospesi (oltre 15 cm) o sepolti (oltre 50 cm),
  con i 20 casi peggiori. Si legge in due modi:
  - nello stato del pilota (`/appoggi`);
  - con `appoggi` nella shell, che scrive nel log le righe `[APPOGGI]`.

## Conseguenze

- Il copione `appoggi-cambio-regione` controlla isola, continente e ritorno: tutto deve risultare 0.
- Il controllo vede gli oggetti appoggiati su un terreno diverso da quello di adesso. Non vede un
  modello sbagliato di suo, per esempio un offset errato.
- Trovati con lo stesso copione e corretti nello stesso lavoro:
  - il crash tornando dal continente all'isola (`pose::build_rigs` inseriva i componenti su un
    personaggio già tolto: ora `try_insert`);
  - E davanti a un venditore attaccato al suo banco apriva la cassa invece del dialogo (ora vince
    sempre ciò che è nel mirino).
