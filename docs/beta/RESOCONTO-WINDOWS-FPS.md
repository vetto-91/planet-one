# Resoconto della prova su Windows: FPS nel tempo

Prove del 28 novembre 2026 sul PC Windows, con la v0.0.71.0 (zip della release), secondo
[PROVA-WINDOWS-FPS.md](PROVA-WINDOWS-FPS.md). L'autore non poteva giocare: le partite le ha fatte il
pilota automatico, con una cartella dati separata, così salvataggi e impostazioni dell'autore non
sono stati toccati. Le ore sono locali; nel log e nei nomi delle segnalazioni sono UTC (un'ora prima,
vedi «Altre cose notate»).

**In breve.** Il calo di FPS viene da un difetto di Bevy 0.20.1: le **viste d'ombra** delle luci
puntiformi che escono dall'inquadratura restano nel mondo del render e vengono ripassate a ogni
fotogramma. A 2560×1440 le viste sono salite da 6 a 54, i tick del render da 849 a 2 860 per
fotogramma e il tempo di un fotogramma nello stesso punto da 6,0 a 12,7 ms (da 165 a 79 FPS medi).
Il viaggio al continente le azzera, perché rifà la scena: per questo dopo il ritorno gli FPS
salivano. La correzione (`graphics::drop_stale_light_views`) toglie quelle viste; nella stessa prova
breve le viste di giorno tornano a 6 e i tick del render scendono di circa la metà, e nella prova lunga
a 2K con lo stesso copione gli FPS di giorno sulla spiaggia restano piani a 238 di media (erano 112)
per tutti i 36 giri. Le entità in più
dopo il viaggio **non crescono** a ogni viaggio e non sono la causa.

## La macchina e le impostazioni

- Scheda video NVIDIA GeForce RTX 3080 Ti (Vulkan, driver 621.40); CPU Intel Core Ultra 9 285K,
  24 core. C'è anche la scheda integrata Intel, ma il gioco usa la RTX.
- Preset Medio (`PLANET_ONE_GFX=medio`): ombre del sole medie, lampioni senza ombra, ombre di stufe,
  lumi e lanterne accese (al massimo 3 luci puntiformi con ombra insieme). VSync spento e nessun
  limite di FPS (`settings.txt` della cartella di prova), IA spenta, giocatore invulnerabile.

Dalla scheda di `prestazioni.txt` della prova a 2K, copiata così com'è:

```
Grafica: GfxOptions { shadows: Medium, lamp_shadows: false, interior_lights: true, ssao: true, bloom: true, antialias: true, particles: 50, far_anim_cull: true, waves: true, vegetation: 70, small_shadows: true, grass_distance: 0, reduced_textures: false, render_scale: 100 }
Partita: 74 minuti dall'avvio; attese 36, viaggi 4, mappa aperta 0, grafica cambiata 101, segnalazioni F12 0
```

## Le prove

| prova | risoluzione | durata | cosa |
|---|---|---|---|
| 1 | 1280×720 in finestra | 28 min | 30 giri alle 11, viaggio e ritorno; la storia di `[PERF]` è andata persa (vedi «Limiti») |
| 2 | 2560×1440 a schermo intero | 74 min | 36 giri (spiaggia alle 11 e alle 21, paese, faro, laghetto, 72 ore saltate), 6 diagnosi, 4 viaggi; **un solo F12 alla fine**, così `prestazioni.txt` ha tutta la storia |
| 3a | 2560×1440 | 8 min | prova breve `copione-viste.txt`: paese di sera, poi spiaggia di giorno, sei volte; v0.0.71.0 |
| 3b | 2560×1440 | 8 min | la stessa, con la correzione |
| 4 | 2560×1440 a schermo intero | 74 min | il copione della prova 2, con la correzione |

## Prova 2: la storia di `[PERF]` a 2K

Una riga al minuto dalla segnalazione `2026-11-28_12-22-45`. «media» è `frame`/60, «ms» è medio/massimo
del fotogramma, «tick» è principale/render, «viste» è ultimo fotogramma/massimo del minuto. Ne riporto
una parte; le altre righe seguono lo stesso andamento.

| ora | ora di gioco | media FPS | ms | tick | viste | entità | luci con ombra accese |
|---|---|---|---|---|---|---|---|
| 12:10 | 11:55 | 168 | 6,0 | 1 015 / 0 | 6 / 12 | 12 807 | 0 |
| 12:11 | 12:55 | 197 | 5,1 | 993 / 849 | 24 / 24 | 12 808 | 0 |
| 12:13 | 22:45 | 130 | 7,7 | 1 037 / 1 573 | 36 / 36 | 12 807 | 3 |
| 12:14 | 11:47 | 111 | 9,0 | 1 060 / 2 150 | 42 / 42 | 12 808 | 0 |
| 12:24 | 11:27 | 97 | 10,3 | 1 083 / 2 252 | 42 / 42 | 12 808 | 0 |
| 12:43 | 11:27 | 102 | 9,9 | 1 075 / 2 051 | 42 / 42 | 12 809 | 0 |
| 13:04 | 11:48 | 103 | 9,7 | 1 071 / 2 152 | 42 / 42 | 12 807 | 0 |
| 13:10 | 12:10 | 79 | 12,7 | 1 123 / 2 860 | 54 / 54 | 12 810 | 3 |
| 13:13 | 15:10 | 91 | 10,9 | 1 093 / 2 770 | 54 / 54 | 12 755 | 0 |
| *viaggio 1 al continente* | | | | | | | |
| 13:15 | 12:10 (isola) | 276 | 3,6 | 976 / 517 | 6 / 6 | 14 217 | 0 |
| 13:19 | 14:50 | 282 | 3,5 | 967 / 515 | 6 / 6 | 14 215 | 0 |
| 13:22 | 11:49 | 240 | 4,2 | 977 / 536 | 6 / 6 | 14 215 | 0 |

Righe copiate così come sono, senza ora e senza la parte `risorse` (12:11, 13:10 e 13:15):

```
[PERF] fps 155 frame 11815 ms 5.1/14.0 tick 993/849 viste 24/24 entita 12808 ore 12:55 meteo Sereno, 9 °C regione Isola
[PERF] fps 78 frame 4728 ms 12.7/15.9 tick 1123/2860 viste 54/54 entita 12810 ore 12:10 meteo Sereno, 24 °C regione Isola
[PERF] fps 267 frame 16560 ms 3.6/294.2 tick 976/517 viste 6/6 entita 14217 ore 12:10 meteo Sereno, 24 °C regione Isola
```

Cosa si vede:

- **Le viste crescono a gradini di 6**, cioè un cubo d'ombra (sei facce) alla volta, anche di
  giorno, quando nessuna luce accesa fa ombra (12:14: 0 luci con ombra, 42 viste).
- **I tick del render crescono con le viste** (849 → 2 150 → 2 860), mentre i tick principali
  restano quasi fermi (993 → 1 123). Il tempo del fotogramma segue le viste.
- **Le entità, le mesh, i materiali e le luci restano fermi** per 70 minuti: per questo il problema
  non si vedeva nei contatori.
- **Il viaggio azzera tutto**: dopo il ritorno 6 viste, 517 tick del render, 3,5 ms.

Gli FPS dello stato del pilota, sulla spiaggia alle 11 col sereno, dicono lo stesso: 156 al primo
giro, 89–124 dal giro 3 al 36, **240–278 dopo il viaggio**.

### Scheda video e CPU

Registrate ogni 5 secondi con `nvidia-smi` e `typeperf` per tutta la prova 2: temperatura della GPU
al massimo 66 °C, frequenza grafica 2 000 MHz in media (piatta durante il gioco), carico GPU 59% in
media, consumo 244 W in media; CPU in tutto al 20% in media, core più carico al 73% in media e all'85%
al massimo. **Niente calore né taglio di frequenza**: non è la macchina.

### Diagnosi a 2K

La riga `tutto acceso` di ogni diagnosi copiata così com'è; dopo il trattino, riassunti da me, i
risparmi di ombre del sole e scala al 50%:

```
inizio, giorno:  [DIAGNOSI] tutto acceso: 6.0 ms (165 FPS)  — scala 50%: +30%, ombre del sole: +15%
inizio, sera:    [DIAGNOSI] tutto acceso: 7.3 ms (138 FPS)  — ombre del sole: +33%, scala 50%: -0%
metà, giorno:    [DIAGNOSI] tutto acceso: 8.9 ms (113 FPS)  — ombre del sole: +7%, scala 50%: -1%
fine, giorno:    [DIAGNOSI] tutto acceso: 9.0 ms (111 FPS)  — ombre del sole: +7%, scala 50%: -1%
fine, sera:      [DIAGNOSI] tutto acceso: 7.8 ms (129 FPS)  — ombre del sole: +30%, scala 50%: -1%
dopo 4 viaggi:   [DIAGNOSI] tutto acceso: 4.3 ms (235 FPS)  — ombre del sole: +16%, scala 50%: -3%
```

All'inizio la scala al 50% fa risparmiare il 30%: la scheda video conta. A metà e alla fine non fa
risparmiare niente e nessuna parte spenta spiega i 3 ms in più: il costo è nel lavoro del render
per vista, che nessuna delle prove della diagnosi spegne.

## La causa

Nel sorgente di Bevy 0.20.1 (`bevy_pbr/src/render/light.rs`):

1. Una luce puntiforme che fa ombra riceve sei viste (`PointAndSpotLightViewEntities`), create da
   `prepare_lights`.
2. Quando la luce esce dalla vista della camera (`ViewVisibility` falso), `extract_lights` le toglie
   `ExtractedPointLight` (riga 482).
3. `prepare_lights` guarda solo le luci con `ExtractedPointLight` (riga 1094), quindi non arriva mai
   al punto in cui toglie le viste di una luce che non fa più ombra (riga 1593).
4. Le viste restano finché la luce esiste. Le toglie solo l'osservatore che scatta quando la luce
   viene cancellata, cioè al reset della scena del viaggio.

Col preset Medio fanno ombra le tre luci più vicine fra stufe, lumi e lanterne. Girando per il paese
ne cambiano tante, e ognuna che esce dall'inquadratura mentre fa ombra lascia sei viste. Il 27
novembre, col preset Alta (quattro luci con ombra, anche i lampioni) e giocando a piedi, le viste
salivano più in fretta (da 19 a 49 in 5 minuti) e gli FPS crollavano di più.

## La correzione

`src/graphics.rs`, sistema `drop_stale_light_views` nel mondo del render, in
`RenderSystems::CreateViews` prima di `prepare_lights`: per ogni luce che ha viste d'ombra ma non è
più estratta, o non fa più ombra, le toglie. Se la luce torna a fare ombra, `prepare_lights` le
ricrea come la prima volta.

È lo stesso genere di aggiramento di `keep_shadow_lights_extracted`, poco sopra nello stesso file,
per un altro difetto di `extract_lights`. Si potrà togliere quando Bevy lo correggerà.

### Prova 3: prima e dopo, stesso copione

`copione-viste.txt`: paese di sera (porta nord, chiesa, Marta, faro o laghetto), poi un minuto sulla
spiaggia alle 11, sei volte. A 2560×1440, preset Medio.

| minuto | 3a, v0.0.71.0: viste / tick render / media FPS | 3b, con la correzione: viste / tick render / media FPS |
|---|---|---|
| 1 | 18 / 0 / 147 | 6 / 0 / 157 |
| 2 | 30 / 1 471 / 131 | 6 / 814 / 149 |
| 3 | 24 / 1 631 / 132 (sera) | 12 / 634 / 159 (sera, 1 luce con ombra) |
| 4 | 18 / 1 165 / 146 | 6 / 617 / 164 |
| 5 | 30 / 1 632 / 122 | 6 / 812 / 146 |
| 6 | 18 / 1 532 / 128 | 6 / 673 / 164 |
| 7 | 30 / 1 145 / 145 (sera, 2 luci con ombra) | 24 / 579 / 160 (sera, 3 luci con ombra) |
| 8 | 30 / 1 761 / 112 | 6 / 812 / 146 |

Riassunto del pilota: FPS medio 133 senza correzione, 156 con la correzione; 1% peggiore 88 contro
107. Con la correzione le viste in più ci sono solo quando una luce fa davvero ombra (minuti 3 e 7)
e poi tornano a 6.

### Prova 4: la prova lunga a 2K con la correzione

Lo stesso `copione-2k.txt` della prova 2, con la correzione (segnalazione `2026-11-28_16-07-21`).
FPS dello stato del pilota sulla spiaggia, giri 3–36 (34 misure per riga):

| | senza correzione (prova 2) | con la correzione (prova 4) |
|---|---|---|
| alle 11, sereno | media **112** (89–126) | media **238** (219–249) |
| alle 21, sereno | media **130** (111–143) | media **189** (178–204) |
| riassunto del pilota | FPS medio 127, 1% peggiore 75 | FPS medio 223, 1% peggiore 112 |

Con la correzione gli FPS di giorno sono **piani dal giro 2 al 36** e uguali a quelli che prima si
vedevano solo dopo il viaggio (240–280). Le viste restano 6 di giorno e 12–24 di sera, cioè la
camera più una, due o tre luci che fanno davvero ombra; i tick del render stanno fra 513 e 916 (nella
prova 2 arrivavano a 2 860). La riga `tutto acceso` delle sei diagnosi, nello stesso ordine della
prova 2:

```
[DIAGNOSI] tutto acceso: 6.2 ms (162 FPS)
[DIAGNOSI] tutto acceso: 5.2 ms (194 FPS)
[DIAGNOSI] tutto acceso: 4.2 ms (241 FPS)
[DIAGNOSI] tutto acceso: 4.2 ms (240 FPS)
[DIAGNOSI] tutto acceso: 5.4 ms (186 FPS)
[DIAGNOSI] tutto acceso: 4.2 ms (240 FPS)
```

Senza correzione erano 6,0, 7,3, 8,9, 9,0, 7,8 e 4,3 ms: a metà e alla fine il fotogramma costa ora
4,2 ms invece di 9. Nessun panic e nessun errore nel log. Fra le 15:16 e le 16:17 ora locale il log
non ha righe: il gioco è rimasto fermo un'ora (il contatore della partita dice 74 minuti come nella
prova 2), probabilmente il PC sospeso; le misure prima e dopo la pausa sono uguali. In questa prova
GPU e CPU non le ho registrate.

## Il viaggio e le entità

Quattro andate e ritorni con Gaspare nella prova 2 (due non sono partiti: il pilota non ha trovato la
scelta «Portami», vedi sotto). Nello stesso punto della spiaggia:

| | entità | mesh | oggetti visibili | materiali |
|---|---|---|---|---|
| prima dei viaggi | 12 756 | 1 135 | 5 487 | 236 |
| dopo il viaggio 1 | 12 755 | 1 135 | 5 487 | 236 (non è partito) |
| dopo il viaggio 2 | 14 216 | 1 997 | 6 475 | 236 |
| dopo il viaggio 3 | 14 215 | 1 997 | 6 475 | 236 (non è partito) |
| dopo il viaggio 4 | 14 217 | 1 997 | 6 475 | 236 |

Dopo il primo ritorno ci sono circa 1 460 entità e 862 mesh in più, ma **non crescono più** al viaggio
successivo. Le mesh sono asset (restano caricate finché qualcuno le tiene), le entità sono un
cambio di forma dell'isola rifatta, non un accumulo. Non pesano sugli FPS: dopo il ritorno il gioco
va più veloce, per via delle viste azzerate. Resta da capire quali siano (vedi sotto).

## Ipotesi

| ipotesi | esito | dato |
|---|---|---|
| Viste d'ombra che si accumulano nel render | **confermata e corretta** | viste 6 → 54, tick render 849 → 2 860, ms 6,0 → 12,7 (prova 2); con la correzione viste a 6 di giorno e FPS piani per 36 giri (prove 3b e 4) |
| Il calo viene dal tempo di gioco (stagioni, date, attese) | **esclusa** | prova 1: 29 salti di 72 ore senza tendenza; prova 2: piano dal giro 3 al 36 |
| Cresce qualcosa che si conta (entità, mesh, materiali, luci, animazioni) | **esclusa** | prova 2: entità 12 755–12 811, mesh 1 135 per 70 minuti |
| Calore o taglio di frequenza della scheda video | **esclusa** | massimo 66 °C, frequenza piatta a 2 000 MHz |
| Il viaggio lascia entità che si accumulano | **esclusa** | dopo il primo ritorno restano ferme a circa 14 216 per tre viaggi |

## Limiti

1. **Muoversi per teletrasporto**: il pilota si sposta quasi sempre con `tp`; giocando a piedi le
   luci che entrano ed escono dall'inquadratura sono di più, quindi senza correzione le viste
   salirebbero ancora prima.
2. **Una prova lunga per versione**: prova 2 e prova 4, sullo stesso PC e con lo stesso copione.
3. **Preset Alta non provato**: con `lamp_shadows` acceso le luci con ombra sono di più; la
   correzione vale allo stesso modo, ma non l'ho misurata.
4. **Prova 1 senza storia**: solo il primo F12 di una partita scrive `prestazioni.txt` e `log.txt`;
   gli F12 seguenti senza nota sono «inquadrature» e non li riscrivono (`src/bugreport.rs`,
   `report_bug`). Per questo nella prova 2 c'è un solo F12, alla fine.

## Altre cose notate

- **Ore del log in UTC su Windows**: `src/localtime.rs` usa `localtime_r` solo su Linux e macOS;
  altrove log e nomi delle segnalazioni sono in UTC.
- **Gaspare e «Portami»**: in due viaggi su quattro `scegli Portami` non ha trovato la scelta e il
  viaggio non è partito. Non l'ho approfondito; potrebbe essere il dialogo ancora aperto dal giro
  prima.
- **«vai» bloccato**: nella corsa alla chiesa il pilota si blocca a volte a circa 4–6 m dalla meta
  (`vai (-6.1, 12.0)`), in tutte e due le versioni.
- **Privacy**: nei file delle segnalazioni (`log.txt`, `prestazioni.txt`, `stato.json`, `nota.txt`)
  non ho trovato nome utente, percorsi personali o nome del computer: il filtro di `src/privacy.rs`
  ha funzionato. Il nome del computer compare solo nel `cpu.csv` di `typeperf`, scritto da me e non
  riportato qui.

## Cosa resta da capire

1. **Preset Alta e gioco a piedi**: rifare una sera col preset Alta, giocando a mano, per vedere
   che le viste restino basse anche con i lampioni che fanno ombra.
2. **Le entità e le mesh in più dopo il primo viaggio**: quali sono. Non crescono, ma è meglio sapere
   se è roba del continente rimasta in memoria.
3. **Segnalare a Bevy** il difetto delle viste che restano, con la riga di `prepare_lights`, così la
   correzione si potrà togliere quando sarà sistemato.
4. **Segnalazioni**: valutare se gli F12 successivi debbano aggiornare `prestazioni.txt`.

## File delle prove (sul PC Windows, non nel repository)

- `D:\PlanetOne-prova\copione-windows.txt`, `copione-2k.txt`, `copione-viste.txt`: i copioni.
- `D:\PlanetOne-prova\pilota\`, `pilota-2k\`, `pilota-viste-base\`, `pilota-viste-fix\`, `pilota-2k-fix\`: `RAPPORTO.txt`
  e `stato-*.json`.
- `D:\PlanetOne-prova\dati*\data\segnalazioni\`: le segnalazioni con `prestazioni.txt`.
- `D:\PlanetOne-prova\misure\gpu*.csv`, `cpu*.csv`: GPU e CPU ogni 5 secondi.
