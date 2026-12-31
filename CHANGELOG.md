# Changelog — Planet One

Formato versione: `vMAJOR.MINOR.FEATURE.BUGFIX` (vedi [docs/VERSIONING.md](docs/VERSIONING.md)).

## In sviluppo

## v0.0.109.0 — Realismo foto-simile: GI solare rimbalzata, Parallax Occlusion Mapping 3D, vetro di Fresnel, ruscello cristallino e foreste 1024×1024 (2026-12-31)

Salto verso la resa foto-simile del mondo, dell'architettura, dell'acqua, della vegetazione e dei personaggi mantenendo **188–241 FPS** diurni (~**204 FPS medi** complessivi) a `1920×1080` sul preset **Alto** (`OneEngine v0.1.7`):
- **Illuminazione Globale Indiretta da Rimbalzo Solare (Sun-Bounce GI), calibrazione radiometrica diurna e prospettiva aerea di Rayleigh (`crates/one_engine/src/render/shaders.rs`, `crates/one_engine/src/render/engine.rs`, `src/daynight.rs`):**
  - **Sun-Bounce Radiosity (`OneEngine v0.1.7`):** di giorno il suolo assolato e le facciate opposte riflettono luce calda diffusa sotto portici, sottogronda, vicoli in ombra e sui volti dei personaggi, bilanciando l'azzurro freddo dello zenit (spenta di notte per preservare il buio naturale e la visione di Purkinje).
  - **Sole diurno e curva AgX fotografica:** irradianza solare serena portata a `15.200 lux` con curva d'auto-esposizione calibrata, restituendo a intonaci a calce, cortecce di betulla, sabbia e nubi la brillantezza di una vera giornata di sole senza bruciare le alte luci.
  - **Prospettiva aerea selettiva di Rayleigh:** estinzione atmosferica dipendente dalla lunghezza d'onda sulle colline, scogliere e foreste lontane, convergente all'orizzonte.
- **Parallax Occlusion Mapping (POM) metrico 3D con auto-ombra e vetro soffiato di Fresnel (`crates/one_engine/src/render/shaders.rs`, `examples/forge/pbr_gen.rs`):**
  - **Rilievo 3D POM + micro-ombre solari:** raymarching tangente a 4 passi calibrato in centimetri reali (`dpdx`) più auto-ombreggiatura direzionale lungo il raggio solare su murature in pietra, scogliere, massi, selciato, coppi, ardesia, tavolati e cortecce entro `14,5 m`.
  - **Vetro fisico a doppia faccia (`Mat::Glass`):** riflessione di Fresnel energeticamente conservativa con micro-ondulazione ottica da vetro soffiato storico, così le finestre riflettono cielo, tramonto e lanterne restando limpide frontalmente.
  - **Tende tessili anti-Moiré e bordi biomi fotografici:** tramatura fitta a `340` fili/tile su `Mat::Cloth` con micro-normale anti-Moiré per le bancarelle, e finestra di height-blending stretta tra zolle d'erba, ciottoli dei sentieri, selciato e sabbia (senza fili d'erba isolati sulla sabbia nuda).
- **Acqua sorgiva cristallina, increspature capillari `f32` a 32-bit e SSR con bisezione binaria (`crates/one_engine/src/render/shaders.rs`):**
  - **Ruscello trasparente:** assorbimento di Beer-Lambert limpido che mostra i ciottoli bagnati dell'alveo, caustiche solari fisiche proporzionali all'albedo del fondale e sponde sfumate senza scalini poligonali.
  - **Acqua a 32-bit + SSR continuo:** increspature capillari analitiche `f32` multi-direzionali (zero gradini di quantizzazione a 8-bit nei riflessi radenti del tramonto) e raffinamento per bisezione binaria a 3 passi nei riflessi SSR di moli, barche e rive.
- **Foreste botaniche `1024×1024`, biforcazioni tangenti C¹ e conifere a doppio verticillo (`src/trees.rs`, `src/pbr.rs`, `src/nature.rs`, `examples/forge/pbr_gen.rs`):**
  - **Latifoglie e cortecce `1024×1024`:** `oak_sprig_maps` portato a `1024×1024` con rametti legnosi ramificati e **25 foglie fini** (~9–13 cm) per quadrante su 21 nodi asimmetrici di chioma; `bark_detail_maps` portato a `1024×1024` con lenticelle sottili di betulla, cicatrici a rombo e colletto radicale bruno-muschioso; branche primarie innestate con continuità tangente C¹ nel fusto; arbusti a 3 corone stratificate.
  - **Abeti `FirTwig`:** doppio verticillo botanico di aghi fini cerosi sopra e ai lati dei germogli legnosi.
- **GTAO di contatto a 6 direzioni, ottica camera e micro-AO anatomico/sartoriale dei 28 personaggi (`crates/one_engine/src/render/post_shader.rs`, `examples/forge/characters_gen.rs`):**
  - **GTAO a 6 direzioni** (varianza ridotta di `2,25×`) con micro-occlusione di contatto più solida sotto stivali, ruote, botti e selciato + caduta ottica fisica della lente (`cos⁴ θ`) in HDR lineare prima di AgX.
  - **Pelle e abiti:** 3 zone cromatiche dermatologiche sul volto (fronte dorata, fascia malare vascolarizzata, mandibola), micro-AO anatomico (subnasale, mentolabiale, retro-auricolare) e pieghe/orli vissuti sui tessuti `1024×1024`.

## v0.0.108.0 — Erba notturna naturale senza fosforescenza, furtività sensoriale realistica e prati fitti 3D (2026-12-31)

Eliminazione completa della fosforescenza notturna dell'erba, riscrittura del sistema di furtività e percezione sensoriale dei PNG (cono visivo anatomico davanti/fianco/dietro, buio, ombre portate, postura, vicinanza e livello) e ulteriore salto nel realismo diurno e notturno del mondo (`OneEngine v0.1.6`):
- **Fine dell'erba fosforescente di notte e calibrazione fisica HDR (`crates/one_engine/src/render/shaders.rs`, `crates/one_engine/src/render/engine.rs`, `src/seasons.rs`, `src/magic.rs`, `src/equipment.rs`, `examples/forge/pbr_gen.rs`):**
  - **Ombre cubemap a 6 facce e coni SpotLight anche sull'erba 3D (`OneEngine v0.1.6`):** `GRASS_INSTANCED_WGSL` campiona ora sia le ombre direzionali CSM (anche al chiaro di luna) sia le ombre puntiformi cubemap `point_shadow_tex`, impedendo che le luci interne delle case o i lampioni dietro le mura illuminino l'erba attraverso i muri in pietra; l'illuminazione puntiforme usa ora l'angolo d'incidenza Lambertiano `/ π` con roll-off morbido ravvicinato così steli e terreno hanno la stessa luminanza.
  - **Riflettanza clorofilliana reale, soglia Bloom selettiva ed effetto di Purkinje:** calibrata l'albedo lineare del prato (`~10–22%` di riflettanza visibile reale), alzata la soglia del prefiltro Bloom da `1,15` a `1,85` (solo vere sorgenti emissive e riflessi speculari solari generano bagliore, mai l'erba o il suolo), ricalibrate `ORB_LUMENS` della Sfera di luce (`115.000 lm`) e `LANTERN_LUMENS` della lanterna (`82.000 lm`), abbassato il fondo ambientale notturno con visione scotopica/mesopica di Purkinje (toni argento-oliva naturali nel buio, caldi vicino alle fiamme) ed eliminato il riflesso plastico (`F0 = 0,014`) su cespugli e fronde.
- **Furtività diversificata e percezione sensoriale realistica dei PNG (`src/stealth.rs`, `src/stance.rs`, `src/combat.rs`, `src/hud.rs`):**
  - **Tre settori visivi anatomici (`ViewSector`):** visione foveale piena **davanti** (`0°..55°`), visione periferica a portata ridotta **di fianco** (`55°..105°`, molto sensibile al movimento rapido ma debole contro chi resta immobile nell'ombra) e angolo cieco visivo totale **dietro** (`> 105°`, dove contano solo udito e contatto ravvicinato).
  - **Buio, ombre portate, postura, vicinanza e progressione completa (`StealthProfile`):** buio notturno fino a `0,06`, raycast solare che riduce del `36%` la luce quando ci si ripara nell'ombra di edifici/mura/scogliere, caduta quadratica continua delle luci puntiformi con raycast d'occlusione dei muri, penalità faro con Sfera di luce/lanterna nel buio, copertura di nebbia e pioggia (che attutisce anche i passi), mimetismo da accovacciati/sdraiati nell'erba alta (`×0,60`), impennata percettiva a distanza intima, soglia di contatto fisico alle spalle ridotta da accovacciati/sdraiati (`0,68 m`) per colpi furtivi, progressione congiunta per **livello**, **grado continuo 1..100 di Furtività**, **talenti/reliquie**, **Agilità** e **peso dell'armatura**, e gemma cromatica d'ombra/luce sulla barra HUD.
- **Prati 3D 12× più fitti, cielo stellato con Via Lattea e tende tessili (`src/graphics.rs`, `src/terrain.rs`, `src/pbr.rs`, `crates/one_engine/src/render/shaders.rs`):** manto erboso portato a `262.144` steli raggruppati in cespi botanici entro `44 m` ed esteso anche a tutte le conche erbose asciutte dell'isola, cielo notturno multi-magnitudine con Via Lattea, rilievo lunare 3D con mari/crateri e *silver-lining* lunare sulle nubi volumetriche, e dominio tessile `ShadingDomain::Cloth` (micro-trama a 115× + sheen Charlie) su tutte le tende e i tendoni a **180–265 FPS** a 1080p Alto.

## v0.0.107.0 — Orizzonte marino continuo senza scalini, rocce grigie scolpite e realismo PBR/botanico (2026-12-31)

Eliminazione completa dello scalino e del Moiré vicino all'orizzonte marino, correzione delle rocce nere a favore di vera roccia calcarea/granitica grigia con geometria geologica scolpita e ulteriore incremento del realismo di prati, detriti di falda e micro-superfici (`OneEngine v0.1.5`):
- **Orizzonte marino continuo fino a 24 km senza scalini né bande (`crates/one_engine/src/render/shaders.rs`, `crates/one_engine/src/render/components.rs`, `crates/one_engine/src/render/engine.rs`, `src/terrain.rs`):**
  - **Validazione 3D SSR sopra il pelo dell'acqua e continuità Beer-Lambert oltre `400 m`:** `sample_water_reflection` ricostruisce la quota mondo del pixel colpito (`frame.inv_view_proj`) e accetta riflessi SSR solo da oggetti realmente sopra la superficie (`hit_y > world_pos.y + 0,06`), eliminando il falso riflesso del fondale sottomarino a `-31 m` che terminando a `RING_HALF = 400 m` creava uno scalino orizzontale; oltre l'anello del fondale (`bg_raw_d >= 0,9995`), profondità e rifrazione mantengono continuità abissale senza infiltrazioni del cielo.
  - **Anelli oceanici cuciti 16:1 fino a `±24.000 m` e piano `far` a `30.000 m`:** sostituiti i 4 quadrilateri esterni con una cucitura condivisa sui vertici da `4 m` (zero giunzioni a T) e anelli concentrici progressivi fino a `24 km`.
  - **Continuità C¹ cielo-mare, filtro di Nyquist per-pixel e nebbia Mie calibrata (`OneEngine v0.1.5`):** rimosso il salto di luminanza `× 0,82` a `up < 0,0` in `SKY_CLOUDS_WGSL`, filtrata ogni ottava di Gerstner sull'impronta reale in metri del pixel (`max(|dpdx|, |dpdy|)`) con conservazione LEADR della rugosità speculare (zero bande di Moiré in lontananza), premoltiplicata l'intensità alfa di `directional_light_color` nell'in-scattering della nebbia e unificata la convergenza Fresnel/foschia al colore Rayleigh/Mie dell'orizzonte di giorno, al tramonto e al chiaro di luna.
- **Rocce grigie naturali e affioramenti scolpiti (`crates/one_engine/src/render/shaders.rs`, `examples/forge/pbr_gen.rs`, `src/buildings.rs`, `src/nature.rs`, `src/places.rs`):**
  - **Correzione del bug `NaN` sulle scogliere e sui versanti ripidi:** in `evaluate_terrain_splat`, quando il peso della roccia `b_rock` raggiungeva `1,0`, la somma delle normali planari degli altri biomi si annullava e `normalize(vec3(0,0))` generava `NaN`, propagato da `mix(NaN, wn_rock, 1,0)` fino ad azzerare la luce a nero pieno (`#000000`). Base tangente e fusione triplanare UDN sono ora 100% immuni da `NaN`.
  - **Ricalibrazione PBR `1024×1024` di `Mat::Cliff` in calcare/granito grigio luminoso:** riflettanza sRGB calibrata alla vera roccia grigia chiara/media soleggiata (`0,50..0,78` sRGB, fessure in grigio ardesia morbido senza linee nere), piani di clivaggio 3D inclinati (`normal_strength = 10,4`), vene di quarzo/calcite e micro-cristalli di feldspato.
  - **Massi cubo-sfera e grotta scolpita in roccia viva:** `nature::rock` usa una cubo-sfera suddivisa a 6 facce con UV planari in scala metrica (`2,7 m`, zero stiramenti polari), 5 piani di frattura geologici e normali continue; cumulo esterno, contrafforti laterali, cupola e portale della grotta usano massi scolpiti ad alta risoluzione (`crag_boulder`, `crag_dome`), rampa inclinata continua innestata nella sabbia e colonne di `fill_cave_hill` ribassate sotto il manto erboso fuori dall'imbocco (collider fisici invariati).
- **Ulteriore spinta sul realismo generale (`crates/one_engine/src/render/shaders.rs`):** detrito di falda (`talus_scree`) con scaglie di roccia grigia che affiorano nell'erba ai piedi dei versanti, doppia ottava di micro-normali minerali fino a `18 m` con micro-scintillio cristallino di quarzo/calcite, varietà botanica nei prati 3D (steli verde oliva misti a festuca/avena dorata e radici ancorate all'humus) e merletto di schiuma marina organico a 3 direzioni non ortogonali a **230–293 FPS** a 1080p Alto.

## v0.0.106.0 — Battigia coerente senza allagamenti interni, rocce geologiche naturali, atterraggi per materiale e PNG unici (2026-12-31)

Eliminazione degli allagamenti marini nelle conche dell'entroterra, riunificazione del ritmo ondulatorio tra mare e battigia, nuovo materiale PBR geologico per versanti/massi/grotte, suoni di atterraggio dal salto specifici per tutti gli 8 materiali, espansione a 28 modelli 3D con identità visiva unica per ogni personaggio e ulteriore spinta sul realismo grafico (`OneEngine v0.1.4`):
- **Conche interne asciutte e ritmo ondulatorio coerente sulla battigia (`src/terrain.rs`, `crates/one_engine/src/render/shaders.rs`):**
  - **Nessun allagamento nelle depressioni interne:** `ocean_inland_swash_cells` propaga il margine sommerso della battigia partendo esclusivamente dal vero mare (`ocean[i] == true`) e risalendo solo il pendio sabbioso crescente, con filtro aggiuntivo per sotto-cella `1×1 m` che esclude ogni depressione non connessa al mare (`!ocean && h < SEA_LEVEL - 0,04`) e ogni imbocco/pozzo (`TerrainHole`), coperto dal test `sea_mesh_never_floods_inland_depressions_or_holes`.
  - **Onde e schiuma in sincronia sulla battigia (`OneEngine v0.1.4`):** rimossa la sinusoide separata di risacca e mantenuto vivo l'esatto treno Lagrangiano a 4 onde di Gerstner fin sopra la sabbia (`~38–42%` di ampiezza sulla linea d'acqua), trascinando anche il merletto di schiuma con lo spostamento orbitale per-pixel `pix_disp_xz` e la fase di cresta `pix_crest` così ogni onda sale e si ritira con lo stesso ritmo ondulatorio e senza spigoli.
- **Roccia viva geologica sui versanti, massi e grotte (`examples/forge/pbr_gen.rs`, `src/pbr.rs`, `src/terrain.rs`, `src/nature.rs`, `src/places.rs`, `src/spring.rs`, `src/act_one.rs`, `src/house.rs`):**
  - **15° set PBR `Mat::Cliff` (`cliff_diff.jpg`, `cliff_nor.jpg`, `cliff_arm.jpg` `1024×1024` + `half/` `512×512`):** banchi stratificati di calcare/gneiss, cenge fratturate, diaclasi tettoniche discontinue, venature di quarzo/calcite, cristalli minerali e licheni, privo di conci da costruzione o malta.
  - **Normal mapping triplanare UDN in `OneEngine`:** collegato `Mat::Cliff` con normali triplanari 3D a tutti i versanti ripidi e scogliere, oltre che a tutti i massi erratici, alle grotte (incluso il riempimento roccioso della collina `fill_cave_hill`), alle pietre della sorgente, ai sassi parlanti e agli affioramenti naturali.
- **Suono di atterraggio dal salto distinto per ogni materiale (`src/ambience.rs`, `src/nature.rs`, `src/world_props.rs`):**
  - Corretto l'anticipo a mezz'aria di `grounded_now` (`1,50 m`) attendendo il contatto fisico reale dei piedi col suolo (`ground_dist <= GROUND_SNAP_DISTANCE + 0,08`), marcati i collider lapidei con `StoneSurface` e sintetizzata la nuova banca a doppio appoggio `synth_land` (3 varianti per ciascuno degli 8 materiali `Grass`, `Crops`, `Dirt`, `Sand`, `Snow`, `Stone`, `Wood`, `Water`) modulata dal tempo di volo (`landing_sounds_are_distinct_for_every_material`).
- **Ogni personaggio unico in volto, corporatura, copricapo e vestiti (`examples/forge/characters_gen.rs`, `src/figure.rs`, `src/villagers.rs`, `src/island_life.rs`, `src/entities.rs`):**
  - **28 archetipi umanoidi `.gltf` scolpiti:** nuovi volti, barbe/baffi/trecce/calvizie senili e copricapi 3D (cappello contadino a tesa larga, berretta pieghettata da mercante, cuffia bianca in lino per fornaia e mugnaio, fazzoletto da capo per le anziane, berretto di lana marina per pescatori e guardiano del faro, fascia in cuoio per artigiani e predoni, ufficiale a capo scoperto in armatura).
  - **Variazione individuale per ogni singolo PNG e bandito:** mappatura per nome/posizione e personalizzazione deterministica di statura, corporatura, carnagione, colore dei capelli/barba, quadrante dell'iride e tinture storiche naturali degli abiti (`every_villager_model_exists_and_every_npc_is_unique`).
- **Ulteriore realismo PBR e botanico (`src/pbr.rs`, `crates/one_engine/src/render/shaders.rs`):** battigia a doppia fascia umida (velo speculare + fascia capillare), cortecce di betulla e quercia portate a `512×512` senza cuciture, patina muschiosa/umida alla base dei muri esterni, micro-ombreggiatura fisica d'apertura dalle cavità AO sotto il sole radente, controluce morbida sulla peluria epidermica (*peach-fuzz*) e fioritura spontanea multicolore nei prati.

## v0.0.105.0 — Anatomia umana continua e postura naturale, mare coerente senza spigoli e PBR fotografiche (2026-12-31)

Revisione profonda dell'anatomia facciale/corporea e della postura delle braccia di protagonisti e NPC, ricostruzione del mare 3D per eliminare gli spigoli sulla battigia e le divisioni in settori al largo, ulteriore salto fotografico delle texture PBR `1024×1024` e sincronizzazione con il repository autonomo `/home/agent/One-Engine` (`v0.1.3`):
- **Mare coerente fino all'orizzonte e battigia senza spigoli (`src/terrain.rs`, `crates/one_engine/src/render/shaders.rs`):**
  - **Quadtree marino isotropo a vertici condivisi senza giunzioni a T:** sostituita la vecchia griglia a strisce rettangolari `6×1 m` e settori esterni `12×12 m` con una mesh isotropa cucita a ventaglio (`1 m` sulla costa, `2 m` nella transizione intermedia, `4 m` in mare aperto fino a `half + 256 m` con azzeramento graduale sul perimetro d'orizzonte) ed estesa di ~7 m sotto il pendio sabbioso della spiaggia così le creste non espongono mai i bordi a gradini della griglia.
  - **Shoaling costiero e onde analitiche Lagrangiane per-pixel in `OneEngine` (`v0.1.3`):** smorzamento progressivo dell'ampiezza 3D dei vertici nell'acqua bassa (`shoal < 2,4 m`) in una dolce risacca, sfumatura alfa `edge_alpha` non più bloccata da `fresnel` agli angoli radenti, filtro anti-aliasing di Nyquist per singola lunghezza d'onda sui vertici e calcolo analitico **per-pixel** di tutte e 4 le onde di Gerstner alla coordinata Lagrangiana `base_xz`, con caustiche solari fini (~35 cm) e schiuma aerata luminosa in HDR.
- **Mesh continua `88×96` di volto e collo, anatomia umana e postura naturale delle braccia (`examples/forge/characters_gen.rs`):**
  - **Braccia staccate naturalmente dal corpo:** corretto il segno invertito della rotazione `rz` su `upperarm_l` e `upperarm_r` in tutte le 16 clip d'animazione (`Idle_Loop`, `Walk_Loop`, `Jog_Fwd_Loop`, `Sprint_Loop`, `Idle_Talking_Loop`, `Jump_*`, combattimento, `Interact`, `Death01`), ampliata l'articolazione gleno-omerale delle spalle (`ARM_PIVOT_X = ±0,200 m`) e sfiancato il panneggio delle vesti così le braccia scendono rilassate all'esterno senza mai toccare o compenetrare fianchi, gonne o grembiuli.
  - **Volto e collo scolpiti in un'unica superficie continua (`8.633` vertici):** eliminati i tubi separati di naso, palpebre e collo a favore di un unico busto anatomico saldato (cucitura UV dietro la nuca, cranio ovoide, sternocleidomastoidei, fossetta giugulare, mandibola morbida, zigomi, naso integrato con dorso/punta/solco alare/pinne/columella/narici incavate, vere aperture palpebrali a mandorla ripiegate sul bulbo oculare 3D, filtro labiale, arco di Cupido, labbra 3D e orecchie scolpite), abbinato a sezioni anatomiche del tronco, mani semi-pronate (~26°) con 5 dita progressivamente flesse e volumi completi di capelli, barbe ed elmo.
- **Ulteriore miglioramento fotografico delle texture PBR `1024×1024` (`examples/forge/pbr_gen.rs`, `src/pbr.rs`, `examples/forge/characters_gen.rs`):**
  - **Occlusione d'orizzonte multi-raggio (`1, 5, 14 px`) e qualità JPEG `97`** su tutti i 14 set del mondo, con micro-dettaglio minerale/organico arricchito (ciottoli usurati con inclusioni di quarzo e muschio nelle fughe, tavole di rovere piallate con pori vascolari e chiodi forgiati con alone tannico, muratura spaccata con licheni e malta granulosa, intonaco spatolato a calce, sabbia con micro-cristalli di mica, ardesia sfaldata a gradini laminari, corteccia a scaglie terrazzate) e sentieri di terra battuta portati a `1024×1024`.
  - **Texture `1024×1024` dei personaggi:** micro-rilievo dermatoglifico umano (solchi di Langer, pori follicolari e variazione cromofora per la pelle SSS), iridi multistrato con cripte del Fuchs e micro-capillari sclerali, filati ritorti a due capi e cuoio pieno fiore con pori.
- **Sincronizzazione con `One-Engine` (`scripts/sync_one_engine.sh`):** script di allineamento e verifica byte-per-byte tra `crates/one_engine` e il repository autonomo `/home/agent/One-Engine`.

## v0.0.104.0 — Protagonista donna principale, revisione anatomica/sartoriale NPC e texture PBR fotorealistiche (2026-12-30)

Introduzione della protagonista donna come personaggio principale predefinito (con scelta Donna/Uomo), profonda revisione anatomica, facciale e sartoriale di tutti i 12 modelli umanoidi e resa fotorealistica non più stilizzata delle 14 texture PBR del mondo:
- **Protagonista donna principale (`giocatrice`) e scelta Donna / Uomo:**
  - Nuovo modello 3D dedicato `assets/models/characters/giocatrice.gltf` (avventuriera con mezza treccia dinamica e ciocche sulle tempie, camicia interna di lino a scollo a V, giubba indaco-ardesia con spallaccio trapuntato, bandoliera diagonale in cuoio con fibbia forgiata, bracciali e stivali da viaggio) impostato come **protagonista principale predefinito** (`Sex::Female`).
  - Selettore **Donna / Uomo** sia nella schermata **Nuova partita** (`main_menu.rs`) sia nel pannello **Lo Specchio della Marea** (`awakening.rs`), con sostituzione immediata dal vivo del modello 3D e riaggancio dell'equipaggiamento (`figure::sync_player_model`), salvataggio `sesso = donna|uomo` retrocompatibile (`save.rs`), comando shell `risveglio sesso <donna|uomo>` con completamento TAB, campo `/personaggio/sesso` nel pilota automatico e timbro vocale femminile per le esclamazioni di danno e scottatura (`fire_sound.rs`).
- **Revisione anatomica, facciale e sartoriale dei 12 personaggi (`examples/forge/characters_gen.rs`):**
  - **Proporzioni umane e volti espressivi:** calibrata l'altezza cranio-collo (`HEAD_CENTER_Y = 1,612 m`, eliminando il collo allungato), ovale mandibolare naturale con morfologia facciale individuale per archetipo (`FaceProfile`), cavità orbitali a mandorla sulla linea mediana del capo con **palpebre 3D superiori/inferiori e rima ciliare**, barbe continue lungo mascella e mento, e atlante oculare sferico `1024×1024` a **4 colori d'iride** (`eye_iris.png`: verde-nocciola, ambra, azzurro-acciaio, castano) con sclera ben visibile.
  - **Abiti medievali multistrato distinti per ruolo (9 materiali PBR e texture `1024×1024`):** strato interno in lino/gambeson (`cloth_linen_mat`), strato esterno caratterizzante (`cloth_accent_mat`: mantello del Viandante con fermaglio, scapolare liturgico di Don Anselmo, cappuccio e sciarpa del ladro, grembiuli tessuti per fornaia e oste, grembiule intero e maniche rimboccate con avambracci scoperti per fabbro e artigiani, ampio scialle in lana per l'erborista) e separazione fisica tra vero cuoio pieno fiore (`leather_mat`, `leather_grain.png`) e vero acciaio/bronzo forgiato (`armor_metal_mat`: fibbie, fermagli, elmo a cappello d'arme, pettorale costolato, spallacci e scarselle della guardia).
- **Texture PBR `1024×1024` e facciate fotorealistiche (`examples/forge/pbr_gen.rs`, `src/buildings.rs`):**
  - **Eliminazione dell'effetto cartoon:** sostituiti i contorni neri spessi e le onde zebrate del legno (`planks`) con micro-biselli capillari, fibre longitudinali di rovere/castagno, pori vascolari e specchiature midollari; sampietrini smussati con inclinazione planare 3D per ogni pietra (`cobble`); muratura calcarea a corsi di altezza storica variabile con malta sabbiosa incassata (`stone`); intonaco a calce e sabbia fine di fiume privo di macchie scure ripetitive (`plaster`); micro-dettaglio ad alta frequenza su coppi, ardesia, paglia, lino, ferro battuto, terreno e fronde d'abete.
  - **Calibrazione PBR degli edifici (`src/buildings.rs`):** rimossi i moltiplicatori di vertice `1,7×–1,9×` che saturavano intonaci, tende e scuri oltre la conservazione energetica PBR, adottando pigmenti minerali storici naturali.

## v0.0.103.0 — Realismo PBR avanzato, interni asciutti, vani scale liberi e pulizia audio spaziale (2026-12-30)

Potenziamento del realismo fisico di `OneEngine` e degli asset 3D/PBR di `Planet One`, insieme alla correzione del sottofondo sonoro, della bagnatura negli interni e delle modanature nei vani scale:
- **Realismo PBR avanzato in `OneEngine` (`crates/one_engine/src/render/`):**
  - **Pioggia direzionale fisica e riparo sotto tettoie e portici:** valutazione anticipata della visibilità solare CSM per schermare portici, gronde, bancarelle e chiome fitte dalle pozzanghere a specchio; colature verticali d'acqua e umidità di rimbalzo alla base delle pareti esterne; cerchi concentrici delle gocce a doppio strato; eliminazione dei riflessi celesti sui sottogronda rivolti verso il basso e Horizon Specular Occlusion.
  - **Pelle, capelli, architettura e luci dinamiche multi-dominio:** doppio lobo speculare epidermico (`F0 = 0.028`), traslucenza controluce SSS e micro-porosità ravvicinata sulla pelle; doppia banda anisotropa Marschner/Kajiya-Kay sui capelli; variazione macro 3D anti-ripetizione e micro-grana minerale ravvicinata sull'architettura statica; tutti i 5 domini BRDF (`Skin`, `Cloth`, `Hair`, `Eye`, `Foliage`) attivi anche sulle luci puntiformi e spot dinamiche.
  - **GTAO a doppia scala con rimbalzo cromatico multi-bounce di Jimenez:** combinazione di micro-contatto ravvicinato e occlusione architettonica d'angolo con conservazione del calore cromatico di legno, pelle, terracotta e pietra, mantenendo **237 FPS medi (`211 FPS` 1% low)** a `1920×1080` sul preset **Alto**.
- **Modelli 3D e texture PBR rifiniti (`examples/forge/`):** mani umanoidi scolpite con palmo, 4 dita singole articolate e pollice a 2 falangi; labbra, sfumature vascolari e padiglione auricolare scavato sui volti; colletti e bordature sartoriali a contrasto, fibbie forgiate 3D, bracciali, corazza pettorale ed elmo con paranaso per le guardie; texture PBR personaggi portate a `512×512` (inclusi `skin_pore.png` e `skin_pore_nor.png`); narici scolpite e zoccoli fessi su mucche e pecore; rilievo normale e AO di cavità potenziati sui 14 set PBR `1024×1024`.
- **Interni 100% asciutti sotto la pioggia:** introdotti `StandardMaterial::weather_exposed` e il componente gerarchico `Sheltered` in `OneEngine`, con materiali interni separati (`PbrMaterials::get_indoor`) e mesh strutturali riparate (`Building::sheltered_parts`) per pavimenti, scale, soffitti, arredi, capanna del Viandante, grotte, Camera di Risonanza e personaggi al chiuso (`weather::update_character_shelter`).
- **Vani scale liberi in tutte le case multipiano:** convertiti lo zoccolo e le cornici marcapiano delle case intonacate in 4 fasce modanate solo sul perimetro esterno dei muri (`src/buildings.rs`), eliminando la lastra visiva che attraversava i vani scale al primo piano e aggiungendo il test geometrico `stairwells_are_visually_unobstructed_in_all_buildings`.
- **Pulizia dell'audio spaziale e di sottofondo:** coordinate relative all'ascoltatore coerenti con ogni `SpatialScale` in `OneEngine` (`crates/one_engine/src/audio.rs`); attenuazione quadratica con la distanza e schermatura dei muri per la sorgente montana (`12 m`, silenziosa nel resto dell'isola), per i focolari/falò (`7,5–9 m`) e per gli eventi sonori; brusio del mercato confinato alla sola piazza (`22 m`, muto negli interni) e vento attivo solo in quota o con vento teso.

## v0.0.102.0 — Licenza GPLv3, tutela non commerciale della storia/asset e asset 100% originali (2026-12-30)

Passaggio del codice sorgente del gioco e di `OneEngine` a **GNU GPLv3 (`GPL-3.0-or-later`)**, introduzione della licenza dedicata per uso personale e non commerciale della storia e degli asset, e ricreazione integrale da zero di tutti gli asset 3D, animazioni, materiali PBR e insegne senza dipendenze da pacchetti esterni di terze parti:
- **Codice sorgente sotto GNU GPLv3 (`LICENSE`):** applicata la licenza copyleft `GPL-3.0-or-later` sia a **Planet One** sia al motore 3D autonomo **`OneEngine`** (`crates/one_engine` e `crates/one_engine/macros`), verificando che `OneEngine` contenga esclusivamente codice originale scritto da zero per il progetto.
- **Tutela di storia, marchio e asset (`LICENSE-ASSETS.md`):** definita la licenza per uso personale, studio e modding gratuito non commerciale di trama, missioni, dialoghi, personaggi, marchio «Planet One» e asset in `assets/`, vietandone la vendita o ridistribuzione commerciale da parte di terzi; aggiornati `CREDITS.md`, `README.md`, `scripts/package_linux.sh` e `.github/workflows/release.yml`.
- **Generatore procedurale deterministico di tutti gli asset (`examples/forge_assets.rs`):** rimossi integralmente tutti i pacchetti esterni di terze parti (modelli/animazioni/alberi Quaternius, texture PBR Poly Haven e cartelli renderizzati col font DejaVu) e ricreati da zero con codice originale Rust:
  - **11 personaggi umanoidi 3D scolpiti e skinnati** (`assets/models/characters/*.gltf` + texture di dettaglio) compatibili con i domini PBR di `OneEngine` (`Skin` SSS, `Cloth` Charlie sheen, `Hair` anisotropo, `Eye` clearcoat), Foot-IK a 2 ossa, armi impugnate e vista in prima persona, più **16 clip d'animazione scheletrica** (`animations.gltf`) calibrate alle velocità reali del passo senza scivolamento.
  - **Erbivori 3D animati** (`assets/models/animals/cow.glb` e `sheep.glb`) con scheletro quadrupede e tutte le 6 clip (`Death`, `Idle`, `Jump`, `Run`, `Walk`, `WalkSlow`), più latifoglie 100% procedurali con cortecce albedo/normal/ARM generate in `src/pbr.rs`.
  - **14 set di materiali PBR `1024×1024` senza cuciture + copie `half/` `512×512`** (`assets/textures/pbr/`), **24 cartelli del mondo** (`assets/textures/cartelli/*.png`) e `serranda.png` disegnati con un renderer tipografico vettoriale originale senza font esterni, e nuove **mappe zenitali delle regioni** (`assets/textures/mappa/isola.jpg`, `nord.jpg`).
- **Stabilità animazioni e Foot-IK:** allineamento d'emisfero quaternione in `OneEngine` (`evaluate_animations`) e normalizzazione sicura dell'arco di pendenza in `FootIkRig`.

## v0.0.101.0 — Motore 3D proprietario OneEngine e grafica fotorealistica HDR (2026-12-30)

Costruzione da zero del motore 3D proprietario **`OneEngine`** in Rust (`crates/one_engine`, estraibile come repository autonomo su [One-Engine](https://github.com/vetto-91/One-Engine)), migrazione completa del gioco con rimozione totale di `bevy`, `avian3d` e `bevy_egui`, revisione fotorealistica PBR HDR e forte incremento del frame rate (ADR 0081), senza alcuna modifica a trama, quest, dialoghi, meccaniche, IA locale o salvataggi:
- **Motore 3D `OneEngine` da zero:** ECS sparse-set cache-friendly con allocatore atomico lock-free e puntatori diretti alle colonne pre-risolti per sistema, ciclo `FixedUpdate` a 64 Hz con interpolazione visiva, fisica 3D `parry3d` con `MoveAndSlide` e `SharedSpatialBvh` statica/dinamica `O(1)`, animazioni `.gltf`/`.glb` con cross-fade scheletrico e **Foot-IK analitico a 2 ossa** su scale e pendii, audio spaziale 3D `rodio`, UI `egui` e supporto runtime per shader `.wgsl` esterni (`WgslShader`).
- **Renderer Forward+ HDR `wgpu 30` (Vulkan / DX12 / Metal):** hardware instancing automatico in un singolo upload per fotogramma, 4 cascate d'ombra solari CSM stabilizzate `4096×4096` (PCF 12-tap Vogel + contact shadows) e atlante `2048×2048` per fino a 10 luci puntiformi con **cubemap prospettiche a 6 facce `90°`** prive di distorsioni.
- **Mondo naturale, architettura 3D e personaggi PBR:** terreno continuo height-blended a 5 biomi con rocce triplanari, fino a `131.072` fili d'erba e fiori 3D curvi istanziati su GPU con vento FBM e calpestamento, alberi botanici multi-ordine (conifere e latifoglie con atlanti fogliari `512×512`), architettura scolpita (coppi 3D estrusi, conci, infissi), acqua 3D Gerstner con SSR/rifrazione/Beer-Lambert/caustiche e domini PBR dedicati (`Skin` SSS, `Cloth` Charlie sheen, `Hair` anisotropo, `Eye` clearcoat).
- **Cielo volumetrico e post-processing cinematografico:** atmosfera Rayleigh/Mie, nubi cumulo volumetriche 3D raymarched con ombre sul paesaggio, raggi crepuscolari (God-Rays), GTAO, Dual-Kawase HDR Bloom a 5 mip, auto-esposizione morbida, tonemapping AgX, FXAA/SMAA e CAS.
- **Prestazioni a 1920×1080 (RTX 3080 Ti):** sul preset **Alto** raggiunge **212–326,5 FPS** (+56% / +142% rispetto al motore precedente), **226,5–336 FPS** sul preset **Medio** e **296–524 FPS** sul preset **Integrata**.

## v0.0.100.0 — Grafica realistica PBR e ottimizzazione preset Alto (2026-12-30)

Aggiornamento completo del comparto visivo e ottimizzazione per frame rate elevati sul preset Alto (ADR 0080), senza modifiche a trama, quest o meccaniche di gioco:
- **Cielo atmosferico, luci, ombre e post-processing:** cupola `SkyDome` con diffusione Rayleigh/Mie in tempo reale, alba/tramonto dorati, sole con corona, luna 3D con crateri e fasi, cielo stellato rotante con Via Lattea e nuvole dinamiche su GPU; ombre solari Gaussian 4096×4096, `ContactShadows`, occlusione ambientale GTAO, nitidezza adattiva `CAS` e nebbia con diffusione Mie.
- **Mare, battigia e corsi d'acqua:** onde analitiche multi-scala Gerstner + increspature capillari FBM senza griglia ripetuta, colore per profondità Beer-Lambert, riflessi di Fresnel, frangenti costieri animati con sabbia bagnata e ruscello con caustiche solari.
- **Materiali PBR procedurali, vegetazione e vento su GPU:** mappe normal/ARM mipmappate (anisotropico 16×, solo GPU) per sentieri con ciottoli, cortecce, chiome e manti di lana/pelo; bagnato dinamico sotto la pioggia; erba arcuata 3D, fiori a 5 petali e massi stratificati mossi dal vento nel vertex shader a costo CPU zero.
- **Architettura, oggetti, armi, animali, fuoco, fumo e animazioni:** tetti con sottogronda, mantovane e colmo, conci angolari in pietra, scuri falegnamati a Z, ferramenta delle porte, lampioni/torce/lanterne in ferro battuto, incudine su ceppo cerchiato, armi scolpite, galline e volatili anatomici; fumo volumetrico morbido (`SmokePalette` senza allocazioni a runtime), falò e forgia multistrato; transizioni d'animazione contestuali, piega in curva, ammortizzamento all'atterraggio, respiro e sguardo procedurale degli abitanti.
- **Prestazioni sul preset Alto (1080p):** +22–30% di FPS nelle scene serali e interne più pesanti grazie a fusione delle mesh statiche, LOD delle rocce lontane, taglio delle viste d'ombra ridondanti e filtro degli aggiornamenti per-frame.

## v0.0.99.1 — Atto I, la suite dei copioni (2026-12-05)

La suite dell'Atto I ora copre tutte le missioni, gli eventi, i segreti, l'orizzonte e le secondarie:
- **Nuovi copioni per i bivi delle secondarie**: Barnaba offeso dall'indovinello, Sereno che si
  tiene le monete antiche, la Campana d'Elettro tirata fuori col palo di metallo, la prima risposta
  di Milo; il terzo copione uccide il ladro sull'isola, chiede il carbone di Rocco prima della
  riconciliazione e usa il palo di metallo.
- **Teletrasporti sul terreno**: le quote della collina di Barnaba, della Lanterna Spezzata, dei
  funghi d'argento e della torre passano a terreno + 1,5 m; accanto a Ivo il tp usa una quota fissa,
  senza passare dalla rete di sicurezza del giocatore.
- **34 fotografie di riferimento** per missioni, eventi, segreti, orizzonte e secondarie, confrontate
  a 480x270 con soglia 0.12.
- Tutti i copioni dell'Atto I passano: 0 fallimenti, 0 panic, 0 errori.

## v0.0.99.0 — Atto I, i dodici eventi della piana (2026-12-04)

Atto I, i dodici eventi della Piana delle Brume (ADR 0079):
- **Dodici incontri** che capitano passando dal posto giusto all'ora e col meteo giusti: Martino
  smarrito nella nebbia, le voci sotto la tettoia quando piove, il cervo bianco all'alba, la barca
  alla deriva, la corda tesa sul sentiero, la quercia spaccata dal fulmine, il carretto del sale nel
  fango, i fuochi azzurri dell'Acquedotto, la contesa fra due esploratori, i funghi d'argento, il
  nascondiglio dei contrabbandieri sul Rio e la campana di Fontebruma nella nebbia.
- **Sette personaggi di passaggio**, con la voce, che ci sono solo nelle ore e col meteo del loro
  evento.
- La corda tesa torna ogni 5 giorni, il nascondiglio sul Rio ogni 4.
- I fuochi azzurri ridanno vigore, magia e vita; le voci dei passanti annotano luoghi sulla mappa.
- **Correzione:** lo script dei saluti degli abitanti si fermava sul catalogo dei modelli dell'IA e
  saltava i congedi.

## v0.0.98.0 — Atto I, le secondarie del primo giro (2026-12-04)

Atto I, le secondarie del primo giro (ADR 0078):
- **Sette missioni secondarie** sulla Piana delle Brume, in `assets/quests/atto1/secondarie.txt`:
  - **Il Diario nella Stazione Abbandonata:** la cassetta di Lauro, da Luce fino a Rosa sull'isola.
  - **Il Debito del Corriere in Rosso:** il bauletto di Renzo e Sereno alla foce del Rio, conteso a
    due cercatori del Velo Spezzato. Sereno ricorda la sorte di Renzo.
  - **La Corazza di Ferro Bruno:** ferro del lago, carbone delle carbonaie e il mantice di Corrado.
  - **Due Fuochi nella Stessa Cenere:** Rocco e Brenno si riparlano dopo tre anni, con la Campana
    d'Elettro tirata fuori dalla cenere.
  - **Il Canto Cieco e la Cera d'Oro:** il collirio di Mirta per Giona, le domande di Milo, le arnie
    difese di sera.
  - **Le Case sull'Acqua che Non Affonda:** i cunei sotto la palafitta, la cassa stagna e la Bussola
    Gemella dei genitori di Pietro, da portare a Beppe e Pietro.
  - **Il Cucchiaio di Barnaba e i Sassi che Parlano:** l'indovinello, il nido della gazza, le tre aste
    di rame e il fulmine sulla collina.
- **Ricompense nuove:** la Corazza di Ferro Bruno (35% di danno in meno, 7 kg), il mantello di
  giunchi (6 secondi di fiato in più sott'acqua), la mappa di Barnaba (segna con un «?» i luoghi
  della piana non ancora scoperti) e la Campana d'Elettro.
- **Nel mondo:** il bauletto, i mucchietti di ferro sulla riva, la cassa stagna sul fondale, il nido
  della gazza e i tre sassi parlanti di Barnaba con le aste di rame.
- 92 battute nuove con la voce.

## v0.0.97.0 — Atto I, i segreti di Fontebruma (2026-12-04)

I segreti di Fontebruma e della Piana delle Brume (ADR 0077):
- **Tutti i 22 abitanti stabili della piana** hanno un segreto da confidare quando diventi loro
  amico, con la voce. Ada regala la Cera d'Oro delle Querce, Barnaba l'amuleto di rame.
- **Sette indizi nei mobili:** il diario di Vieri, le bende di Dalia, il disegno di Brando, la
  lettera di Dario, la cassetta di Lauro alla Lanterna Spezzata, il taccuino di Nereo e lo schema
  di Barnaba.
- **Quattro carte da sfilare di tasca** con le Dita di Mercurio: Sereno, Brenno, Corrado e la
  Guardia Tancredi.
- **Quattro pedinamenti serali:** Mirta, Corrado e Luce fuori dalle porte, Barnaba giù dalla collina.
- **Correzione:** gli indizi nei mobili guardano la regione. La locanda del Nord non ha più la
  lettera del nonno di Osvaldo.

## v0.0.96.0 — Atto I, la trama principale (2026-12-04)

L'Atto I, la trama principale della Piana delle Brume (ADR 0076):
- **Cinque missioni** dall'Approdo delle Brume all'Arco di Pietra:
  - Passi nella Bruma;
  - Il Sussurro delle Nove Querce;
  - Lo Specchio Sommerso del Lago;
  - Sopra il Tetto delle Betulle;
  - Oltre l'Arco del Bosco.
- **Personaggi nuovi:** Freydis «Vela-Bianca» e Vago del Velo Spezzato sull'isolotto; il Sergente
  Valerio con i disertori al Bivacco del Nord.
- **Bivi** con Nereo, sull'isolotto e al Bivacco. Contano la sorte di Renzo nel Prologo, la Moneta
  Madre e i segreti di Dalia e Corrado.
- **I tre Nodi di Risonanza:** uno all'Acquedotto, uno sul fondale del lago da prendere in apnea, uno
  sull'isolotto. Poi il cilindro accordato con la magia sull'altare delle Nove Querce.
- **La Torre Muschiosa** più alta, sopra le chiome. Accesa al tramonto, apre il cielo della piana;
  all'orizzonte compaiono l'isola col suo faro e la muraglia dell'Altopiano.
- **La soglia dell'Arco** con la scena raccontata: l'Altopiano arriverà con l'Atto II.
- **Nessun game over né vittoria:** finita la trama si continua a giocare.
- **Correzione:** a Fontebruma gli abitanti uscivano da Porta Sud invece di andare al lavoro (usavano le
  strade dell'isola).

## v0.0.95.0 — Le richieste della beta 067 (2026-12-03)

Le funzioni chieste nella beta 067 (ADR 0075):
- **Pugni:** a mani nude il tasto sinistro tira il pugno sinistro e il destro il pugno destro. La
  prima persona finché lo tieni passa al tasto centrale.
- **Il faro rifatto:** più alto (sette fasce), con la luce più in alto. Dalla balconata una scala di
  pietra sale sul retro fino al terrazzo, e la cabina di vetro ha una porta. Dentro, un grande
  riflettore concavo gira attorno al braciere su una corona dentata mossa da un pignone.
- **Le mappe dei sotterranei:** sottoterra la mappa si apre sulle gallerie (pavimenti e muri, non più
  la superficie grigia); Tab passa alla mappa dell'isola col segnalino, e ritorno.
- **Isola e continente in una mappa sola:** il continente sta a nord, a circa 400 m di mare. Da una
  regione si vede l'altra al suo posto, col nome e i luoghi già noti. Il viaggio veloce resta dentro
  la regione.
- **F12:** nella casella della nota c'è l'elenco delle segnalazioni salvate, con «Cancella» (chiede
  conferma); nella shell `segnalazioni [cancella <n>|tutte]`.

## v0.0.94.1 — Giro dei copioni e misure sulla RTX (2026-12-03)

- Giro completo dei 119 copioni del pilota: i sei che fallivano aspettavano Gaspare ed Ettore al molo e
  al faro prima che ci tornassero dalla spiaggia; ora li aspettano dove si fermano. Nessun errore nel
  gioco.
- Fase 5, quinto giro sulla RTX 3080 Ti: +10–15% rispetto al secondo giro. Le luci puntiformi di giorno
  non costano più niente, e le ombre del sole del Medio restano com'erano: cascate più leggere non
  guadagnano niente di misurabile (ADR 0073).
- Codice dei test pulito per `cargo clippy --all-targets`.

## v0.0.94.0 — Trama: la partenza a giugno e i soccorritori in spiaggia (2026-12-03)

- La partenza dal Prologo (MP-05) è il 1° giugno, alla fine della primavera, invece del 21 giugno
  (ADR 0074). Se quella data è già passata si va alla stessa data dell'anno dopo, così il calendario non
  torna mai indietro.
- Al risveglio Gaspare ed Ettore scendono sulla spiaggia, accanto ai rottami: Gaspare ti dice di
  guardarti nell'acqua ferma e ti chiede il nome lì; poi tornano al molo e al faro. Voci nuove con
  Piper locale.

## v0.0.93.0 — Fase 5, quarto giro: le ombre del sole e la trama (2026-12-02)

- Il preset Integrata non disegna più le ombre del sole: sulla Intel integrata +12–71% di FPS
  (ADR 0073). Si rimettono dal menu Esc → Grafica; le impostazioni già salvate non cambiano.
- Verifica della trama nuova rispetto al gioco: [docs/VERIFICA-TRAMA.md](docs/VERIFICA-TRAMA.md).
- Trama: la luce di Hanna risponde a Ettore dal mare a sud, Tiro-Scheria è «un porto oltre il mare, a
  sud», Cassia è partita per mare verso sud; Agnese viene da un continente a ovest, per un ramo della
  via sotto il mare che l'acqua ha chiuso. Voci rifatte con Piper locale.
- «Denaro Rubato»: il Viandante chiede di fermare il ladro, non di ucciderlo, e dopo la consegna
  parla secondo com'è finita (ladro sconfitto, risparmiato, patto, monete tenute).

## v0.0.92.0 — Fase 5, terzo giro: la Intel integrata (2026-12-02)

- La luce del cielo (riflessi e luce diffusa) si calcola una volta sola invece che a ogni fotogramma:
  sulla Intel integrata +21–65% di FPS, sulla RTX fino a +18%, con le stesse immagini (ADR 0073).
- I mobili dentro le case non si disegnano quando la camera è a più di 30 m dall'edificio.
- Misure: `PLANET_ONE_CONTA_MESH=1` (mesh e triangoli visibili per tipo), `PLANET_ONE_PERSONAGGI`.

## v0.0.91.0 — Fase 5, secondo giro: dove va il tempo (2026-12-02)

- Misure: sulla RTX il limite è il processore e non c'è più una voce dominante; sulla Intel integrata
  (44–55 FPS a 720p col preset Integrata) il limite è la geometria da disegnare (ADR 0073).
- Tre lavori inutili in meno, senza effetti visibili (guadagno non misurabile): le targhette controllano
  i muri solo per chi è vicino, la pioggia non lavora col sereno, i personaggi nascosti non animano.
- Strumenti: `cargo build --release --features profiling` con `scripts/riassumi_trace.py` (dove va il
  tempo, sistema per sistema), `PLANET_ONE_CONTA_MOSSI=1` (chi muove le trasformazioni),
  `scripts/misura_fps.sh` con `GFX`, `RIS`, `CON` e la scheda integrata (`WGPU_ADAPTER_NAME=Intel`).

## v0.0.90.0 — Fase 5: le ombre delle luci (2026-12-01)

- **Molti più FPS di sera, in paese e negli interni** (ADR 0073): ogni luce che fa ombra ridisegna la
  scena sei volte, ed era la voce più cara del gioco. Ora fa ombra solo la luce accesa più vicina, entro
  12 m, nel preset Medio (prima tre entro 30 m); due entro 20 m nell'Alto, nessuna nel Basso e
  nell'Integrata. Sulla RTX 3080 Ti, a 1920×1080: dentro il forno da 79 a 125 FPS, il paese di sera da
  84 a 132, il porto di sera da 83 a 117, il paese di giorno da 116 a 155.
- **Le luci spente non pesano più**: un lampione spento di giorno era ancora una luce per il render (36
  su 55 in piazza); ora si nasconde finché resta spento (+4–5% di giorno).
- Le stagioni aggiornano solo ciò che cambia: la neve che si scioglie non riscrive più erba e fiori.
- Misure: `scripts/misura_fps.sh` (mediana per vista, corse alternate con e senza un'ottimizzazione),
  copioni `prove/fps-fase5.txt` e `prove/fps-meteo-cambio.txt`, stato del pilota `/luci`.

- `ia-locale` gira con l'IA finta (`PLANET_ONE_AI_MOCK`): prova la chat da cima a fondo anche nel giro
  dei copioni, dove non c'è Ollama. La prova con un modello vero è `prove/ia-installa/chat-vera.txt`,
  da lanciare a mano.
- `scala-ritorno` dichiara `# finestra: si`: senza `--con-finestra` viene saltato invece di fallire, con
  la finestra passa. Non confronta più numeri fissi: lo stato del pilota dice la scala (`/vista/scala`) e
  se l'immagine della camera ha la misura giusta per la finestra (`/vista/scala_giusta`).

## v0.0.89.0 — TAB nella shell (2026-12-01)

- **La shell completa col TAB** (richiesta della beta 067): il comando e i suoi argomenti, `on`/`off`, le
  parti fisse (`meteo pio` → `meteo pioggia`, `ia scarica gemma4:e4` → `gemma4:e4b`) e i nomi del mondo,
  anche di più parole: abitanti e luoghi per `tp`, `vai`, `dove`, `dietro`, `davanti` (`tp porta n` →
  `tp porta nord`), oggetti per `dai`, abilità, statistiche, incantesimi, missioni, luoghi scoperti,
  modelli dell'IA. Con più scelte completa la parte comune e le elenca.
- Pilota: `completa <riga>` (scrive la riga e preme TAB), stato `/shell/riga` e `/shell/ultima`.
  Copione `prove/shell-tab.txt`.

## v0.0.88.0 — Schede AMD e microfono dal gioco (2026-12-01)

- **Schede AMD** (ADR 0072): con una Radeon dedicata l'installazione propone, già spuntato, il supporto
  ROCm di Ollama (circa 1 GB su Linux, 0,3 GB su Windows), controllato con l'hash ufficiale. Chi ha già
  Ollama lo aggiunge da «IA per i dialoghi»; Ollama riparte e usa la scheda.
- **Il microfono si installa dal gioco**: whisper.cpp già pronto (Linux e Windows, con gli hash
  pubblicati da GitHub) e il modello base, con il progresso. Installato, si accende: nella chat si
  parla tenendo premuto F2. Su macOS resta lo script.
- Shell: `ia installa … [amd] [microfono]`, `ia amd`, `ia microfono`. Pilota: tasto `f2`.

## v0.0.87.0 — L'IA si installa dal gioco (2026-12-01)

- **Al primo avvio il gioco propone l'IA dei dialoghi** (ADR 0072): mostra il PC (scheda video e sua
  memoria, RAM, core, spazio libero), consiglia un modello e dice se è adatto. Se il PC è al limite
  avvisa: potresti avere problemi; in caso, spegni l'IA nelle Impostazioni e riavvia il gioco. Si può
  installare, rimandare o rinunciare.
- **Installazione con il progresso**: Ollama, il modello e le voci dei personaggi, con una barra per ogni
  passo (MB, velocità, tempo che manca). Si può annullare o continuare a giocare mentre scarica.
  Ollama arriva dalla release ufficiale ed è controllato con lo SHA-256; il gioco resta senza TLS
  (scarica il `curl` del sistema).
- **Altre IA quando vuoi**: dal menu principale, «IA per i dialoghi» (o Impostazioni → Gioco), sette
  modelli da 2 a 8 GB con il consiglio per il tuo PC: Scarica, Usa, Togli.
- Un Ollama installato a gioco aperto (anche con lo script) parte da solo.
- Shell: `ia installa [modello] [voci]`, `ia scarica|elimina <modello>`, `ia annulla`, `ia hardware`,
  `ia finestra`. Prova senza internet: `scripts/prova_ia_installa.sh`.

## v0.0.86.0 — La refurtiva dei bauli (2026-11-30)

- **Ciò che si prende dal baule di qualcuno è refurtiva** (ADR 0071): i bauli chiusi a chiave nelle
  case altrui e nella sacrestia hanno un padrone. Monete e oggetti presi lì sono segnati come rubati;
  se le guardie ti arrestano li confiscano, con le monete sfilate di tasca. Rimessi nel baule non
  contano più; venduti o usati sono persi. Gli oggetti di trama (indizi, ricordi) restano sempre:
  servono alle missioni. La refurtiva si ricorda nei salvataggi. Copione `prove/refurtiva-bauli.txt`.
- **Note per la Fase 5** (`docs/perf/NOTE-FASE-5.md`): che cosa costa (nel paese le ombre del sole
  e le luci dei lampioni), che cosa non costa (meteo, faro, vegetazione) e dove guardare.
- Pilota: lo stato dice la refurtiva (`/refurtiva/monete`, `/refurtiva/oggetti`, `/refurtiva/pezzi`).

## v0.0.85.0 — La piazza vista da sud (2026-11-30)

- **Il tettino del pozzo ferma la camera**: con la camera dietro il pozzo della piazza, l'inquadratura
  finiva sotto le falde e il timpano d'intonaco copriva il giocatore con una parete grigia. Copione
  `giro-camera` (verifica `/vista/camera` e foto `piazza-sud-7m`).

## v0.0.84.0 — Copioni rimessi in pari (2026-11-30)

- **Regali davanti all'abitante**: il tasto G regalava solo alle spalle (dove G infila le monete),
  perché il regalo usava ancora il verso vecchio degli abitanti.
- **Le guardie di ronda si fermano solo se ti vedono arrivare** (davanti a loro) o se le guardi:
  prima si voltavano verso chiunque arrivasse vicino, anche alle spalle, e il taccuino della Guardia
  Mario non si poteva sfilare.
- Shell: `invisibile on` fa sparire subito la barra Nascosto/Visto di chi ti aveva già notato.
- Pilota: `mira 400:0:0` sceglie il mobile con quella chiave, non le finestre del faro che la
  contengono nel nome.
- Copioni rimessi in pari col gioco: la scheda del personaggio è sul tasto K, lo Scatto su Alt, la corsa
  di prova va verso nord (verso sud finiva in mare), i borseggi si provano invisibili, la pozza del
  risveglio dal lato senza casse, il fiato pieno è di 25 s, Marta si pedina partendo lontano.
- Foto di riferimento aggiornate per 42 copioni (karma nell'HUD, faro, pozzi, nuoto, pannelli nuovi);
  le foto degli interni in prima persona. Pilota: `giro-foto` aspetta che la camera arrivi (1,2 s) e lo
  stato dice dove sta la camera (`/vista/camera`). La vista della piazza da sud (`giro-camera`,
  `piazza-180`) resta da capire: la camera si ferma sopra il pozzo e vede una superficie grigia.

## v0.0.83.0 — Pesci veri (2026-11-30)

- **I pesci del laghetto** (segnalazione 2026-11-28_20-45-14: «sembrano dei girini giganti»): corpo
  affusolato e compresso ai fianchi, con le squame, coda forcuta che batte, pinna dorsale e pettorali,
  occhi, branchie e bocca. Quattro specie: trote punteggiate, persici a bande, carpe color bronzo e
  piccole alborelle argentate che nuotano in gruppo (17 pesci, prima 7). Copione `prove/pesci.txt`.
- Copioni: una riga `# timeout: N` dà a un copione il suo limite di tempo (`fps-nel-tempo` ha 90 minuti).

## v0.0.82.0 — La refurtiva (2026-11-30)

- **Arrestato, perdi la refurtiva** (ADR 0071): le monete sfilate di tasca agli abitanti restano segnate
  come rubate; se le guardie ti arrestano te le tolgono, e la multa è la metà di quelle che restano.
  La refurtiva si ricorda nei salvataggi. Gli oggetti presi nei bauli forzati non contano ancora: i
  mobili non sanno di chi sono.
- Shell: `dietro <abitante>` porta di nuovo alle spalle (portava davanti, e nei copioni il borseggio non
  scattava mai). Copione `prove/refurtiva.txt`.

## v0.0.81.0 — Lamenti nei combattimenti (2026-11-30)

- **Colpito, il giocatore si lamenta**: dai banditi (corpo a corpo e frecce) e dalle guardie dice a caso
  «Ahi!», «Ahia!», «Oooh!», «Argh!», «Accidenti!», «Uff!», al più uno ogni 1,8 s; nel fuoco restano
  le sue battute («Caldo, caldo!», «Brucia!»…). Tre clip nuove con la voce del giocatore
  (`scripts/gen_voci_giocatore.py`).
- Copione `prove/lamenti-colpi.txt`.

## v0.0.80.0 — Il cavo della Camera di Risonanza (2026-11-30)

- **Il cavo di rame** sotto il pozzo della piazza (segnalazione 2026-11-28_20-01-43: «non capisco cosa
  rappresenti questa barra»): era una sbarra quadrata marrone; ora è il cavo della Luce Viva che la
  storia racconta, tondo, di rame col verderame, tenuto da staffe di ferro, con il collare sulla colonna
  del pozzo e la piastra dove entra nel muro, verso est.
- Quando la stanza risuona il rame si accende e una scintilla corre tre volte lungo il cavo, dalla
  colonna al muro: la Luce Viva va verso est.
- Vicino al muro, `E` esamina il cavo e dice che cos'è.
- Copione `prove/cavo-risonanza.txt`.

## v0.0.79.0 — Le mucche scappano davvero (2026-11-30)

- **Le mucche e le pecore scappano davvero**: spaventate possono correre per tutta l'isola, attraversando
  strade e sentieri, poi tornano al pascolo da sole. Prima usavano la mappa degli ostacoli della
  vegetazione, che chiudeva ogni strada e ogni oggetto in un largo cerchio, e non uscivano dal pascolo
  (segnalazione 2026-11-28_20-20-02). Il paese murato e gli edifici restano fuori dal loro cammino.
- Stato del pilota `/animali` (quanto è fuori dal pascolo la più lontana, quante scappano, dove sono le
  mucche) e copione `prove/mucche.txt`.

## v0.0.78.0 — Edifici: grata, portoni, camini, forgia, lampadari (2026-11-30)

- **Grata del pozzo**: il cordolo copre tutto il bordo del buco nel terreno, non si vede più sotto la
  mappa; sopra la Camera di Risonanza il terreno è piano e il soffitto di pietra non spunta più.
- **Portoni**: il ponte sopra i portoni è più spesso (80 cm) e i battenti un po' più bassi: da sotto non
  si vedono più i piedi delle guardie.
- **Camini cavi**: l'ultimo metro della canna è vuoto, nero di fuliggine dentro, con il fondo chiuso.
- **Forgia del fabbro**: un bacino di pietra con la brace e il metallo fuso che brilla e ribolle,
  scintille che saltano, un filo di fumo, la cappa, una luce che tremola e il crepitio.
- **Lampadari**: ogni luce delle stanze ha il suo lampadario di ferro con quattro candele, appeso a una
  catena; le fiammelle si accendono e si spengono con la luce.
- Copione `prove/edifici-28-11.txt`.

## v0.0.77.0 — Le guardie difendono e arrestano (2026-11-30)

- **Le guardie difendono il giocatore** (ADR 0071): un bandito che ti insegue vicino a una guardia, anche
  dentro il paese, se la trova addosso («Fermo lì, brigante!») e cade sotto la sua lancia.
- **Aggredire una guardia** (un colpo, una freccia, un dardo) mette in allarme tutte le guardie vicine:
  ti inseguono e ti colpiscono. Con poca vita non muori: vieni **arrestato**. Cella alla caserma, multa
  di metà delle monete, qualche ora che passa, poi di nuovo in strada davanti alla caserma. Scappando
  lontano dalle guardie per un po', l'allarme cessa.
- Shell: `bandito` fa comparire un bandito già all'inseguimento. Copione `prove/guardie.txt`.

## v0.0.76.0 — Il fuoco crepita, chi si scotta si lamenta (2026-11-29)

- **Il fuoco crepita**: falò, focolari e caminetti accesi e il braciere del faro hanno il rumore della
  legna che arde (sintetizzato in locale, posizionale, solo per i fuochi vicini).
- **Chi si scotta si lamenta**: «Ahi!», «Ahia!», «Oooh!», «Caldo, caldo!», «Brucia!», «Ahi, scotta!»,
  uno ogni due secondi circa finché si resta nelle fiamme. Le clip sono di Piper con la voce nuova del
  giocatore (profilo «Giocatore», `scripts/gen_voci_giocatore.py`).
- Copione `prove/fuoco-suoni.txt`.

## v0.0.75.0 — Il faro: finestre vere, cabina di vetro, fascio sul mare (2026-11-29)

- **Finestre vere**: vani nel muro con vetro apribile e scuri, come nelle case; 13 lungo la torre,
  anche a est e a ovest, all'altezza degli occhi di chi sale la chiocciola, mai dietro i gradini.
- **Primo piano**: il muro beige scende fino al pavimento, e la finestra lo attraversa.
- **In cima**: la chiocciola arriva in una stanza di guardia con le finestre e l'uscita sulla
  balconata; sopra il tetto c'è una cabina di vetro col braciere di ferro, acceso di notte.
- **La luce**: il fascio parte dal braciere, gira sopra il paese senza illuminarlo e si accende solo
  verso il mare; di notte se ne vede il cono, e dal mare il lampo del faro.
- Copione `prove/faro.txt`.

## v0.0.74.0 — Acqua: ruscello, sorgente e pozzi (2026-11-29)

- **Ruscello** (ADR 0070):
  - non sparisce più da certe angolazioni: prima gli strati di sabbia e roccia, a volte disegnati
    dopo, lo coprivano;
  - scorre in un canale con le sponde ripide e il letto di sassi, e arriva fino al mare;
  - niente più fessura visibile fra acqua e terreno nelle curve;
  - l'acqua scorre: strisce di schiuma che scendono a valle, tante nelle rapide e un filo lungo le
    sponde (ferme con le onde spente).
- **Sorgente**: una polla fra le pietre in cima al ruscello, con l'acqua che ribolle, goccioline e un
  gorgoglio che si sente da vicino.
- **Pozzi**:
  - quello della spiaggia è profondo, con l'acqua in fondo alla canna, e resta anche dopo il
    risveglio;
  - in quello della piazza si vede l'acqua: prima la copriva la pietra della vasca.
- Copione `prove/acqua.txt` con le foto dei punti segnalati.

## v0.0.73.1 — Correzioni: grafica nitida, F12, Windows (2026-11-29)

- **Scala di rendering**: tornando al 100% la scena e l'interfaccia restavano sgranate, alla misura
  dell'immagine ridotta (succedeva anche dopo `diagnosi`). Bevy ricalcola il target della camera solo
  se cambia la proiezione o la finestra: ora si segnala. Copione `prove/scala-ritorno.txt`, nitidezza
  misurata uguale a prima.
- **`diagnosi`**: un riquadro dice a che prova si è e quanti secondi mancano, poi «Diagnosi FINITA:
  premi F12».
- **F12**:
  - sulle inquadrature successive si può aggiungere la nota alla stessa segnalazione o aprirne una
    nuova;
  - «Annulla» cancella la foto appena fatta (con la cartella, se era la prima);
  - ogni foto tenuta riscrive `log.txt` e `prestazioni.txt`.
- **Windows**:
  - ore locali nel log e nei nomi delle segnalazioni (prima erano in UTC);
  - `installa_ia.bat` nel pacchetto: doppio clic per Ollama, modello e voce;
  - `setup_ai.ps1` mostra bene le lettere accentate;
  - il log dice se dialoghi con la IA, voce e microfono ci sono e cosa installare (righe `[AI]`);
  - i suggerimenti nel menu indicano lo script giusto per il sistema.
- **Pilota automatico**:
  - `vai` cammina sulle strade del paese e schiva gli ostacoli invece di fermarsi contro le case;
  - `scegli` dice quali scelte c'erano quando non trova quella chiesta;
  - `beta_check.sh` confronta le foto anche con ffmpeg, se ImageMagick non legge i PNG.

## v0.0.73.0 — Una voce per ogni personaggio (2026-11-29)

ADR 0069. Contiene anche le correzioni del tag v0.0.72.1, mai pubblicato come release (sezione sotto).

- **Una voce per ogni personaggio** (ADR 0069): i 52 personaggi che parlano non hanno più due sole voci
  (una da uomo, una da donna) ma un timbro ciascuno, da tre voci italiane libere di Piper (`riccardo`,
  `paola`, `serena`) con altezza, velocità e intonazione diverse. Il profilo di ognuno sta in
  `assets/audio/voci/profili.txt` e vale sia per le clip registrate sia per la chat con la IA. Le
  guardie e chi vive nella stessa casa hanno le voci più lontane fra loro. Ogni abitante ha i suoi due
  congedi. `setup_ai --tts` scarica le tre voci; le voci di Piper 1.5 (serena) funzionano col Piper
  del gioco. Crediti con dataset e licenze veri delle voci.

## v0.0.72.1 — Oggetti al loro posto dopo un cambio di regione (2026-11-29)

ADR 0068.

- **Oggetti sospesi dopo un cambio di regione**: caricando un salvataggio fatto sull'altra regione,
  viaggiando, o iniziando una partita nuova dal continente, mura, piante e oggetti si appoggiavano sul
  terreno dell'altra regione. Il muro di Fontebruma restava 9,6 m in aria, e sull'isola era sospeso
  tutto. Ora al cambio di regione il terreno vecchio si toglie, e nessuno usa quello sbagliato.
- **Controllo degli appoggi**: `appoggi` nella shell, e `/appoggi` nel pilota, contano oggetti sospesi
  e sepolti. Il copione `prove/appoggi-cambio-regione.txt` controlla isola, continente e ritorno.
- **Crash tornando dal continente all'isola** (`pose::build_rigs`): corretto.
- **E davanti a un venditore attaccato al banco** apriva la cassa invece del dialogo: ora vince sempre
  ciò che è nel mirino.
- **Pacchetto Linux compatibile coi sistemi più vecchi**: lo costruisce GitHub Actions su Ubuntu 22.04
  (`-f linux=true`) e chiede al massimo glibc 2.35. Quello della v0.0.72.0, costruito in locale su
  Ubuntu 26.04, chiedeva glibc 2.43 e non partiva («manca GLIBC_2.43»); è stato sostituito nella
  release. `scripts/package_linux.sh` avvisa se il pacchetto chiede una glibc più nuova.
- **Pacchetto Linux con glibc 2.35 anche in locale**: `scripts/package_linux.sh vX.Y.Z.W --glibc-2.35`
  collega contro un sysroot di Ubuntu 22.04 (`scripts/sysroot_jammy.sh`: pacchetti ufficiali con firma e
  hash verificati, estratti senza installarli) e prova l'eseguibile con la glibc 2.35 prima di
  impacchettarlo.
- Il pilota automatico non perde più il salto (`record_jump` dopo `run_autopilot`): il copione
  `movimento` passa.

## v0.0.72.0 — Movimento e acqua (2026-11-28)

Dalle segnalazioni F12 del 28 novembre (19:29–20:50) e dalle richieste dell'autore. ADR 0066, 0067.

### Movimento

- **La corsa non fa più tremare lo schermo.** La camera seguiva la posizione del corpo del
  fotogramma prima, e lo spazio cambiava con la durata del fotogramma. Ora segue quella disegnata,
  con uno smorzamento uguale a ogni FPS. Nella prova a 2K il tremolio misurato in corsa nel paese è
  di 1 cm.
- **Il salto funziona sempre.** La pressione di Spazio non si perde più fra i passi della fisica; a
  un palmo da terra si salta anche in salita.
- **Niente saltelli** su sassi, scale e pendii: la spinta verso l'alto di una salita non resta dopo.
- **Gradini veri.** Il giocatore sale gli ostacoli fino a 36 cm e segue i gradini in discesa, anche
  di corsa. Le scale delle case, della torre in rovina e del faro sono a scalini come si vedono,
  non più rampe nascoste. Il vano scala comincia mezzo metro prima, per la testa.
- **La camminata non slitta.** Le clip vanno alla velocità misurata dal file delle animazioni
  (0,95, 3,2 e 5 m/s): prima di corsa le gambe facevano passi troppo lunghi e lenti.

### Collisioni come si vedono

- Tutti i sassi, anche i piccoli, hanno la collisione della loro forma.
- Gli alberi hanno il tronco solido fino a 4,25 m.
- Cartelli: la tabella è solida.
- Fieno: il cono ha la forma della piramide.
- Il tetto della legnaia è inclinato come la collisione.
- Le porte aperte sono solide.
- Panchine: seduta, schienale e gambe; ci si siede con E.
- Barche: si possono salire e il pagliolo sta sopra l'acqua.
- Nuove prove automatiche:
  - la mesh del terreno è uguale alla collisione;
  - ogni tetto sta sopra la sua collisione;
  - scale e sassi si percorrono di corsa senza lasciare terra.

### Accovacciarsi, sdraiarsi, barra Nascosto/Visto e karma

- **Posizioni:** C accovacciati e X sdraiati; lo stesso tasto fa rialzare, se c'è spazio sopra. Si va
  più piano e ci si fa vedere meno.
- **Barra «Nascosto → Sospetto → Visto»:** nemici, guardie e abitanti ti notano secondo:
  - il campo visivo e la linea di vista;
  - la distanza;
  - la luce;
  - la posizione;
  - la corsa, che si sente anche alle spalle.
- **Effetti della barra:**
  - i banditi inseguono solo quando ti hanno visto;
  - il colpo a chi non ti ha visto fa danno doppio;
  - il borseggio riesce meglio se nessuno guarda;
  - le guardie multano solo se ti stavano guardando;
  - il pedinamento usa la barra;
  - l'abilità Furtività cresce muovendosi nascosti.
- **Karma** accanto alle monete: azzurro se buono, grigio chiaro se neutro, rosso se cattivo.
- **Tasti spostati:** la scheda Personaggio passa a K, lo scatto ad Alt sinistro.
- **Borseggio:** il controllo «alle spalle» guardava il davanti degli abitanti. Corretto.

### Acqua

- **Fondale vero.** Scende dolce vicino a riva e poi fino a 30 m d'acqua a 200 m dalla costa, con dune
  e gradoni di roccia. Si può fare il giro dell'isola a nuoto: il confine invisibile è solo al
  largo.
- **A galla:** l'acqua arriva sopra le spalle e sotto il mento, le braccia remano e le gambe scalciano.
  Nuotando, il corpo è disteso e fa le bracciate. Non trema più.
- **Sott'acqua per tutti:**
  - C o Ctrl per scendere, Spazio per salire; si nuota dove si guarda;
  - fiato 15 s, di più con il Nuoto e il suo talento;
  - nebbia verde-azzurra che scurisce con la profondità, suoni attutiti, il mare si vede da sotto.
- **In acqua** non si colpisce, non si lanciano incantesimi e non si tira con l'arco; le armi vanno
  sulla schiena.

### Personaggi e animali

- A letto gli abitanti stanno distesi, con gambe e braccia dritte.
- Le mucche si scostano invece di compenetrarsi, fuggono dovunque sull'isola, poi tornano al pascolo.
  Se restano incastrate lontano dal giocatore, ricompaiono al loro posto.

## v0.0.71.1 — Gli FPS non calano più col tempo (2026-11-28)

Dalla prova su Windows del 28 novembre (resoconto in
[docs/beta/RESOCONTO-WINDOWS-FPS.md](docs/beta/RESOCONTO-WINDOWS-FPS.md)).

- **Calo di FPS durante la partita**: ogni luce che aveva fatto ombra e poi usciva dall'inquadratura
  lasciava sei viste d'ombra nel render (difetto di Bevy 0.20.1), che venivano ripassate a ogni
  fotogramma. A 2560×1440 le viste salivano da 6 a 54 e gli FPS scendevano da 165 a circa 80; solo il
  viaggio al continente le azzerava. Ora quelle viste si tolgono (`graphics::drop_stale_light_views`):
  nella stessa partita di 74 minuti gli FPS di giorno restano piani a 238 di media (erano 112), di
  sera a 189 (erano 130).
- **Resoconto della prova su Windows**: quattro partite del pilota automatico, con storia di
  `[PERF]`, diagnosi, temperatura e frequenza della scheda video, viaggi e confronto prima e dopo la
  correzione.

Questa release è solo per Windows.

## v0.0.71.0 — Misure delle prestazioni e correzioni della beta 068 (2026-11-27)

ADR 0064, 0065.

### Misure delle prestazioni e segnalazioni private

ADR 0065. Dalle segnalazioni Windows del 27 novembre: FPS da 122 a 18 in un'ora e mezza con tutti i
contatori fermi.

- **Riga `[PERF]`**, una al minuto: aggiunti fotogrammi e tempo medio e massimo del fotogramma, tick
  per fotogramma del mondo principale e del render, viste disegnate, luci accese e con ombra,
  animazioni in corso. Righe `[EVENTO]` per attese con T, viaggi, mappa, grafica e F12.
- **Nuovi comandi della shell**:
  - `diagnosi` misura quanto costa ogni parte del gioco spegnendola per 3 s, una alla volta;
  - `salta <ore>` fa passare il tempo come T.
- **Segnalazioni F12**:
  - nuovo file `prestazioni.txt` con la scheda della macchina e lo storico della partita;
  - tolti i percorsi della cartella utente, il nome del personaggio e il testo della chat con la IA;
  - `nota.txt` dice cosa contiene la cartella.
- **Prove**:
  - copione `prove/fps-nel-tempo.txt`, che rifà la partita di Windows con salti di T fino a
    giugno;
  - guida `docs/beta/PROVA-WINDOWS-FPS.md` per la prova su Windows, per l'autore e per
    l'assistente.

### Mondo e interazione

Correzioni di mondo e interazione dalla prova della v0.0.68.0 su Windows (segnalazioni F12 del
27-11-2026), branch `fix/beta-068`; copioni del pilota `prove/beta-068-*.txt`.
- **Orto**: le piante sotto lo spaventapasseri erano cubi verdi; ora sono cespi bassi di foglie a
  coppa, in tre giri dal più largo e scuro al cuore chiaro (`buildings::crop_field_mesh`).
- **Tasto di interazione da vicino**: a meno di 1,2 m un oggetto o un abitante davanti al giocatore
  (entro 60° dalla direzione della camera) si usa anche se il mirino gli passa sopra. Prima, a 0,7 m
  dal baule in cima alla torre antica, il tasto spariva (`entities::close_offset`).
- **Pozzo della piazza**: gli abitanti ci passavano attraverso. Il grafo delle strade toglie i nodi e i
  tratti che stanno sul pozzo e mette al loro posto un anello di otto nodi attorno
  (`villagers::RoadGraph::detour`); le strade restano tutte collegate.
- **Nemici sulle scale**: si appoggiano a terra come il giocatore (snap nello stesso passo) e salgono
  gradini fino a 55 cm (`entities::walk_step`, `ENEMY_STEP`); un muro da 1 m resta un muro. Prima i
  banditi vicino al laghetto restavano sotto i gradoni di pietra.
- **Il fuoco scotta** (ADR 0064): nelle fiamme di falò e focolari accesi si perdono 4 punti di vita
  ogni 0,8 s, con uno sfrigolio e l'avviso «Ti stai bruciando!»; con `god` no.
- **Camera nell'inventario** (segnalazione `2026-11-27_11-33-20`): verificata, non trema più. Con il mondo
  in pausa tre foto a un secondo l'una dall'altra sono identiche byte per byte (copione
  `beta-068-inventario`); il tremolio veniva dal passo fisso non interpolato, corretto nella v0.0.70.0.

### Dialoghi più chiari

- il patto col ladro di «Denaro Rubato» ora si legge al volo: «Dividiamocele: sei a te e sei a me,
  e io non ti ho mai visto»;
- Gino e Gaspare spiegano lo Stretto: gli scogli neri attirano il ferro come calamite (per questo lo
  scafo è fissato col bronzo), si parte prima dell'alba quando il vortice si calma, e a Gaspare gli
  scogli strapparono i chiodi dallo scafo. Voci rigenerate con Piper in locale;
- copione `prove/zzzzzzzzzzzzzzzzzzzzzzzzzzzzzz-dialoghi-stretto.txt` che controlla le battute nuove.

## v0.0.70.0 — Camminata e prestazioni (2026-11-27)

- **Camminata regolare**:
  - il giocatore si muove a passo fisso (64 Hz) ma ora la sua posizione e la rotazione del corpo sono
    interpolate fra un passo e l'altro (`TransformInterpolation` di Avian), anche per i nemici;
  - prima, a seconda del fotogramma, avanzava di 0, 1 o 2 passi: si muoveva a scatti, la camera
    tremava e la clip della corsa cambiava velocità di continuo;
  - **in discesa resta coi piedi a terra**: lo snap porta il corpo al suolo nello stesso passo. Prima
    la velocità verticale era solo azzerata e il corpo restava sospeso fino a 11 cm, poi ricadeva, a
    gradini. Su una discesa di prova i passi «sospesi» sono passati da 301 su 385 a 1.
- **VSync acceso di base** per le impostazioni nuove. Senza VSync e senza limite la scheda video resta
  sempre a pieno carico, con ventole al massimo. Chi ha già giocato ha il valore salvato in
  `settings.txt`, cioè spento: si accende nel menu Esc → Grafica.
- **Misure**:
  - la riga `[PERF]` del log, ogni minuto, dice anche ora, meteo e regione;
  - `PLANET_ONE_HEADLESS=libero` fa girare le prove senza limite di FPS.
  - Sul Linux di sviluppo una partita di 15 minuti, sotto la pioggia e col tempo accelerato, non mostra
    accumuli: entità, luci, mesh e materiali restano fermi e gli FPS dipendono da luogo, ora e meteo
    (la pioggia costa circa il 30%).

## v0.0.69.1 — Correzioni dell'installazione della IA (2026-11-27)

Trovate provando la IA integrata con l'Ollama vero e `gemma4:e4b` su Linux (RTX 3080 Ti):
- `setup_ai.sh --ollama` scarica Ollama accanto alla sua destinazione e non più in `/tmp`, che spesso sta in
  RAM ed è troppo piccola per l'archivio da 1,65 GB: il download falliva con l'errore 23 di curl.
- `setup_ai.sh` esce con 0 quando va tutto bene. Prima chiudeva di nuovo il server temporaneo già fermo e
  usciva con 1.
- Il log dice quale parte del modello sta sulla scheda video («tutto sulla scheda video», oppure «solo il
  N%»), non più i GB. Ollama 0.40 riporta solo una parte della memoria: diceva 0,3 GB per un modello che ne
  occupa circa 4,7.
- Istruzioni per gli assistenti di programmazione in `AGENTS.md`, comune a tutti; `CLAUDE.md` rimanda lì.

## v0.0.69.0 — IA locale avviata dal gioco (2026-11-27)

ADR 0063.

- **Ollama del gioco**: `setup_ai.sh --ollama` (Windows `setup_ai.ps1 -Ollama`) scarica Ollama v0.40.18 dalle
  release ufficiali, ne controlla lo SHA-256 e lo mette nella cartella dati del gioco insieme al modello `gemma4:e4b`.
  Niente servizio di sistema. `--amd` aggiunge il supporto alle schede AMD.
- **Vive solo mentre giochi**:
  - con la IA accesa, il gioco avvia il suo Ollama solo su `127.0.0.1`, su una porta libera diversa a ogni avvio;
  - lo chiude all'uscita o quando la IA si spegne dal menu, e lo riaccende quando la IA si riaccende;
  - lo chiude anche in caso di crash, insieme al modello in memoria: guardiano `--ollama-guard` su Linux e macOS,
    job object su Windows;
  - al successivo avvio chiude i resti di una partita finita male (Linux).
- Stato della IA nel menu: «avvio di Ollama…» e «Ollama non è partito (vedi server.log)»; i suggerimenti indicano lo
  script giusto.
- Senza l'Ollama del gioco resta valido un Ollama già avviato sul PC (`ai_host`, solo loopback).
- I pacchetti di rilascio contengono `setup_ai.sh` (Linux, macOS) o `setup_ai.ps1` (Windows). Il pacchetto Linux
  si costruisce con `scripts/package_linux.sh`.
- README riscritto: prima chi gioca (installazione, IA, controlli, il gioco), poi chi sviluppa; numeri e controlli
  aggiornati.

## v0.0.68.0 — Correzioni della beta 067 (2026-11-27)

ADR 0062.

Le segnalazioni F12 del 18 e 19 novembre, sistemate in sei blocchi (branch `fix/beta-067-*`), ognuna con un copione del
pilota automatico in `prove/b1…b6-*.txt`.

### Blocco 1 — Urgenze

- **FPS che calavano col tempo**: solo le luci accese più vicine alla camera fanno ombra, entro un budget; prima le ombre
  delle luci si accumulavano fino a far scendere il gioco a 13 FPS. Il pilota automatico conta entità e risorse ogni minuto.
- **La grotta**: la collina sopra le gallerie è chiusa (non si esce più dalla mappa né si vede l'accampamento da sotto),
  i massi sono solidi, la nicchia è libera.
- **Niente pioggia sotto un tetto**, anche nella sala della grotta.

### Blocco 2 — Collisioni

- Si sta in piedi e si salta su **casse, pietre e oggetti di scena**; sono solide le casse del molo, il carretto, la
  tettoia della legnaia e i pagliai.
- **Muri e porte fermano abitanti e galline**; un abitante incastrato e non visto passa oltre.
- Sottotetti senza pareti basse e senza la fascia della gronda.
- Si **entra nel mare** camminando; niente rallentamenti sull'erba dell'entroterra e sui ponti.

### Blocco 3 — Modelli

- Materiali degli edifici **disegnati da entrambi i lati** (torri, passatoi, tende).
- Le scale delle mura evitano le case; le mura seguono il terreno.
- **Il pozzo** è un vero pozzo fino alla Camera di Risonanza, con la grata a filo del selciato; anche la pozza del
  risveglio diventa un pozzo.
- **La chiesa**: il tetto della navata si ferma al campanile, la campana pende da una trave.
- **Il mare** resta visibile guardando in basso; il laghetto della grotta è acqua.
- Barche con lo scafo appoggiato sulla sabbia, fondamenta piastrellate, bordo tondo della vasca, sentieri della grotta.
- **Il collo** dei personaggi è ben attaccato al colletto.

### Blocco 4 — Luci e ombre

- La **Sfera di luce** resta accesa in prima persona da qualunque parte si guardi.
- La **lanterna** pende al fianco e segue il corpo.
- In prima persona l'**ombra** ha la testa.
- Sotto i **lampioni** non c'è più l'ombra del lampione stesso.
- Le **stanze** restano illuminate finché non ci si allontana più di 20 m dall'edificio.
- Le **finestre del faro** si vedono da fuori.

### Blocco 5 — Abitanti, camera e dialoghi

- In prima persona, guardando in basso, la camera si sporge oltre il petto: non si vede più dentro il colletto.
- **Chi ti parla si volta a guardarti**, anche nella chat con l'IA; un **passante** nel mirino si ferma e ti aspetta per
  qualche secondo.
- **Le guardie** tengono la lancia dritta, col gomito piegato, e la mettono a tracolla per parlare.
- **Ettore** aspetta sulla spiaggia libera accanto al molo; i fumetti restano finché la voce parla.
- **Lino e il carretto** se ne vanno solo quando non li guardi.
- Il **Viandante** ha la stessa voce nei dialoghi scritti e nella chat con l'IA (Piper); la **traversata** si legge con
  calma ed è letta da una voce narrante.
- **Il paese**: il grafo delle strade collega anche incroci a T e piazze (nessuna strada isolata); di notte gli abitanti
  aprono il **cancello** chiuso e lo richiudono; la casa di Agnese ha la porta sulla strada, la via Sud-Ovest passa fra la
  bancarella del pesce e la casa di Nina, la via Est evita la casa piazzata a mano in piazza.

### Blocco 6 — Gioco, suoni e interfaccia

- **Il risveglio**: tra i rottami vale l'oggetto nel mirino; Esc o «Lascialo lì» lo rimettono giù; la sbarra del
  Guerriero non sta più sotto le botti.
- Un **mobile vuoto** lo dice accanto al prompt: «(Vuoto)».
- **La Prova dell'Arco**: Silvia presta il suo arco a chi non ne ha (nuova riga `dai-se-manca:` nei file delle missioni).
- **Passi**: tutto il molo suona di legno; nell'acqua bassa si sente lo sciabordio, non più un «bloop» magico.
- **La bussola** non indica al nord i punti delle missioni dell'isola (nuova riga `regione:` nei file delle missioni).

### Documentazione e asset

- Nuovo [CREDITS.md](CREDITS.md): autore, licenza e fonte di ogni modello, texture, musica, voce, font e libreria.
- Tutte le voci sono generate in locale con Piper (rifatta l'ultima clip del ladro, che era di edge-tts).
- Tolte le vecchie skin degli abitanti, che il gioco non usava più.

## v0.0.67.0 — Correzioni della beta: guida alle missioni, pausa vera, finestre, mare ed editor F4 (2026-11-17)

- **Correzioni della beta** (ADR 0059): le segnalazioni della prova della v0.0.63.
- **Si sa sempre dove andare**: la bussola e un segnalino sullo schermo, con la distanza, portano alla tappa della missione che segui. Tab mostra le tappe fatte e quella in corso, anche appena sveglio.
- **Il diario divide le missioni** in storia principale, secondarie, eventi e generate dall'IA (per ora nessuna). Con «Segui» scegli quale guidare; la scelta resta nel salvataggio.
- **Gaspare e il tuo nome**: la casella del nome si apre subito, senza passare da «Arrivederci». Detto il nome, Gaspare ti risponde chiamandoti così. Anche il Viandante e gli altri abitanti ti chiamano per nome, e la voce locale lo pronuncia.
- **Pausa vera**: con il menu, l'inventario, il diario e gli altri pannelli aperti si fermano anche animazioni, fisica e particelle. In pausa restano visibili ora, data, bussola e FPS.
- **Interfaccia**:
  - con l'arco in mano vedi quante frecce restano;
  - i comandi sono in una tabella (Impostazioni → Controlli);
  - la shell ha un comando per riga, a colori;
  - H nasconde l'interfaccia;
  - gli avvisi sotto la bussola restano il tempo di leggerli.
- **F12** apre una casella per scrivere la nota. Una seconda foto con la nota vuota si aggiunge alla stessa segnalazione, come un'altra inquadratura.
- **Prima persona**: guardando in basso il corpo non si piega più. L'arco si vede nella mano sinistra e non attraversa lo schermo quando ti fermi.
- **La bisaccia** resta attaccata alla schiena in ogni movimento.
- **La sfera di luce** illumina di più, ti sta davanti e resta accesa dopo aver ricaricato la partita.
- **Spiaggia del risveglio**: gli oggetti dei rottami non compaiono e spariscono più sotto gli occhi.
- **Nemici bloccati**: i nemici fermi contro un ostacolo lo aggirano; se inseguono e non li vedi passano oltre, di pattuglia accorciano il giro e tornano indietro.
- **Oggetti tornati**: i rottami della spiaggia (con la bisaccia), due lampioni e un carretto, persi per un difetto di «Annulla ultimo» in F4.
- **Oggetti spostati**: il carretto dietro il forno non tocca più la finestra, e le botti non stanno più sulla scala della casa del porticciolo.

### Edifici e arredi (segnalazioni della beta v0.0.63, ADR 0060)

- **Finestre vere** in tutte le case del paese: il vano è aperto nel muro, dentro c'è un vetro che si alza con E e, col vetro alzato, si chiudono e aprono gli scuri anche da dentro, come nella casetta del Viandante. Da fuori gli scuri si usano come prima.
- **Vetro più naturale**, quasi incolore, liscio e riflettente: nelle case, nella casetta del Viandante (prima azzurrino e lattiginoso) e nel faro.
- **Focolari con la bocca vera**: stipiti, cappa, ceppi e, quando il fuoco è acceso, la fiamma viva che tremola dentro.
- **Scale delle mura a L**: un pianerottolo in fondo e qualche gradino perpendicolare al muro, verso il paese; prima la scala partiva contro il muro e ci si saliva solo di lato.
- **Faro**: la prima rampa sale dal fronte verso il fondo e la chiocciola non le sta più sopra; in cima la scala arriva davanti all'uscita della lanterna, che si è spostata a sinistra.
- **Pozzo** chiuso su tutti i lati, con l'acqua limpida sotto il bordo; la **pozza del risveglio** ha un bordo di pietre senza varchi e l'acqua trasparente.
- **Stalla della fattoria**: al posto del pannello di legno c'è un portone a due battenti che si apre verso fuori.
- **Forno**: la scala per il sottotetto non fa più sbattere la testa e si sale; la bocca del forno guarda il centro della stanza. Anche nelle case piccole in cima alla scala del sottotetto si scende senza incastrarsi.
- **Casa dell'arcere**: la rastrelliera degli archi poggia a terra, contro la parete di sinistra, lontano dalla porta. Nel sottotetto delle case non c'è più la fessura verso il cielo sopra la scala.
- **Mercato**: i tendoni hanno spessore e una mantovana sul davanti, e di profilo non spariscono.
- **Reti da pesca** sulla spiaggia del molo: ora fermano il passo.
- Porte, imposte e vetri fermi non vengono ricalcolati a ogni fotogramma.

### Mare, suoni ed editor F4 (segnalazioni della beta v0.0.63, ADR 0061)

- **Il mare al tramonto** (beta v0.0.63, n. 22; ADR 0061): sole e luna scendono dietro la linea del mare invece di passarle davanti, e il mare diventa opaco allontanandosi. Il fondale si vede solo vicino a te, fino a una decina di metri. Sparisce la fascia chiara sull'orizzonte: il mare prendeva la luce del fondale che aveva sotto, e oltre l'isola, dove sotto non c'è nulla, una luce sbagliata. Ora si vedono le sue onde vere. È il primo shader del gioco (`assets/shaders/distance_fade.wesl`).
- **Passi sull'erba** (n. 26): nel fossato erboso fuori dalle mura, più basso del livello del mare, i passi suonavano d'acqua; ora l'acqua si sente solo sul mare vero.
- **Brusio del mercato** (n. 35): in piazza si sente «Vita tra i banchi», in ciclo senza stacchi, al posto del mormorio sintetico (audio generato con l'IA di Google: vedi [CREDITS.md](CREDITS.md); prima era indicato per errore come una registrazione dell'autore). Sale e scende come prima con la distanza, l'ora e la pioggia.
- **Editor dei piazzamenti (F4)** (n. 39 e 40):
  - «Annulla ultimo» toglieva l'ultimo oggetto dell'elenco (anche la casa del giocatore); ora **Annulla** e **Ripeti** tornano indietro e avanti fra le modifiche, senza limite di passi, con **Ctrl+Z**, **Ctrl+Y** o Ctrl+Maiusc+Z e con i pulsanti del pannello;
  - il mirino colpisce anche i modelli veri e non solo il terreno; fra più oggetti vicini **Tab** o la **rotella** passano al successivo;
  - nell'elenco c'è la **ricerca** per id, tipo o nota, e **Vai e seleziona** porta la camera davanti all'oggetto;
  - **camera libera** con **F6** (solo in F4): vola staccata dal personaggio, che resta fermo, per arrivare vicino agli oggetti.

## v0.0.66.0 — Gioco più leggero e schede video integrate (2026-11-16)

- **Risoluzione della scena** (ADR 0058): nel menu Esc → Grafica si può disegnare il mondo al 100%, 75% o 50% della risoluzione dello schermo e poi ingrandirlo; interfaccia, mappa e foto restano nitide. Il preset **Integrata** parte al 75%: sull'Arc integrata Intel da 25 a 31 fotogrammi al secondo a 1080p e da 36 a 41 a 720p. Alta, Media e Bassa restano al 100% e non cambiano.
- **Schede video integrate** (ADR 0057):
  - al primo avvio su una scheda integrata Intel o AMD, o senza scheda video, il gioco sceglie da solo il preset grafico **Integrata**: ombre minime, niente effetti, meno erba e texture a metà risoluzione;
  - chi ha già scelto la grafica dal menu la ritrova com'era, e su una scheda dedicata non cambia nulla;
  - sull'Arc integrata Intel (Core Ultra 9 285K) da 11–16 a 25–36 fotogrammi al secondo (1080p e 720p), senza scatti e con un terzo della RAM;
  - nel menu Esc → Grafica ci sono il preset nuovo, le ombre di stufa, lumi e lanterne, la distanza di erba e fiori e le texture ridotte.
- **Gioco più leggero** (ADR 0056), senza cambiare nulla di quello che si vede e si gioca. Sui 53 copioni di prova:
  - circa il 19% di fotogrammi al secondo in più in media (da 46 a 55);
  - il copione più pesante passa da 21 a 29;
  - il 17% di RAM in meno e il 12% di memoria video in meno;
  - il cambio di regione (isola ↔ continente) si blocca per 0,3 secondi invece di 0,6–0,9.
- La generazione del mondo all'avvio usa tutti i core: terreno, natura, edifici e cielo.
- Terreno, texture e mesh restano solo sulla scheda video; gli strati del terreno non copiano più tutta la griglia.
- Luci, materiali e particelle si aggiornano solo quando cambiano; lampioni, stufa e lume spenti non calcolano le ombre.
- Nel log i movimenti del mouse non compaiono più (sono a livello `debug`).

## v0.0.65.0 — Isola, Prologo e traversata completi: ricompense, scene, eventi, l'approdo e le rifiniture (2026-11-15)

- **Cinque luoghi nuovi sulla mappa** (ADR 0055): il Faro, il Porticciolo, il Laghetto, il Ponte sul ruscello e il Poggio del Naufrago si scoprono avvicinandosi e poi si raggiungono col viaggio veloce.
- **La legnaia e la porticina**: dietro la chiesa, contro le mura a sud-ovest, c'è una legnaia con le cataste e una scaletta, e nel muro una piccola porta. La sera Pietro ci va di nascosto: seguilo senza farti vedere e ne scoprirai il segreto.
- **Apnea dei Pescatori di Perle**, il talento attivo del Nuoto: in acqua profonda, tenendo premuto Ctrl, ti immergi fino al fondale. Il fiato è contato (una barra compare sopra la vita) e al largo della spiaggia del relitto c'è una cassa sommersa da aprire.
- **Le carte nelle tasche**: con le Dita di Mercurio, insieme alle monete, sfili anche il biglietto di Gino per Marta, il profilo di cuoio della Guardia Gino o il taccuino di poesie della Guardia Mario. Leggerli ne rivela il segreto.
- **Si parte d'estate**: l'ultima missione del Prologo porta il calendario al 21 giugno, come vuole la trama.
- **Correzione**: l'avviso di una pedinata scoperta diceva sempre «si è accorta di te», anche per un uomo.
- **La traversata** (ADR 0054): chi passa per la via sotto il mare sbuca da un'antica fonte di pietra a gradoni tra le radici di una quercia gigante, a pochi passi dall'Approdo delle Brume; la barca attracca al molo. La via sotto il mare ora si prende davvero, in tutti e due i sensi: in fondo ai gradini oltre la Porta Sommersa, e nella fonte sul continente per tornare sull'isola. **I compagni partono con te**: Silvia o Dino vengono sul continente e, congedati, ti aspettano all'approdo.
- **Gli eventi dell'isola si vedono** (ADR 0053): la cassa del relitto sulla spiaggia, la bottiglia verde (con il suo messaggio), il tronco cavo con le farfalle, il lampione che pulsa d'azzurro sotto la pioggia, la mela da lasciare alla guardia che batte i denti nella notte di neve; e da guardare, la scintilla azzurra in cima alla torre, il serpente di luce sui gradoni della grotta all'alba e la nave fantasma che passa nella nebbia.
- La **cassa del relitto** (ora sulla sabbia) e il **tronco cavo** sono mobili veri da aprire; il **lampione azzurro ronza**; la scintilla, il serpente di luce e la nave contano solo se li guardi; il **pedaggio del ponte torna ogni settimana**.
- **Scene delle secondarie** (ADR 0052): Dino ti aspetta fuori da Porta Sud per un duello amichevole e, al tramonto, ferma con te due predoni sulla strada del Sud sotto gli occhi di Aldo; nella Croce delle Quattro Ronde si sale in cima al campanile a mezzogiorno e si scopre la Camera di Risonanza; dopo la Prova dell'Arco Silvia ti porta all'imbocco della grotta, dove ritrovi il bracciale del suo maestro, e promette di venire con te al nord; se hai completato il Cantiere, il giorno della partenza tutto il paese scende al molo a salutarti.
- **Altre scene delle secondarie**: la **Camera di Risonanza** sotto il pozzo si visita davvero (una grata accanto al pozzo si apre su una scala a chiocciola); sulla strada del Sud **Dino e Aldo combattono** con te; al **mulino** due predoni tengono Gino chiuso dentro, e il sacco di farina per Marta pesa davvero cinque chili; la **cena dell'anfora** ha gli ospiti davanti alla locanda e il pane di Marta; Don Anselmo ti dà una **chiave di rame** che apre il **quadro di rame** dietro la stufa del Viandante; con Ferruccio e Gino la tua casa diventa una **casa di pietra**.
- Nella **Camera di Risonanza** si tocca l'acqua della vasca: la stanza canta, il cavo di rame si accende e lascia una **lamina di rame** con la rotta verso nord. Alla **cena dell'anfora** c'è la tavola apparecchiata davanti alla locanda.
- I salvataggi della v0.0.64 ritrovano la tappa giusta delle missioni che hanno tappe nuove.
- **Ricompense uniche delle secondarie** (ADR 0051): la **Lanterna di Vetro di Tiro** (una luce da portare, si accende dalla barra), il **Mantello del Navigatore** (borseggiare e pedinare riesce meglio), i **Guanti Isolanti** (scasso più facile), l'**Arco Maestro** di Silvia (frecce più forti) e lo **Scudo dell'Orlo** (il miglior scudo dell'isola, più leggero). Dopo «Il Pane del Vento» Marta vende le focacce del forno.
- **Lo scudo appeso a Porta Nord** dà lo sconto da Ferruccio, come promesso dalla trama.
- **Correzione: Silvia ora dà le frecce** all'inizio della Prova dell'Arco (il nome dell'oggetto nel file non veniva riconosciuto).

## v0.0.64.0 — Il Prologo rifinito: compagni, segreti, eventi vivi, partenza, età e voci (2026-11-15)

- **Le battute del gioco hanno la voce** (ADR 0050): il saluto secondo la fama, il rifiuto di chi non ti parla, il grazie per un regalo, chi ti coglie a borseggiare, la guardia che ti multa, chi si accorge di essere pedinata, la lite di Tonio e Nina, il bandito del ponte e Lino il carrettiere. Ognuno con la sua voce (160 battute nuove, generate in locale con Piper). I testi sono in `assets/world/battute.txt`.
- **Pronuncia dei nomi**: un piccolo lessico (`assets/audio/voci/pronuncia.txt`) corregge come la voce legge Quipu, Ermes, Fontevivo e Calliope, anche nei dialoghi dal vivo con l'IA.
- **L'età si sente nei dialoghi** (ADR 0047): Gaspare e Don Anselmo parlano in modo diverso a un giovane, a un adulto e a una persona matura (nove battute nuove, con voce).
- **Ettore scende dal faro**: quando arrivi da Gaspare il guardiano del faro è lì al molo, ti saluta, e dopo che hai detto il tuo nome torna su.
- **Due talenti nuovi** (ADR 0049): la **Controparata di Atena** (dopo un colpo parato con lo scudo il fendente successivo fa il doppio) e le **Dita di Mercurio** (frugare nelle tasche dei nemici che non ti hanno visto, e sfilare la chiave di casa con le monete di un abitante: la chiave apre quella porta).
- **Mano del Mastro**: salendo in Costruire ogni tanto raccogli un pezzo di legname o di pietra in più.
- **La tua casa** (ADR 0042): un interruttore accanto alla porta comanda le luci, e il focolare lo accendi e lo spegni solo tu.
- **Correzione: i banditi in mischia ora colpiscono davvero.** Si fermavano appena fuori dalla portata del colpo, così quasi non facevano danno.
- **La Porta Sommersa si vede** (ADR 0048): in fondo al cunicolo della grotta c'è una lastra di pietra con fasce e un disco di rame. Quando le stele del laghetto risuonano, scende nel pavimento con un rombo e oltre si vedono gradini che spariscono in un'acqua azzurra.
- **La Sera delle Lanterne con la piazza piena**: la sera prima della partenza gli abitanti lasciano le loro faccende e si radunano attorno al pozzo, girati verso il centro, e otto lanterne si accendono una a una. Alle 23:30 la festa finisce e tutti tornano a casa. Le guardie restano al loro turno.
- **Eventi con persone vere** (ADR 0046): al crepuscolo Lino il carrettiere ha la ruota nel fango sulla strada del nord, e mentre lo aiuti escono dal bosco due predoni; di giorno una pecora impigliata nei rovi ti segue fino al gregge, se la liberi; in tarda mattinata Tonio e Nina litigano a voce alta in piazza finché non fai da giudice.
- **La Croce delle Quattro Ronde** ora passa dal dialogo con le quattro guardie di ronda, ognuna nel suo turno.
- **Un luogo è esplorato del tutto** solo quando hai visto anche ciò che vi accade (la scintilla sulla torre, l'alba sui gradoni…).
- **Correzioni**: pecore, mucche e galline restavano ferme (il controllo degli ostacoli vedeva il loro stesso corpo); i banditi del pedaggio, uccisi, tornavano dopo qualche minuto.
- **Tre indizi nuovi** (ADR 0045): l'astrolabio spezzato nel baule di Beppe, le pagine antiche del Libro degli Approdi nel nuovo baule della sacrestia e il medaglione di Lauro nel baule in cima alla torre. Trovarli rivela il segreto di Beppe, di Don Anselmo e di Rosa.
- **Pedinare un abitante la sera**: Marta e Agnese, in certe ore della sera, vanno di nascosto in un posto legato al loro segreto. Seguile senza farti vedere fino all'arrivo e lo scoprirai; se ti notano, per quel giorno non c'è niente da fare.
- **La fama conta di più**: con una fama pessima chi tiene all'onestà o alla pietà non ti rivolge la parola, e le guardie notano un borseggio da più lontano e multano di più; con una fama ottima chiudono un occhio.
- **Compagni completi** (ADR 0049): Silvia e Guardia Dino ora prendono colpi dai nemici (anche frecce mirate a loro), dicono quando sono allo stremo e, senza forze, tornano a casa a curarsi fino al giorno dopo. Lontani dai colpi si riprendono. La loro vita si vede in una barra sopra quella della magia.
- **Il compagno resta nel salvataggio**: dopo un caricamento chi ti seguiva è ancora con te, con la vita che aveva; anche chi è ferito resta a casa.
- **Battute con voce dei compagni**: accettare, tornare a casa, chiedere aiuto e ritirarsi hanno ognuna la sua battuta, detta con la voce del personaggio (in locale con Piper). I testi sono in `assets/world/compagni.txt`.
- **Correzione: i salvataggi della v0.0.62 ritrovano la tappa giusta delle missioni.** Le tappe nuove del risveglio, di Agnese e delle stele spostavano gli indici: chi aveva salvato a metà di «Il Nome sulla Sabbia», «Le Voci delle Pietre Antiche» o «Sotto l'Arco dei Sei Gradoni» ricaricava la partita su una tappa sbagliata. Ora al caricamento ogni tappa torna al suo posto (una volta sola).

## v0.0.63.0 — Il Prologo completo: risveglio, scelte, segreti, mondo vivo, partenza e voci (2026-11-14)

- **Le voci del Prologo** (ADR 0050): tutte le battute delle missioni, delle secondarie, degli eventi e delle confidenze degli abitanti ora si sentono, ognuna con la voce del suo personaggio (221 battute, generate in locale con Piper).
- **Suoni**: gli incantesimi, l'anello di ferro centrato nella Prova dell'Arco, i perni e la serratura che cede.
- **Correzione: alle guardie di ronda si può parlare.** Continuavano a camminare e uscivano subito dalla portata del dialogo; ora si fermano e si voltano quando ti avvicini.

- **Armature** (ADR 0049): dal fabbro l'armatura di cuoio, la cotta di maglia e l'armatura a piastre (meno danno subito, più peso; quella a piastre rallenta un poco). Si indossano dalla barra o dall'inventario, e incassare colpi con l'armatura allena l'abilità Armatura.
- **Talenti attivi**, dal grado 30: lo **Scatto di Ermes** (Atletica, tasto `X`, un balzo rapido in avanti) e il **Disarmo di Grazia** (Lama: un nemico ferito gravemente in mischia si arrende e se ne va).
- **Compagni**: Silvia (dopo la Prova dell'Arco) e Guardia Dino (dopo la sua missione), o chi dei due ti ha confidato il suo segreto, possono venire con te: ti seguono e colpiscono i nemici vicini. Nel dialogo, «Vieni con me» e «Torna pure a casa».
- **Il letto di casa**: nella tua casa, `R` vicino al letto fa dormire fino al mattino; vita, vigore e magia tornano pieni.
- **L'Accordo**: Agnese insegna gli incantesimi avanzati (missione secondaria nuova, in tutto sono 18), e c'è il sesto incantesimo, **Calma**, che placa i nemici vicini per mezzo minuto.

- **Il tempo della storia** (ADR 0048): le missioni principali fanno avanzare il calendario e il meteo della scena. Il Prologo va dall'equinozio di marzo all'inizio dell'estate (ADR 0055), e la discesa nella grotta avviene sotto la pioggia.
- **Le Voci delle Pietre Antiche**: Agnese riconosce la pietra del santuario, e in cima alla torre trovi il **Disco di Tiro**.
- **Sotto l'Arco dei Sei Gradoni**: nel laghetto sotterraneo un incantesimo fa risuonare le quattro stele. In fondo al cunicolo trovi il **Quipu Maestro**, e la **Porta Sommersa** è aperta.
- **Oltre il Velo del Nord**: alla Sera delle Lanterne chi hai aiutato ti porta un dono. Prima dell'alba scegli come partire: **la via del mare** con la barca di Gaspare (al timone, se ti ha confidato il suo segreto) o **la via delle profondità**, per la Porta Sommersa. La partenza è raccontata, e poi sei sul continente.

- **Il risveglio sulla spiaggia** (ADR 0047): una partita nuova non ha più la schermata di creazione. Ti svegli tra i rottami senza nome: nella pozza d'acqua ferma fra le rocce scopri la tua **età** (giovane, adulto o maturo, novità che segna appena le statistiche); tra i rottami, la prima cosa che raccogli rivela la tua **indole** (sbarra di ferro, arco spezzato, rotolo di nodi o borsa di monete), che puoi accettare o sostituire scegliendo tu i tuoi punti; e il **nome** lo dici a Gaspare, che da quel momento ti chiama così. La cartella dei salvataggi prende il tuo nome.

- **Voci sui luoghi** (ADR 0046): alcuni abitanti, la prima volta che ci parli, nominano un luogo che non conosci; sulla mappa compare con un «?» finché non ci arrivi.
- **Luoghi esplorati**: sulla mappa un luogo scoperto prende la spunta ✓ quando hai aperto ogni mobile e non ci sono più nemici.
- **Il bottino torna**: nei luoghi fuori dalle mura, una notte a caso, i mobili svuotati si riempiono di nuovo.
- **Casse delle mareggiate**: quattro bauli col lucchetto di bronzo sulle spiagge, senza padrone: si scassinano senza pesare sul karma (forzare un baule in una casa invece pesa).
- **Il pedaggio del ponte**: al tramonto e di notte, due banditi sbarrano il ponte sul ruscello. Puoi pagare, sfidarli o, con molto Carisma, mandarli via con le parole.

- **I segreti sbloccano qualcosa** (ADR 0045): chi ti confida il suo segreto ti dà anche un oggetto (la Mappa delle Secche di Gaspare, le focacce di Marta, il bulbo di Luce Viva di Carlo, la chiave di rame di Pietro…) o un aiuto che servirà più avanti (Gaspare timoniere, Silvia compagna, il Rito del Nome di Don Anselmo…).
- **La via degli indizi**: al faro, al mulino, alla locanda e dall'arciera, nel primo mobile, c'è un quaderno o una lettera. Leggerlo ti fa conoscere il segreto del suo proprietario anche se non siete ancora amici.
- **Ognuno ha i suoi valori**: Don Anselmo apprezza la pietà, Ferruccio il lavoro e il coraggio, Tonio l'onestà, Silvia il coraggio e l'esplorazione… Quello che fai cambia la fiducia di chi ci tiene, nel bene e nel male.
- **Le guardie vedono**: se ti colgono a borseggiare vicino a una guardia, anche lei ti multa e si fida meno.
- **La fama nei saluti**: con il cuore molto leggero (o molto pesante) chi non ti conosce bene ti saluta di conseguenza.

- **Oggetti di trama** (ADR 0044): la tavoletta del ladro, la Moneta Madre, il campanaccio, la bussola di Lauro, le piastrine dei banditi, la chiave di rame, le mappe e gli altri ricordi del Prologo sono oggetti veri, nella nuova categoria «Ricordi» dell'inventario. L'Amuleto Piuma si indossa (+5 kg), la Focaccia del Navigante si mangia.
- **Scelte nelle missioni secondarie**: lo scudo di Ferruccio si tiene o si appende sopra Porta Nord; le piastrine dei banditi si portano al rito di Don Anselmo (e da allora i banditi non tornano più) o si vendono ad Aldo per la taglia; Agnese prepara l'infuso del sogno (+1 Saggezza) o della memoria (+1 Intelligenza); per la scatola di Beppe ci sono tre risposte; la bussola si rende a Rosa o si porta a nord. Ogni scelta pesa su karma e fiducia.
- Lo scasso per Guardia Carlo vale solo per i tre bauli della caserma.

## v0.0.62.0 — L'isola si completa: storia, missioni, abilità, karma, magia e casa (2026-11-14)

- **Correzione: la visuale non girava col mouse a schermo intero** su alcuni PC (con Wayland, anche tramite XWayland, e su macOS): con il cursore bloccato il gioco leggeva la posizione del cursore, che lì non cambia più. Ora, a cursore catturato, legge il movimento del mouse vero e proprio; a finestra resta come prima.
- **Correzione: in prima persona si vedeva l'interno della testa.** La camera stava all'altezza del collo e, con le animazioni (soprattutto correndo), la testa le finiva davanti. Ora è all'altezza degli occhi e in prima persona testa e capelli non si disegnano; guardando in basso il corpo si vede ancora.
- **La Prova dell'Arco** (ADR 0043): oltre il ponte di legno sul ruscello pendono tre anelli di ferro, uno vicino, uno a mezza strada e uno lontano. Centrali con tre frecce di fila, in quest'ordine; un tiro a vuoto fa ricominciare dal primo. È la missione secondaria nuova di Silvia (in tutto sono 17).
- **La tua casa** (ADR 0042): a sud-ovest del paese, fuori dalle mura, c'è un terreno segnato da quattro paletti, il Poggio del Naufrago. Con il tasto `R` spacchi la pietra all'affioramento e tagli il legname alla catasta al margine del bosco (serve un'ascia); sempre con `R`, sul terreno, posi prima le fondamenta (10 pietre) e poi alzi la casa (16 tronchi e 6 pietre). La casa finita è un edificio vero: ci entri, e i suoi mobili vuoti sono il tuo deposito. Si salva con la partita.
- **Missione secondaria nuova**: Un Tetto tra gli Ulivi e il Mare (Beppe e il Viandante). In tutto sono 16.
- L'incantesimo scelto ora si legge a sinistra della barra della magia.
- **Incantesimi** (ADR 0041): la magia ora si spende. `Z` sceglie l'incantesimo, `Q` lo lancia. Sfera di luce (un lume che ti segue), Dardo di Luce Viva (un colpo verso il mirino), Soffio di cura, Passo leggero (15 kg in più per due minuti), Scudo etereo (metà danno per venti secondi). I primi due si conoscono da subito, gli altri arrivano ai gradi 5, 10 e 15 di Magie, che cresce lanciandoli. Intelligenza rafforza il dardo, Saggezza la cura.
- **Karma** (ADR 0040), «la Bilancia di Ma'at»: quello che fai pesa. Risparmiare il ladro, restituire le monete, compiere missioni e fare un dono di nascosto alleggeriscono il cuore; rubare, tenersi monete non tue o dividere l'oro col ladro lo appesantiscono. Ogni variazione compare a schermo col suo motivo, e i prezzi dei negozi la seguono.
- **Fiducia degli abitanti**: ognuno dei 26 abitanti dell'isola ti conosce a modo suo, da Sconosciuto ad Anima affine. Cresce parlandogli ogni giorno, con un regalo gradito (tasto `G`, di fronte a lui), comprando da lui e aiutandolo nelle missioni; crolla se ti coglie a borseggiarlo. Un venditore amico fa lo sconto.
- **Segreti**: ogni abitante ne custodisce uno e lo confida a chi è diventato suo amico (prima, a chi ha Carisma, Saggezza o Intelligenza alti). Dopo la confidenza può parlarne anche nella chat con l'IA locale. Testi in `assets/world/segreti.txt`.
- **Diario**: nuova scheda «Volti e segreti» con la bilancia, gli abitanti incontrati, il legame con ciascuno e i segreti scoperti.
- **Vigore e magia** (ADR 0039): due riserve nuove accanto alla vita. Il vigore cala correndo, saltando e colpendo e torna da solo dopo un attimo di respiro; a zero si resta senza fiato e non si corre finché non se ne recupera un quarto. La magia è la riserva per gli incantesimi che verranno. Costituzione e Agilità alzano il vigore, Intelligenza e Saggezza la magia.
- **Barre nuove**: magia a sinistra, vita al centro e vigore a destra, subito sopra la barra degli oggetti e nello stile dei pannelli (fondo scuro, bordo d'oro, nome e valori). La vecchia barra della vita nell'angolo non c'è più.
- **Scasso**: i bauli sono chiusi a chiave finché non li apri una prima volta. Con un **grimaldello** (da Ferruccio, 6 monete) si gioca il gioco dei perni: ferma l'ago sulla tacca d'oro, una volta per perno. Uno sbaglio fa ricadere un perno e può spezzare il grimaldello; con la pratica la tacca si allarga.
- **Borseggio**: alle spalle di un abitante, `F` gli sfila qualche moneta e `G` gliene infila cinque di nascosto. Se se ne accorge: multa e tasche chiuse fino al giorno dopo.
- **Missione secondaria nuova**: Il Baule Senza Chiave e la Mano Leggera (Ferruccio, Guardia Carlo, Osvaldo). In tutto sono 15.
- **Abilità che crescono con l'uso e livelli** (ADR 0038): correre, saltare, nuotare, portare peso, colpire, parare con lo scudo, tirare con l'arco, passare inosservati, bere pozioni, parlare, comprare, scoprire luoghi e frugare nei mobili allenano ciascuno la propria abilità (grado da 1 a 100). Ogni grado e ogni missione compiuta fanno avanzare il **livello**: a ogni livello un punto statistica, un Nodo d'Oro e 5 punti di vita. Con un Nodo d'Oro, ai gradi 15, 30, 50, 75 e 100, si attiva un rango del **talento** dell'abilità (corsa più veloce, salto più alto, più portata, più danno, prezzi più bassi…). Tutto nel pannello del personaggio (C) e nel salvataggio. Shell: `abilita`, `livello`, `talento`.
- **Luoghi scoperti e viaggio veloce** (ADR 0037): un luogo compare sulla mappa quando ci arrivi; da allora un clic sul suo nome nella mappa ti ci riporta (non con un nemico alle calcagna). Vale sull'isola e sul continente e si salva con la partita. Shell: `veloce <luogo>`.
- **Undici eventi casuali** sull'isola, legati a luogo, ora e meteo: il relitto della mareggiata, il carretto nella nebbia, il fuoco sulla torre, la pecora smarrita, il serpente di luce all'alba sulla grotta, il lampione che ronza sotto la pioggia, la disputa del mercato, il sentiero delle farfalle, la nave fantasma nella nebbia, la ronda infreddolita nella neve, il messaggio nella bottiglia.
- **Altre tre missioni secondarie**: L'Armatura Lucida di Guardia Dino, La Croce delle Quattro Ronde (si sale sui quattro lati delle mura), Il Cantiere di Fontevivo (dopo la grotta, per chi ha aiutato almeno quattro abitanti). In tutto sono 14.
- **Undici missioni secondarie sull'isola** (ADR 0036), proposte dagli abitanti quando ci parli: Il Pane del Vento (Marta e Gino), La Luce che Risponde nella Nebbia (Ettore), Lo Scudo dell'Orlo Spezzato (Ferruccio), Tre Nomi per le Ombre (Don Anselmo), Il Pascolo del Sole (Ida), L'Anfora dei Cent'Anni (Osvaldo), Il Compleanno di Pietro, Il Sogno della Farfalla (Agnese e Rosa), La Promessa sulla Torre Antica (Rosa), Il Segreto della Porpora (Nina), I Fili Sotto le Pietre (Ferruccio e il Viandante). Entrano nel diario quando te le propongono; alcune chiedono oggetti, un'ora precisa o un campo liberato dai nemici. Testi in `assets/quests/prologo/secondarie.txt`.
- **I bivi di «Denaro Rubato»** (ADR 0035): se ti avvicini al ladro senz'arma in pugno non attacca e gli si può parlare. Puoi farti ridare le monete e lasciarlo andare (ti ascolta se hai letto la sua tavoletta al campo, o se hai molto Carisma), dividere l'oro in segreto, oppure sfidarlo. Alla consegna puoi dare al Viandante tutte e dodici le monete o tenertene quattro. Chi risparmia il ladro e consegna tutto riceve la Moneta Madre. L'esito resta nel diario e nel salvataggio.
- **Storia principale del Prologo** (ADR 0034): quattro missioni nuove attorno a «Denaro Rubato». *Il Nome sulla Sabbia*: una partita nuova comincia sulla spiaggia a est del molo, tra i rottami; Gaspare ti soccorre e ti manda dal Viandante. *Le Voci delle Pietre Antiche*: il Viandante rivela il continente, poi Gino, le rovine, il santuario e la torre antica di notte. *Sotto l'Arco dei Sei Gradoni*: Don Anselmo e la discesa nella grotta fino al laghetto e al cunicolo. *Oltre il Velo del Nord*: Gaspare prepara la barca, la Sera delle Lanterne in piazza, la partenza prima dell'alba.
- **Il continente si apre con la storia**: Gaspare offre il passaggio solo dopo l'ultima missione del Prologo (dal continente si torna sempre).
- Le missioni sono scritte in `assets/quests/prologo/missioni.txt`, modificabile a mano; compaiono nel diario (J) e si salvano con la partita. Shell: `missioni [on|off]`, `missione <id> <tappa>`.
- Shell e pilota: un nome esatto vince su uno che lo contiene («gino» è il mugnaio, non la Guardia Gino).

## v0.0.61.0 — Continente del Nord: la Piana delle Brume e i suoi abitanti (2026-11-12)

- **Continente del Nord, primo passo** (ADR 0033): una seconda regione di 1.200 × 1.200 m, la Piana delle Brume dell'Atto I. Approdo delle Brume, bosco di querce e betulle, Grande Lago con isolotto, Rio delle Betulle, collina di Barnaba, Fontebruma (mura, due porte, piazza con la Fonte Grigia, locanda, fabbro, forno, chiesa, case) e i 16 luoghi della trama, con i sentieri che li collegano e i nomi sulla mappa. Nebbia e pioggia sottile di base.
- **Viaggio**: Gaspare, al porticciolo, porta in barca al continente e riporta indietro dall'approdo; il personaggio conserva inventario, quest, data e ora, e ogni regione ricorda com'era stata lasciata (anche nei salvataggi). Shell: `regione <isola|nord>`.
- Luoghi nuovi: arco di pietra, carbonaie, palafitte. Vegetazione del continente piantata a zone attorno al giocatore.
- **Abitanti del continente**: i 12 di Fontebruma (l'Anziano Vieri, Dalia la locandiera, Brando, Mirta, Corrado, Luce, Sereno, il Capitano Dario e le guardie Greta, Tancredi e Vespero), Olmo al lago, l'eremita Nereo, le tre famiglie isolate (Giona, Ada e Milo; Rocco e Brenno; Tullio, Sira e Nonna Calliope) e Barnaba sulla collina. Ognuno ha casa, letto, orari, saluti con la voce e una personalità per l'IA locale presa dalla trama; Mirta, Corrado e Sereno vendono. Missioni ed eventi arrivano nei prossimi passi.

## v0.0.60.0 — Beta test: audio posizionale, passi sull'erba, voci, camera e gronde (2026-11-12)

- **Passi sull'erba**: un fruscio leggero di steli invece di un tonfo sordo più forte dei passi sulla pietra.
- **Audio posizionale** (ADR 0032): campane, voci, uccelli, gabbiani, pesci e tuoni si sentono dalla parte da cui arrivano; le voci seguono chi parla.
- Pilota: segnala gli intoppi (frame oltre i 100 ms) con il comando in corso, nel log e nel rapporto.
- **Voci**: non gracchiano più a volume pieno (prima superavano il massimo); mentre un personaggio parla la musica si abbassa un po' di più.
- **Camera**: non entra più nelle gronde dei tetti girando attorno al giocatore; le falde di case, chiesa e pozzo la fermano come i muri.

## v0.0.59.0 — Beta test: prove automatiche fino a 4K, meteo, interfaccia, insegne (2026-11-11)

- **Insegne**: le targhe di arciere, fabbro, forno e locanda mostrano il nome della bottega invece di un rettangolo vuoto.
- **Pioggia e neve**: niente più gocce come lunghe barre e fiocchi come grossi quadrati davanti alla camera; i fiocchi sono tondi. La nevicata è molto più fitta: pioggia e neve cadono soprattutto davanti alla camera (prima quasi tutte dietro o di lato) e restano piene anche girandosi di colpo.
- **Scala dell'interfaccia**: a 1440p e 4K l'interfaccia si ingrandisce da sola (×1,33 e ×2) invece di restare minuscola; nelle impostazioni (Gioco → Scala interfaccia) si sceglie Automatica o 75–200%. Targhette, fumetti e mappa restano al loro posto.
- **Meteo, ombre**: col cielo coperto (pioggia, temporale, nebbia, neve) il sole non proietta più ombre nette: la luce diretta quasi sparisce e quella del cielo diventa diffusa. Col nuvoloso le ombre sono tenui. Il sereno non cambia.
- **Sottotetti**: la rampa finiva contro il muretto e in soffitta non si saliva; ora finisce prima e c'è il percorso fino in cima.
- **Caserma**: due brande nel sottotetto per Livio e Mario, le ronde della notte.
- **IA locale, prima risposta lenta**: il modello si carica con lo stesso contesto piccolo della chat (3072 token). Prima poteva caricarsi col contesto predefinito di Ollama (enorme se configurato a 256k): 9,2 GB invece di 3,3, quasi tutti sul processore, e la chat non rispondeva in 150 s. Il caricamento anticipato avviene solo sotto il pilota automatico; nel gioco normale il modello si carica alla prima richiesta e, dopo la prima risposta (o il primo errore), il log dice quanta parte sta sulla scheda video e avvisa se una parte va sul processore. Il modello resta in memoria 10 minuti dopo l'ultima richiesta (prima 2).
- **IA locale**: la prima risposta può richiedere fino a 150 s (prima 40 s, e la chat si arrendeva); il messaggio d'errore nomina l'abitante giusto invece del Viandante.
- **Inventario**: le monete si contano a parte («Oggetti: 4   Monete: 30»).
- **Targhette degli abitanti**: quando due si sovrapporrebbero, quella più lontana sale sopra l'altra.
- **Modalità senza finestra** (`PLANET_ONE_HEADLESS=1`, ora il modo di base di `beta_check.sh`): la camera disegna in un'immagine, per le prove anche quando lo schermo non c'è; `PLANET_ONE_GFX=basso|medio|alto` per le prove.
- **Prove a più risoluzioni**: `beta_check.sh --risoluzioni giro|tutte|720p|1080p|1440p|4k|LxA`. Di base ogni copione gira a una risoluzione standard diversa, a rotazione (720p, 1080p, 1440p, 4K); `tutte` li prova a tutte e quattro. Le risoluzioni che non stanno sul monitor girano senza finestra, alla misura esatta. Il rapporto ha le colonne Risoluzione, FPS medio e 1% peggiore; il pilota scrive in `RAPPORTO.txt` la risoluzione vera della finestra e gli FPS (un campione al secondo).
- **Prove che non disturbano**: `beta_check.sh` di base gira senza finestra (nessun input da tastiera, mouse o gamepad; i gamepad sono spenti nella modalità senza finestra) e con l'audio in una scheda virtuale di PulseAudio, a casse mute; il comando `registra` registra quella. `--con-finestra` e `--con-casse` tornano come prima. Foto di riferimento rifatte senza finestra per tutti i copioni; `meteo` e `scuri-casetta` inquadrano meglio, `quest-completa` raccoglie le monete a griglia.
- Shell: `volume <musica|ambiente|voci> <0-100>` (non salvato), utile per ascoltare gli effetti senza musica.
- Pilota: `camera <yaw> <pitch> [distanza]`, `ruota`, `prima-persona`, `giro-foto <nome> <n>` (foto tutt'attorno); `registra <nome>`/`ferma` (audio degli altoparlanti in WAV, Linux) e `scripts/ascolta.py` (volume, saturazione, silenzi, eventi, spettrogramma, parlato con whisper.cpp locale); `guarda <nome> <distanza>` mira a metà facciata degli edifici; `compra`, `prendi`, `chiudi`, `mira <oggetto>`, `di <frase>`; il `dump` mostra negozio, mobile aperto e chat. Nuovi copioni `negozi-mobili`, `interfaccia`, `ia-locale`, `edifici`.

## v0.0.58.0 — Beta test: ronde, nuoto, banditi (2026-11-11)

- Banditi: uccisi nei primi 40 s di gioco ricomparivano subito; ora il popolamento iniziale avviene una volta per scena e chi muore torna solo di notte.
- Shell: `dai` accetta singolare e plurale (`dai freccia`).
- **Ronde sulle mura con i turni**: Gino (6-14), Ivo (14-22), Livio e Mario (22-6). A fine turno entrano nella torre più vicina e vanno a riposare; ce n'è sempre almeno una di pattuglia. **Ettore** lavora di notte al faro (17→7) e dorme di giorno. Gli orari possono superare la mezzanotte (`orari: 17 31 31`).
- **Nuoto**: fermi si sta a galla dritti, nuotando il corpo si distende sull'acqua invece di restare in piedi.
- Pilota: `tieni <tasto> <s>` (non blocca il copione); i copioni possono chiedere variabili con `# env: CHIAVE=valore`; il `dump` elenca tutti gli abitanti (fase, nascosto, percorso); nuovi copioni `movimento`, `combattimento`, `salvataggi`, `meteo`, `vita-paese`.

## v0.0.57.0 — Beta test: bug bloccanti (2026-11-11)

- **Morte unica**: qualunque causa porti la vita a zero (contatto, frecce, caduta) il giocatore rinasce allo spawn con la vita piena, 2 s di invulnerabilità e la scritta «Sei svenuto…»; inventario e monete restano. Prima le frecce potevano portare la vita sotto zero senza morte, e da lì il giocatore non moriva più.
- **Rete sotto il mondo**: chi finisce sotto il terreno senza un pavimento sotto i piedi viene riportato in superficie (log `[RETE]`). Le gallerie della grotta non sono toccate.
- **Grotta**: l'imbocco delle gallerie era **impraticabile**: il terreno attraversava la discesa e dalla camera non si passava (la prova di camminata non aveva il terreno). Ora il terreno ha un buco all'imbocco. Chiuso anche un varco nel pavimento verso il laghetto.
- **Viandante**: se ti avvicini interrompe il giro e torna al banco; al mattino apre gli scuri della casetta, che restano aperti fino a sera.
- Le frecce rispettano il trucco `invisibile`. Tolto l'avviso Bevy B0004 (la stufa della casetta).
- Prove: le partite automatiche nascono a finestra, quindi `PLANET_ONE_SIZE` ora vale davvero; avviso se `PLANET_ONE_DATE` non è valida; `scegli` accetta anche il testo; campo `prop:<id>:<campo>`; nuovi copioni `grotta`, `scuri-casetta`, `fps`.

## v0.0.56.0 — Pilota automatico per il beta test (2026-11-10)

- **Pilota automatico** (beta test, ADR 0031): `PLANET_ONE_SCRIPT=copione.txt` gioca da solo (`vai`, `guarda`, `premi`, `avanza`, `scegli`, `foto`, `dump` in JSON, `verifica`, `attendi`, `mai`, `esci`); `scripts/beta_check.sh` esegue i copioni di `prove/` e scrive un rapporto. `PLANET_ONE_SPEED` accelera il tempo, `PLANET_ONE_DATA_DIR` isola salvataggi e impostazioni.
- **F12 «Segnala bug»**: schermo, stato, log e nota in una cartella.
- Shell: `vai`, `corri`, `dove`, `guarda`, `foto`, `dump`, `copione`, `quest <fase>`, `uccidi`, `vicino`, `fps`, `entita`.
- `PLANET_ONE_SIZE` (finestra fissa); `beta_check.sh` confronta le foto con `prove/riferimento/` (`--aggiorna` per rifarle).
- Correzione: `tp <abitante>` usava la posizione locale degli NPC figli di un edificio (il Viandante).
- Copioni in `prove/`: `quest-avvio`, `quest-completa`, `giro`, `f12` passano; `b1-frecce` e `b2-torre` falliscono di proposito e riproducono due bug da correggere (frecce che portano la vita sotto zero senza respawn; caduta sotto il terreno alla torre in rovina).
- Documenti: variabili di debug complete nel README, corsa 1,55×, il ladro non è più «un cubo rosso», `CLAUDE.md` cita i test automatici.

## v0.0.55.0 — Scuri degli abitanti e gallerie (2026-11-10)

- **Scuri**: ora li aprono e chiudono gli abitanti. Al mattino, appena si alzano, vanno alla finestra della loro stanza, fanno il gesto (clip `Interact`, nuova `Anim::Interact`) e gli scuri si aprono a metà gesto; la sera, prima di coricarsi, li chiudono. Le case senza abitanti restano a orario. Nel log: `[VILLAGERS] … apre/chiude gli scuri`.
- **Grotta**: dal fondo della camera si scende (rampa di 4 m) in gallerie sotto la collina: una sala del tesoro con falò, forziere, botte e cassa; un laghetto con stalagmiti; un cunicolo stretto (soffitto basso) che gira ad angolo e finisce in una nicchia con un secondo forziere e un falò. Il forziere ha un bottino migliore (monete, pozioni, a volte una spada lunga). La prova di camminata percorre tutte le gallerie.
- I falò sotterranei non fanno fumo (non ha dove uscire).
- Restano a orario i focolari delle case.

## v0.0.54.0 — Rifiniture di grotta, spada e salvataggio (2026-11-10)

- **Grotta**: fuori dall'arco c'è una rampa di pietra (circa 19°, 6,4 m) con un terrapieno a gradoni sotto, al posto del pendio ripido verso il mare; la prova di camminata ora parte da fuori.
- **Spada in corsa**: invece di sparire si porta sulla schiena (osso `spine_03`) mentre si trotta o si scatta e torna in mano appena ci si ferma. Provato a schermo con la nuova variabile `PLANET_ONE_ANIM=sprint|jog|walk`, che forza l'animazione del giocatore.
- **Salvataggio**: caricando una partita i focolari e gli scuri restano come salvati; l'orario li riscrive solo quando l'orologio avanza normalmente, non quando salta per il caricamento.

## v0.0.53.0 — Grotta e spada (2026-11-10)

- **Grotta**: ora ha un ingresso ad arco a gradoni, un corridoio di 6 m e una camera di 10 m sotto un cumulo di massi irregolari (prima era una stanzetta con tetto piramidale). La prova di camminata la percorre dall'ingresso al fondo.
- **Spada in corsa**: durante il trotto e lo scatto le braccia portano la mano vicino alla testa e l'arma ci finiva dentro; ora viene riposta (invisibile) finché si corre e riappare appena ci si ferma.
- Resta: la grotta non è davvero sottoterra (la mappa di altezza non ha cavità) e l'ingresso dà su un pendio ripido verso il mare. L'arma riposta non è disegnata sulla schiena.

## v0.0.52.0 — Focolari, scuri e scale (2026-11-10)

- **Focolari**: ogni focolare delle case ha lo stato acceso/spento (E davanti al fuoco), un bagliore tremolante e il fumo dal camino sopra segue il suo stato. Si accendono da soli al mattino e alla sera (o col freddo) e si spengono di giorno; il cambio d'ora ripristina l'orario.
- **Scuri**: gli abitanti li aprono al mattino (7:00) e li chiudono la sera (19:30) e col cielo molto coperto; il giocatore può comunque aprirli e chiuderli.
- **Scale delle mura**: il primo gradino partiva dentro la base di una torre o di un torrione del cancello, per cui scendendo si finiva contro il muro; ora la scala parte oltre (0,1–1,1 m), liberando l'imbocco. Il log scrive `[VILLAGGIO] scala da … a …`.
- **Tetti dei camminamenti**: non ho trovato buchi, sui camminamenti non ci sono tetti (solo sulle torri) e dalla diagnostica `PLANET_ONE_SCAN_WALLS=1` i soli «vuoti» sono i gradini bassi delle scale. Se ne vedi uno, servono le coordinate.

## v0.0.51.0 — Scuri e camini (2026-11-10)

- **Scuri apribili**: le finestre delle case del paese hanno due imposte incernierate che si aprono e chiudono con E, da fuori e da dentro (stesso meccanismo delle finestre del Viandante; lo stato è salvato). Di giorno partono aperte.
- **Camini**: nelle case con focolare il camino ora sale proprio dal focolare, incassato nel muro di fondo, fino sopra il tetto (prima era un moncone nel sottotetto, senza niente sotto); il fumo esce da lì.
- **Arredi**: l'armadio dei piani alti non si mette più davanti a una finestra.
- Nuova prova automatica: nessun ostacolo davanti alle finestre e camino sopra ogni focolare.
- Non ancora fatti: focolare acceso/spento con il fumo legato al suo stato e finestre aperte dagli abitanti.

## v0.0.50.1 — Avvio stabile (2026-11-10)

- **Correzione**: all'avvio il gioco poteva chiudersi con «Failed to get point light visible entities» (panic nel renderer di Bevy 0.20.1: `extract_lights` toglie le liste delle ombre alle luci non cambiate nel fotogramma). Ora le luci con ombre vengono segnate come cambiate a ogni fotogramma (`graphics::keep_shadow_lights_extracted`). Prima capitava in circa metà degli avvii in modalità dev, 0 su 6 dopo la correzione.

## v0.0.50.0 — Mura (2026-11-10)

- **Mura e torri d'angolo**: presso le torri restavano cunei vuoti a tutta altezza fra la testa del muro e la faccia della torre (visibili da fuori, p. es. a (-28,-8), (-20,27), (20,23), (30,3)). I tratti di muro, il parapetto e il cordolo ora si prolungano fino a entrare nella torre; verificato con il modello geometrico dell'anello (0 celle scoperte contro 109 prima).
- Nuova diagnostica `PLANET_ONE_SCAN_WALLS=1`: tira raggi contro le mura e dall'alto sul camminamento e scrive `[SCAN]` nel log.
- Non ancora fatti: scale delle mura rifatte a L e tetti dei camminamenti (da verificare con altri punti precisi).

## v0.0.49.0 — Tetti (2026-11-10)

- **Tetti delle case**: la falda parte oltre il muro e fra il bordo del muro e la falda restava una fessura (fino a mezzo metro) da cui si vedeva dentro; ora un listello di muro la chiude lungo i lati lunghi.
- Nuova prova automatica: dall'interno di ogni casa, a due quote, raggi verso l'alto devono sempre colpire il tetto.
- Restano da verificare a occhio le aperture delle mura presso le torri.

## v0.0.48.0 — Rifiniture (2026-11-10)

- **Guardie in ronda** si fermano anche mentre si chiacchiera con la IA (prima proseguivano e ci si allontanava).
- Le lance delle guardie sono impugnate più in basso e dritte, come un bastone d'arma.
- **Luce che attraversava i muri**: le luci interne degli edifici e le lanterne delle guardie vicine (entro 22 m) ora fanno ombra.
- **Case sepolte**: sul pendio un edificio non resta sepolto per più di 35 cm dal lato alto.
- Il camino sul fianco del tetto è spostato un metro verso l'interno.
- **Prima persona**: il corpo resta visibile (guardando in basso ci si vede) e la camera sta poco avanti agli occhi.

## v0.0.47.0 — Voci (2026-11-10)

### Voci
- **Le prime battute degli abitanti hanno la voce** (50 clip, generate in locale con Piper dalle frasi dei file `assets/ai/*.txt`), con voci maschili e femminili come da persona.
- **Arrivederci**: chiudendo il dialogo con «Arrivederci» o la chat con la IA, l'abitante saluta a voce, con uno di sei congedi maschili o femminili (12 clip in `assets/audio/voci/congedo/`).
- Nuovo `scripts/gen_voci_abitanti.py` per rifare i clip dopo aver cambiato le battute (solo Piper e ffmpeg locali, nessun servizio esterno).

## v0.0.46.0 — Interfaccia (2026-11-10)

### Interfaccia
- **Oggetti a terra**: quelli gettati dal giocatore mostrano la loro icona sopra, come nella barra rapida, sempre rivolta verso la camera.
- **Inventario (I)**: in alto c'è la barra rapida con i tasti 1–0. Si riordina trascinando un oggetto dall'elenco o da un tasto a un altro (scambia con quello occupato); il doppio clic su un oggetto lo mette nel primo tasto libero o, se è già nella barra, lo toglie; il doppio clic su un tasto lo svuota.
- **Contenitori**: **R** prende tutto, **Tab** chiude (oltre a E ed Esc).

## v0.0.45.0 — Personaggi e combattimento (2026-11-10)

### Nemici e personaggi
- **Nemici**: pattugliano a passo (non di corsa) e guardano dove vanno (il corpo non viene più ruotato due volte). Se vedono il giocatore, senza ostacoli in mezzo, entro 14 m smettono di pattugliare: da lontano tirano frecce, da vicino lo inseguono e colpiscono in mischia. Se si nasconde o è invisibile (shell) lo perdono.
- **Banditi**: uccisi non tornano dopo pochi secondi ma in una notte a caso, tra le 21:30 e le 4:30.
- Gli spiazzi del campo del ladro, dei banditi e delle rovine sono appianati: fuoco, casse e tende non restano sottoterra.
- **Camminata**: velocità di camminata e corsa ridotte (5 e 7,75 m/s) e animazioni meno vivaci.
- Chi dorme resta immobile nel letto, senza il passo a riposo.
- Le guardie tengono le lanterne riposte di giorno: compaiono soltanto al buio.
- **Dialoghi con la IA**: il prompt ora distingue chiaramente la battuta dell'abitante dalle tre opzioni, che sono sempre frasi del giocatore in prima persona.

## v0.0.44.0 — Suoni e acqua (2026-11-10)

### Suoni e acqua
- **Passi**: l'erba è un fruscio morbido con un tonfo sordo, il legno ha un tocco secco e risonante ben diverso, dentro gli edifici si cammina sempre sul legno; nei campi di grano e negli orti gli steli frusciano contro le gambe (nuova superficie).
- **Brusio del paese** rifatto: mormorio di folla fatto di soffio e voci smorzate, non più un ronzio elettronico.
- **Mare**: onde con salita, frangente e schiuma che si ritira, più brontolio grave; il mare si muove più in fretta e «respira». Nella mappa (M) è di nuovo blu pieno e senza nebbia.
- **Acqua dolce**: più liscia, senza brillantini; si cammina più piano e, dove è profonda (più di 1,25 m), si nuota (Spazio per salire); schizzo quando ci si entra e pesci che guizzano vicino al laghetto.
- **Mulino**: albero delle pale fuori dalla facciata, pale più alte della porta, tinta unita senza l'effetto a quadri da lontano.

## v0.0.43.0 — Scale e torri (2026-11-10)

### Scale e torri (ADR 0030)
- **Le scale si salgono davvero**: sotto i gradini visibili c'è ora una rampa liscia su cui si cammina (prima gli spigoli fra gradini di scatole facevano incastrare il giocatore). Vale per case, soffitte, faro, campanile e torre in rovina.
- **Fori nei solai** dove la testa arriverebbe nel solaio sopra le chiocciole (campanile, faro, torre in rovina), senza strisce sottili che fanno sbattere la testa.
- **Faro più largo** (pozzo da 2,3 m, corsia da 0,8 m) e lanterna in cima ingrandita per non occupare la scala.
- Nuova prova automatica (`walk_test.rs`): un giocatore vero, con la stessa fisica del gioco, sale i percorsi di tutte le case e le tre chiocciole; se resta incastrato il test lo dice e indica dove.

### Altre correzioni
- La campana del campanile è una vera campana a coste, appesa alla trave, e la luce della cella viene da una lanterna appesa.
- Nella locanda dietro il bancone ci sono botti al posto dello scaffale.
- Le luci interne si accendono già avvicinandosi alla porta (fino a 2,5 m) e non solo oltre la soglia.
- Gli alberi stanno più lontani dagli edifici (rami dentro la caserma).

## v0.0.42.0 — Correzioni dopo la prova (2026-11-10)

### Correzioni
- Il gioco non va più in crash spostando con F4 gli oggetti vicino a una porta (cartello della chiesa): i comandi sul collider tollerano le entità già eliminate.
- Con F4, dentro un edificio hanno la precedenza lampioni e cartelli sull'edificio stesso; lampioni e cartelli finiti dentro case e chiesa vengono portati fuori (`scripts/fix_posizioni.py`, solo se sono ancora dove erano).
- Salvataggi, debug e log usano l'ora locale della macchina invece di UTC.
- Il messaggio «Salvataggio automatico» sta su una riga.
- Il cartello di Fontevivo dice «borgo fortificato»; le targhe di locanda e forno sono appese al muro accanto alla porta, non più bandiere che attraversano il soffitto.
- La piazza della fontana è tutta lastricata.
- La campana suona 12 rintocchi solo a mezzogiorno e a mezzanotte, e un colpo prima dell'alba e del tramonto.
- Danno da caduta oltre i 3,5 m di dislivello.
- Il carretto della porta sud sta fuori dalla torre e ha ruote più curate.
- Mucche, pecore e galline hanno collisione (col giocatore e fra loro) e non attraversano muri e pozzo; i gabbiani salgono per scavalcare il faro e i tetti.

## v0.0.41.0 — Luoghi da scoprire (2026-11-09)

- **Luoghi da scoprire** (ADR 0029): campo del ladro nel bosco, fattoria con Ida, mulino a vento di Gino con le pale che girano, torre in rovina sull'altura con scala fino in cima, rovine di un tempio, grotta nella scogliera, accampamento dei banditi con nemici che ricompaiono, santuario nella radura, cartelli e panchine sui sentieri.
- I luoghi hanno bauli e casse da aprire, il nome sulla mappa e sentieri che li collegano.
- Gli altri abitanti restano invariati; i salvataggi vecchi continuano a funzionare e i banditi compaiono anche lì.

## v0.0.40.0 — Paese vissuto (2026-11-09)

- **Paese vissuto**: fumo dai comignoli (la mattina, la sera e col freddo; forno, fabbro e locanda per tutta la giornata di lavoro), torce sulle mura accese al buio, carretti, botti, casse, panni stesi, reti al porto, insegna del forno.
- I nuovi carretti, botti e casse si aprono come gli altri contenitori e si spostano con F4.

## v0.0.39.0 — Suoni e animali (2026-11-09)

- **Suoni dell'isola** (ADR 0028): onde, ruscello, vento in quota, uccelli, gabbiani, grilli, brusio della piazza e passi diversi per superficie, sintetizzati in locale, con il nuovo volume «Ambiente» (ora include anche meteo e campane).
- **Animali** (ADR 0028): mucche e pecore animate (modelli CC0 Quaternius) che pascolano e si scostano, galline in paese, gabbiani sul porto, uccelli che si alzano in volo, pesci nel laghetto, farfalle nella stagione dei fiori. Si ricreano a ogni avvio, non vengono salvati.
- **Latifoglie nuove**: betulle e alberi frondosi da modelli CC0 Quaternius al posto delle chiome che sembravano palme, con corteccia propria e versione semplificata da lontano.

### Correzioni
- La superficie del ruscello non si sovrappone più a quella del laghetto.

## v0.0.38.0 — Boschi e vegetazione (2026-11-09)

- **Boschi e vegetazione** (ADR 0027): boschi di abeti, latifoglie e misti su tutta l'isola, con radure, cespugli, rocce, fiori ed erba alta che seguono le stagioni. Nuova opzione «Densità vegetazione».

## v0.0.37.0 — Terreno e acque dell'isola (2026-11-09)

- **Isola** (ADR 0026): alture percorribili, scogliere a est e a sud-ovest, spiagge più larghe, roccia sui pendii e sentieri di terra battuta che collegano le zone dell'isola.
- **Acqua** (ADR 0026): un ruscello con laghetto e ponte di legno; onde sul mare e schiuma lungo la riva, spegnibili dalle impostazioni grafiche.

## v0.0.36.0 — Menu principale e salvataggi (2026-11-09)

- **Menu principale** (ADR 0025): Continua, Nuova partita con classi o punti da distribuire, Carica partita per personaggio, Impostazioni a schede (Gioco, Audio, Video, Controlli), Esci.
- **Salvataggi permanenti** (ADR 0025): un file di testo modificabile per ogni salvataggio, con tempo, personaggio, oggetti, porte, mobili, quest, nemici e abitanti. Automatico ogni 5 minuti e all'uscita, F5 rapido e F9 per ricaricarlo.
- **Getta a terra**: gli oggetti gettati restano dove sono e si riprendono con E.
- Sensibilità del mouse, FPS a schermo e schermo intero restano impostati tra una sessione e l'altra.

## v0.0.35.0 — Statistiche, peso e zaini (2026-11-09)

- **Statistiche** (ADR 0024): forza, costituzione, agilità, intelligenza, saggezza, carisma e fortuna, con il pannello del personaggio (tasto C).
- **Peso** (ADR 0024): si portano 30 kg di base; oltre il limite si cammina lenti e non si corre.
- **Zaini e oggetti nuovi**: quattro zaini fino a 60 kg dal fabbro, Pozione del mulo dall'erborista, Cintura del portatore dal Viandante.

## v0.0.34.0 — Contenitori e faro (2026-11-09)

- **Contenitori** (ADR 0023): bauli, armadi, botti, casse e scaffali di case, botteghe, bancarelle, molo e casetta si aprono con E: si prendono e si posano oggetti, con capienza da 5 a 10 volte quanto porta il giocatore. Contengono poche cose a tema, sempre le stesse.
- **Faro visitabile** (ADR 0023): alloggio arredato, ripostiglio, scala a chiocciola fino alla lanterna e balconata. Chiuso a chiave.

## v0.0.33.0 — Microfono locale (2026-11-09)

- **Microfono nella chat** (ADR 0022): tenendo premuto F2 o «Parla» si parla agli abitanti, con whisper.cpp solo in locale. Il testo si può rileggere prima di inviarlo. Spento finché non lo si attiva; si installa con `setup_ai --stt`.

## v0.0.32.0 — Abitanti ai piani, chiavi e shell (2026-11-09)

- **Abitanti ai piani** (ADR 0020): di sera entrano dalla porta, salgono le scale e vanno a letto; al mattino scendono ed escono. Nessuno sta più fermo davanti a un ingresso.
- **Chiavi e serrature** (ADR 0020): locanda e chiesa aperte, botteghe aperte negli orari di lavoro, case e caserma chiuse. Ogni abitante porta le sue chiavi.
- **Shell dei trucchi** (tasto `\`, ADR 0021): godmode, noclip, invisibilità, teletrasporto, passepartout, oggetti, ora, meteo, modelli IA e voci, collider e piazzamenti. F3, F4 e coordinate restano spenti giocando normalmente; modello e voce escono dal menu Esc.
- **Correzione**: i soffitti erano trasparenti visti da sotto.

## v0.0.31.0 — Interni degli edifici (2026-11-09)

- **Interni visitabili** (ADR 0019): case, locanda, caserma, fabbro, forno, arciere e chiesa hanno porte vere, piani con scale, sottotetto e arredi per tipo di edificio; il campanile si sale fino alla cella delle campane. Terreno spianato sotto gli edifici, finestre visibili anche da dentro, luci nell'edificio in cui si è (nuova opzione grafica).
- **Abitanti a letto**: di notte tornano a casa a piedi e dormono nel proprio letto; le guardie fuori turno dormono in caserma (`casa:` in `abitanti.txt`).

## v0.0.30.0 — Mura percorribili (2026-11-09)

- **Mura percorribili**: il muro è più spesso verso l'esterno, con un camminamento continuo lungo tutto il perimetro, ponti sopra i cancelli e torri cave attraversabili; scale dentro lo spessore del muro (una per cancello, una a est e una a ovest). Le quattro guardie sulle mura ora fanno la ronda sull'intero anello (ADR 0018).

## v0.0.29.0 — Inventario, barra a 10 tasti e FPS (2026-11-09)

- **FPS**: nel menu grafica casella VSync e limite Illimitati/30/60/90/120/144/165/240; predefinito senza limiti.
- **Barra oggetti**: sempre 10 riquadri (1-9 e 0) con icone disegnate, assegnabili dall'inventario.
- **Inventario** (tasto I): categorie, ordine alfabetico, ricerca, filtri (equipaggiati, nella barra, peso massimo), usa/impugna, assegnazione ai tasti e peso reale in kg (monete e munizioni non pesano, le monete non vanno in barra).

## v0.0.28.0 — Animazioni dei personaggi (2026-11-09)

- **Animazioni (Grafica realistica, Fase 3)**: camminata, corsa, salto, attacco per arma, colpito, conversazione per giocatore, abitanti e nemici, con clip accelerate secondo la velocità reale; il nemico colpito e morto si anima e resta a terra qualche secondo; opzione per fermare le animazioni lontane (ADR 0017).
- **Correzione**: in mischia si colpivano solo i nemici a nord, perché si usava la direzione del corpo fisico che non ruota mai.

## v0.0.27.0 — Materiali completi e impostazioni grafiche (2026-11-09)

- **Impostazioni grafiche**: nuovo sotto-menu nel menu Esc con preset Alta/Media/Bassa, qualità delle ombre, ombre dei lampioni, occlusione ambientale, bagliore, antialiasing e particelle (solo aspetto visivo, salvate in `settings.txt`).
- **Materiali**: tende e merci in tela, lampioni e gambe delle panchine in ferro, molo, barche, casse e pali in legno, pagliai in paglia, armi e scudo adeguati; tangenti anche sulle primitive, così le normal map funzionano ovunque.

## v0.0.26.0 — Mondo e materiali PBR (2026-11-09)

- **Mondo e materiali PBR (Grafica realistica, Fase 2)**: terreno, sabbia, selciato, intonaco, travi, pietra, tegole, ardesia e paglia con texture fotografiche CC0 (colore, normal, ruvidità); abeti veri con corteccia e rami al posto dei coni;
  rendering HDR con tonemapping, bagliore delle luci, occlusione ambientale, ombre a cascata e luce d'ambiente dal cielo; prato, chiome e neve adattati alle nuove texture (ADR 0016).

## v0.0.25.0 — Personaggi veri (2026-11-09)

- **Personaggi veri (Grafica realistica, Fase 1)**: giocatore, Viandante, abitanti, guardie e ladro sono ora modelli umani con scheletro (asset CC0 Quaternius), al posto dei parallelepipedi, con posa di riposo;
  armi, scudo, lancia e lanterna si agganciano alle ossa delle mani (ADR 0015). Il nemico rosso resta un cubo; chi cammina scivola finché non arriva la Fase 3.

## v0.0.24.0 — Meteo (Fase 3) (2026-11-08)

- **Meteo (Fase 3)**: sereno, nuvoloso, pioggia, temporale (lampi e tuoni), nebbia e neve, deterministici per data con probabilità per mese; temperatura e meteo nel chip sotto la data;
  nebbia di distanza, luce più cupa, pioggia e neve come particelle nel mondo, neve che si accumula e si scioglie, vento, suoni di pioggia/vento/tuono sintetizzati in locale;
  gli abitanti si riparano in casa con pioggia o neve forti, la stufa del Viandante resta accesa sotto gli 8 °C, i lampioni si accendono col temporale (ADR 0014).

## v0.0.23.0 — Guardie con turni, casa delle guardie e mura percorribili (2026-11-08)

- **Guardie con turni**: 6 guardie ai cancelli su tre turni (6–14, 14–22, 22–6), sempre almeno una per cancello, posti subito oltre l'anta aperta; chi finisce il turno va alla
  nuova **casa delle guardie** (fuori da Porta Nord) e riposa; 4 guardie di ronda sulle mura (ADR 0013).
- **Mura percorribili**: camminamenti con parapetto e scale (una per cancello, una a est e una a ovest) dove salgono le guardie di ronda.
- **Correzioni**: la neve compare anche su torri, mura e merli; le foglie d'autunno cadono in coordinate di mondo (non seguono più la camera) e si spostano col vento;
  lampioni spostati vicino alla chiesa.

## v0.0.22.0 — Stagioni visibili (Fase 2) (2026-11-08)

- **Stagioni visibili (Fase 2)**: erba e sabbia cambiano tinta, chiome verdi/autunnali/innevate, fiori che sbocciano da primavera, neve a terra e sui tetti d'inverno,
  foglie che cadono in autunno, luce stagionale (ADR 0012).

## v0.0.21.0 — Calendario (Fase 1), mani e molo (2026-11-08)

- **Calendario (Fase 1)**: data di gioco dal 21 marzo anno 0 (mesi reali), stagioni, sole stagionale con alba e tramonto che cambiano nell'anno,
  velocità del tempo ×1/×2/×4/×8 nel menu Esc, musica giorno/notte sincronizzata con alba e tramonto, "Aspetta" che avanza anche i giorni; cancelli, lampioni, faro, lanterne e Viandante seguono alba e tramonto
  (ADR 0011).

- **Correzioni**: gli abitanti sul molo (Gaspare) ora camminano sul piano del molo invece di sprofondare nel fondale; tutti i personaggi umani (giocatore,
  Viandante, abitanti, guardie, ladro) hanno le mani (cubetti color pelle ai lati del corpo).

## v0.0.20.0 — Porto, faro e campane (2026-11-08)

- **Strada del sud** dal cancello al mare, **faro** (luce girevole di notte, guardiano Ettore) e **porticciolo** con molo calpestabile, tre barche, casetta dei pescatori e il
  pescatore Gaspare; cartelli e lampioni lungo la strada (ADR 0010).
- **Campana** della chiesa: suono sintetizzato in locale, rintocchi alle ore piene dalle 7 alle 21 con volume secondo la distanza.
- **Correzioni**: di notte gli abitanti nascosti non mostrano più la targhetta; le bancarelle del mercato, la bottega dell'arciere, i pagliai e gli spaventapasseri
  ora compaiono (in v0.0.19.0 mancavano per una lista di tipi incompleta, ora c'è un test).

## v0.0.19.0 — Mercato, negozi, armi e campi (2026-11-08)

- **Negozi e mercato**: pannello di acquisto con le monete (30 iniziali, i nemici ne lasciano); venditori: Viandante (pozioni), armaiolo Ferruccio, arciera Silvia e tre bancarelle in
  piazza (pozioni, mele, pesce). Nuovi oggetti: spada corta, spada lunga, ascia, scudo, arco, frecce, mela, pesce (ADR 0009).
- **Armi e scudo**: si impugnano dalla barra, con attacco e statistiche proprie; l'arco spara frecce verso il mirino; lo scudo riduce i danni. `PLANET_ONE_GIVE=1` per provare.
- **Campi** di grano e orto fuori dalle mura, pagliai, spaventapasseri; nuovi tipi F4 (`arcere`, `bancarella-*`, `campo`, `orto`, `pagliaio`, `spaventapasseri`).
- Cancelli: solo due ante piene; i bottoni stanno sui piloni (dentro e fuori) e si usano col mirino; le guardie stanno accanto ai cancelli.

## v0.0.18.0 — Abitanti e guardie, correzioni al villaggio (2026-11-08)

- **Abitanti e guardie** di Fontevivo (6 + 4) con saluto scritto e chat con la IA locale (carattere e voce propri), routine giornaliera (lavoro, piazza la sera,
  in casa di notte; le guardie ai cancelli con lanterna notturna) (ADR 0008).
- Cartelli: il palo sta dietro la tabella. Cancelli: ante piene (si chiudono davvero, con collisione) e porticina centrale; ogni anta si apre col mirino.
- La pozione è ora sul tavolo dentro la casetta del Viandante. Mura di pietra più chiare.
- La quest del Viandante avanza solo con il Viandante (non con gli altri abitanti).

## v0.0.17.0 — Villaggio di Fontevivo (2026-11-08)

- **Villaggio di Fontevivo**: mura con torrette (dai piazzamenti `muro` di F4), due cancelli (Porta Nord e Sud) con battenti che si aprono di giorno e si
  chiudono di notte (varco pedonale sempre libero), strada a selciato e stradine, piazza con pozzo, chiesa con campanile, case di vario tipo,
  locanda, forno, lampioni e cartelli con il nome; nome sulla mappa e banner d'ingresso; terreno spianato dentro le mura (ADR 0007).
- F4: nuovi tipi (`casa-*`, `locanda`, `fabbro`, `forno`, `stalla`, `chiesa`, `pozzo`, `cartello`); gli alberi non vengono creati dentro le mura.
- Il mare ora si disegna sopra sabbia e strade (anche dalla mappa). Script: `gen_villaggio.py`, `make_selciato_texture.py`, `make_cartelli.py`.

## v0.0.16.0 — Voce IA locale con Piper, fase 2 (2026-11-08)

- Voce IA (fase 2): le risposte dei dialoghi IA sono lette ad alta voce con Piper **in locale** (programma esterno, senza rete); voce per personaggio,
  casella "Voce IA" e scelta della voce nel menu, `PLANET_ONE_TTS_MOCK=1` per provare (ADR 0006).
- `scripts/setup_ai.sh|ps1 --tts` installa Piper e le voci italiane con consenso esplicito; `scripts/gen_tts_voci.py` ora usa Piper locale (niente più edge-tts online).

## v0.0.15.0 — Dialoghi con IA locale, fase 1 (2026-11-08)

- Dialoghi con IA **solo locale** (Ollama, `gemma4:e4b` configurabile), fase 1 testuale: opzione "Parliamo d'altro…" a fine dialogo, chat con
  tre repliche suggerite e testo libero, interruttore e stato nel menu Esc; i dialoghi e le quest scritti hanno la precedenza (ADR 0005).
- CI di release solo manuale, con una casella per Windows e una per macOS (meno minuti a pagamento).
- `scripts/setup_ai.sh` / `setup_ai.ps1`; persona del Viandante in `assets/ai/viandante.txt`; `PLANET_ONE_AI_MOCK=1` per provare senza modello.

## v0.0.14.0 — Windows e macOS (2026-11-08)

- Porting Windows e macOS: archivi costruiti da GitHub Actions (Windows x86_64 `.zip`, macOS universale `.tar.gz`), impostazioni nella cartella di
  configurazione di ogni piattaforma, cursore `Confined` su Windows, niente console in release su Windows (ADR 0004).
- Piazzamenti (alberi, lampioni, fiori) incorporati nel gioco: compaiono anche nei pacchetti distribuiti.

## v0.0.13.0 — Interazioni col mirino e oggetti a terra (2026-11-07)

- Interruttore luce, pulsante serranda e maniglie interne delle finestre usabili col mirino da dentro (e non da fuori): ogni oggetto a parete ha il suo lato d'uso.
- Si parla con il Viandante (e gli altri personaggi) solo guardandolo col mirino.
- Oggetti piazzati (alberi, lampioni, fiori…) appoggiati subito al terreno vero all'avvio (prima restavano a y = 0,5 finché non si ricostruivano).
- Pannello F4 a larghezza fissa (niente tremolio sopra "Ruota"); maniglie delle finestre invisibili.

## v0.0.12.0 — Casetta da dentro, finestre a vetro scorrevole, spiaggia (2026-11-07)

- Casetta: porta, interruttore, stufa, serranda e finestre di nuovo usabili da dentro (gli occhi del giocatore erano dentro il collider del tetto);
  finestre a due stadi da dentro (alza il vetro, poi apri gli scuri); apertura del banco e vani delle finestre senza collider pieni, quindi il
  Viandante si vede (etichetta) e gli si parla dal finestrone e dai vetri; serranda abbassata e scuri chiusi bloccano la vista.
- Lampioni: la luce non attraversa più le pareti (ombre per i 3 più vicini).
- Isola: il mare è solo attorno all'isola (niente acqua nelle depressioni interne), barriera di riva che segue la costa, spiaggia con la texture
  sabbia che sfuma nel prato.
- F3: il collider del terreno non viene più disegnato per intero (60 → 7 FPS): griglia sparsa e paletti rossi sulla riva attorno al giocatore.

## v0.0.11.0 — Isola, debug con mirino, oggetti ruotabili (2026-11-07)

- Isola: terreno esteso a 300 m con costa irregolare, mare attorno e muro invisibile sulla riva; il quadrato della heightmap resta al centro.
- Debug F4: mirino al centro per piazzare (Ctrl tenuto libera il mouse per il pannello), rotazione con freccia rossa (trascina, R, strumento Ruota),
  niente compenetrazioni (anche tra aree), "Ridistribuisci", pannello sopra le linee e a scorrimento.
- Oggetti piazzati affondano nel terreno (niente basi sospese sui rilievi).
- Niente interazioni, dialoghi, etichette o barre vita di NPC attraverso i muri.

## v0.0.10.0 — Strumenti debug, oggetti veri, musica notturna (2026-11-07)

- Viandante: di notte, se la luce è accesa si alza quasi subito, chiude prima porta/finestre aperte, spegne la luce e torna a letto.
- Casetta: tetto più spesso (sottofaccia e bordo di gronda), niente luce tra tetto e muro.
- Mappa: spostamento con frecce/WASD e trascinamento, C ricentra sul giocatore.
- Debug F4: cursore libero in 3ª/1ª persona (tasto destro = guarda), poligono con OK, rettangolo a 4 angoli,
  distribuzione regolare, allineamento a griglia/linea, anteprima del cerchio, strumenti Gomma e Sposta.
- Musica notturna (`Lanterns_In_The_Grove`) dal tramonto all'alba con dissolvenza incrociata.
- Oggetti veri (alberi, fiori, panchina, lampione con luce notturna) creati da `debug/placements.txt` (`world_props.rs`).

## v0.0.9.0 — Mappa, debug piazzamenti, casetta rifinita (2026-11-07)

- Mappa in gioco (M): vista dall'alto della scena reale (camera ortografica, nord in alto), bussola in alto a sinistra,
  segnalino del giocatore, zoom con rotella e +/- (`MapView`).
- Modalità debug piazzamenti (F4): segnaposto singoli, in gruppo o ad area, aggiunti/eliminati dalla mappa o in 3D,
  salvati in `debug/placements.txt` e riletti all'avvio.
- Casetta: pulsante della serranda solo all'interno (parete +X, vicino allo spigolo), scuri spessi e più larghi, vetro
  alle 3 finestre, giunti muro/fondamenta chiusi (niente luce dal retro), luci con bias ridotto.
- Il Viandante chiude porta e finestre lasciate aperte dopo un ritardo casuale (45 s – 3 h di gioco); sera e mattina
  controllano anche le finestre; di notte si alza entro 1 h di gioco se qualcosa viene aperto.
- `scripts/sync_drive.sh --copy` (nessuna cancellazione su Drive).

## v0.0.8.0 — Interazione col mirino, casetta rifinita, routine del Viandante v2 (2026-11-07)

- Prima persona: occhi a ~1,57 m da terra. Chip delle coordinate con anche la quota Y dei piedi.
- Targhette di Viandante, Ladro e nemici solo entro 10 m dal player; i fumetti (anche "Zzz…") stanno sotto il nome.
- Interazione: gli oggetti (porta, finestre, stufa, interruttore, serranda) si usano solo **guardandoli col mirino**
  (entro 3 m, non dietro un muro) e hanno la priorità sull'NPC; il Viandante si parla solo entro 3 m.
- Casetta più bassa (affondata di 30 cm). Luci interne con ombre (la luce non attraversa i muri).
  Nuovi oggetti: interruttore della luce, serranda del negozio con scritta CHIUSO, 3 finestre apribili con imposte.
- Routine del Viandante v2: stufa 6–10 e 17–21 (non toccata se l'ha cambiata il giocatore), mattina (luce, porta,
  stufa, serranda), sera (stufa, serranda, luce, porta, letto).
- Voci: clip troppo basse normalizzate (`scripts/normalize_voci.py`), guadagno ×1,4 e musica abbassata mentre parla un personaggio.
- Variabili d'ambiente di debug (`PLANET_ONE_POS`, `PLANET_ONE_LOOK`).

## v0.0.7.0 — Colonna sonora, casetta esplorabile, voci (2026-11-07)

- Colonna sonora in loop (`audio/music/legacy_of_the_first_light.ogg`) con slider "Volume musica" nel
  menu Esc; il volume è salvato in `~/.config/planet-one/settings.txt`.
- Casetta-chiosco (mesh con le 4 viste della foto, tetto a padiglione, apertura del banco trasparente)
  al posto del Viandante, che ora fa da negoziante dentro il chiosco; l'insegna dice "GUSTO DEL BOSCO".
- NPC e casetta appoggiati al terreno (`SnapToGround`): l'NPC non è più mezzo sepolto.
- `docs/voci/viandante.txt` e `docs/voci/ladro.txt` con tutte le battute, generati da `scripts/export_voci.py`.
- Voci dei personaggi nel gioco (`assets/audio/voci/`, mappa in `voci.txt`): partono con ogni riga di dialogo,
  il congedo del Viandante e la battuta del ladro; la riga con direzione/distanza del ladro è composta da due
  clip. Slider "Volume voci" nel menu Esc.
- Casetta esplorabile 4x6 m: fondamenta e scale di pietra (texture generata `pietra.png`), porta apribile (E),
  interni (letto, cucinino con stufa, tavolo con sedie, baule, scaffale, lanterna), stufa accendibile con camino e fumo.
- Camera in terza persona che non attraversa pareti e tetto della casetta.
- Routine del Viandante: dopo le 21 accende la stufa, chiude la porta e va a dormire; alle 6 si sveglia,
  spegne la stufa, apre la porta e torna al banco. Da addormentato risponde "Zzz…".
- Versione del gioco in basso a destra nel menu Esc (`src/version.rs`).

## v0.0.6.0 — Rifiniture: diario, giorno/notte, skin, UI condivisa (2026-11-06)

- Diario delle quest (J) con tab "Da fare" / "Completate" e quest espandibili; pannello TAB
  alimentato dalla stessa voce.
- Quest in cartelle: logica in `src/quests/<quest>/`, testi modificabili a mano in
  `assets/quests/<quest>/dialoghi.txt` (ricaricati dal Reset scena, fallback incorporato).
- Dialoghi: E/Invio per avanzare, scelta Sì/No, il Viandante saluta se ci si allontana;
  il ladro apostrofa il giocatore quando lo vede (fumetti sopra la testa).
- Quest attivata da sola se il ladro muore prima di parlare col Viandante.
- Texture erba low-poly sul terreno e cielo a nuvole (panoramica convertita in cubemap a runtime).
- Ciclo giorno/notte (1 h = 60 s) con sole e luna, luce e cielo che cambiano; tasto T "Aspetta".
- Skin per player, ladro e viandante (mesh a UV per faccia); targhette "Viandante"/"Ladro".
- Tema UI condiviso (`ui_style`): menu, diario e HUD coerenti; chip più leggibili, coordinate
  su una riga, banner quest più in basso.
- Fix: A/D invertiti; luna meno luminosa; la quest si completa solo se il dialogo finale è letto.
- Repository: `.gitignore` completo, `scripts/sync_drive.sh`, documentazione allineata a `main`.

## v0.0.5.0 — Fase 5: Vertical slice RPG "Denaro Rubato" (2026-11-05)

- Quest completa in memoria: NPC Viandante allo spawn -> dialogo -> accetta
  "Denaro Rubato" (overlay titolo 3 s). Ladro rosso (QuestThief, 30 HP) in
  nord-ovest: ucciderlo (morte definitiva, no respawn) -> spawn 12 monete
  gialle (QuestCoin) -> raccolta automatica entro 2 m -> torna dal Viandante
  -> dialogo finale -> "Missione completata".
- Bussola sempre visibile in alto al centro: coordinate x,z + freccia rossa
  verso il target corrente (ladro / moneta piu' vicina / NPC).
- TAB tenuto: pannello obiettivi con checklist ([✓]/[ ] e conteggio monete).
- Overlay titolo quest in alto (banner oro).
- Reset scena resetta anche QuestState (full reset).
- Nessun salvataggio su file (come da piano).
- Test: quest accettata via log [QUEST], bussola+TAB verificati via screenshot, 0 panic.

## v0.0.4.9 — Avvio fullscreen + pulsante "Esci dal gioco" (2026-11-05)

- Avvio a schermo intero di default (WindowMode::Fullscreen(Current, Current));
  F11 alterna fullscreen/finestra. Cursore catturato subito in Playing.
- Menu Esc: nuovo pulsante "Esci dal gioco" → AppExit::Success (chiusura pulita,
  nessun kill forzato: pronto per salvataggi futuri).
- Test: avvio fullscreen 4480x1440 verificato via screenshot; 0 panic.

## v0.0.4.8 — Cursore in fullscreen + menu + pitch 180° (2026-11-05)

- apply_cursor_for_mode: cattura cursore (Locked+nascosto) SOLO in fullscreen
  E Playing; in Paused (menu Esc) o a finestra il cursore torna visibile e libero.
- warp_cursor_to_center: in fullscreen+Playing riporta il cursore al centro ogni
  frame → su X11 (Confined) la rotazione yaw resta infinita (360°), i delta
  continuano ad arrivare anche al bordo.
- Pitch verticale in 1a persona: ±1.54 rad (~±88°, quasi 180°): al massimo in
  alto (cielo) o in basso (terreno) la visuale si ferma, niente ribaltamento pg.
- Log [CURSOR] per stato cattura; [INPUT]/[EVENT] invariati.
- Test: fullscreen cattura ON, menu Esc cursore libero, yaw 360, 0 panic.

## v0.0.4.7 — Cursor capture in fullscreen + log completo input (2026-11-05)

- F11 fullscreen: cursore nascosto + `CursorGrabMode::Locked` (tutti gli input
  restano nel gioco). A finestra: cursore visibile e libero (esce e interagisce
  col sistema). Su X11 Locked ricade su Confined (max disponibile).
- Nuovo sistema `log_input_events`: logga TUTTI gli eventi con prefisso
  [INPUT]/[EVENT] — key press/release, mouse button, motion, wheel, cursor moved.
  Utile per debug via grep: `cargo run 2>&1 | grep "\[INPUT\]"`.
- Test: log 16 eventi catturati (tasti W/Space/F11, click, movimento mouse),
  fullscreen 4480x1440 con cursore bloccato, ritorno 1280x720 libero — 0 panic.

## v0.0.4.6 — F11 fullscreen + naso allineato al crosshair (2026-11-05)

- F11: toggle fullscreen nativo (`WindowMode::Fullscreen(Current, Current)`)
  gestito dal SO (cattura input mouse/tastiera). Aggiunto alla lista comandi
  del menu Esc. Testato: 1280x720 -> fullscreen -> 1280x720.
- PlayerVisual (naso) ora segue il crosshair:
  - 3a persona fermo: ruota verso la direzione della camera (yaw).
  - 3a in movimento: ruota verso la direzione di movimento (come prima).
  - 1a persona: rotazione = yaw+pitch della camera (corpo segue lo sguardo).
- Test: F11 on/off verificato via dimensioni finestra, rotazione naso
  sinistra/droite misurata via pixel gialli — 0 panic.

## v0.0.4.5 — Pitch coerente 3a/1a persona (2026-11-05)

- Alla transizione 3a->1a (V o RMB) il pitch viene azzerato: la mira parte
  orizzontale, niente salto verticale (prima: guardavi giu' in 3a e vedevi
  il cielo in 1a).
- In 1a: `rotation_x(-pitch)`, stesso segno dy in entrambe le viste:
  mouse giu' = guardi giu', mouse su = guardi su, coerente con la crosshair 3a.
- Hiatus del cursore: lasciato al SO (Ctrl+Alt+Invio full-screen cattura input).
- Test: transizione 3a(giu')->1a(orizzonte), poi 1a su/giu' — 0 panic.

## v0.0.4.4 — Fix prima persona e proiezione barra nemico (2026-11-05)

- Fix rotazione prima persona: `Quat::from_rotation_y(yaw) * from_rotation_x(pitch)`
  invece di `EulerRot::ZYX` (che metteva lo yaw sull'asse Z = visuale ruotata 90°).
- Mouse: letto via `CursorMoved` (delta) invece di `MouseMotion` raw: su X11 i
  device events non arrivano sempre, CursorMoved sì. In 1a persona dy invertito
  (mouse su = guarda su); in 3a persona comportamento storico invariato.
- Player nascosto in prima persona (sia corpo che mesh), riapparso in 3a.
- Fix proiezione barra nemico: `world_to_viewport` in Bevy 0.20 gia' restituisce
  pixel y-down — rimossa la doppia inversione Y che la spostava sotto il nemico.
- Test: 3a persona (orizzonte si sposta col mouse), 1a persona (mouse su = cielo,
  destra/sinistra = yaw corretto, player invisibile) — 0 panic.

## v0.0.4.2 — Fase 4.3: prima persona (RMB/V), barra enemy, barra player in basso (2026-11-05)

- Camera in prima persona VERA: la camera va dentro il player (stessa posizione
  e rotazione yaw/pitch), il pg non si vede. Crosshair centrato e sincronizzato.
- RMB tenuto → prima persona temporanea (rilascio = torna in terza persona).
- Tasto V → toggle lock prima persona (RMB non interferisce col lock attivo).
- Input RMB letto via MessageReader<MouseButtonInput> raw in PreUpdate-equivalente,
  per non essere filtrato da egui/ButtonInput.
- Barra vita player spostata in basso a sinistra, lunghezza dimezzata (110 px).
- Barra nemico sopra la testa: nome "enemy" + barra rossa proporzionale,
  proiettata world→viewport con Camera::world_to_viewport.
- Test: V lock prima persona verificato (0 pixel player = camera dentro il pg);
  RMB/release; movimento in prima persona — 0 panic.

## v0.0.4.0 / v0.0.4.1 — Fase 4: HUD, inventario, combattimento base (2026-11-05)

### v0.0.4.0 — HUD + inventario
- Barra vita in alto a sinistra (egui, colori dinamici verde/giallo/rosso).
- Crosshair centrale. Slot inventario in basso con icone colorate + quantita'
  e tooltip nome. Pickup raccoglibili (Pozione rossa, Moneta gialla) con
  raccolta automatica entro 2 m. Inventario in resource (sopravvive al reset
  scena). PlayerHealth { current, max } sul player.

### v0.0.4.1 — Combattimento base
- Attacco melee su click sinistro: cooldown 0.6 s, range 2.5 m, danno 4,
  target = nemico piu' vicino nel cono frontale (dot > 0.3).
- Nemico con EnemyHealth (20 HP):barra vita sopra il mesh (da fare in UI
  world), morte -> despawn + respawn dopo 3 s sul primo waypoint.
- Danno da contatto player<->nemico entro 1.2 m, ogni 0.8 s, iframe 0.3 s.
- Morte player (vita <= 0): respawn allo spawn con vita piena, camera resettata.
- Nessun attacco durante dialogo aperto.
- Test: click攻击 С Chamb; 0 panic.

## v0.0.3.0 — Fase 3: Entità (NPC, dialogo, nemico patrol) (2026-11-05)

- Nuovo modulo `entities.rs`: NPC (Viandante, blu) con dialogo lineare,
  inimigo (rosso) in patrol tra waypoint con lo stesso MoveAndSlide del player.
- Interazione: prompt "[E] Parla" quando nel range (5 m), tasto E apre il dialogo.
- Dialogo: pannello in basso stile RPG (egui), Enter/Space avanza, Esc chiude.
  Esc durante dialogo chiude il dialogo SENZA aprire il menu pausa.
- Movimento libero durante il dialogo (come richiesto).
- Reset scena include NPC e nemico (SceneNode).
- Test: dialogo aperto/avanzato/chiuso (4 righe), movimento durante dialogo,
  patrol nemico verificato via log — 0 panic.

## v0.0.2.5 — Fase 2.3: salto robusto su pendenze (multi-ray + coyote + hit-history + buffer) (2026-11-05)

- Ground-check multi-ray: 5 raycast (centro + 4 offset XZ) entro 1.5 m,
  normale minima normal.y >= 0.5: rileva il terreno anche su pendenze ripide.
- Coyote time alzato a 0.25 s + cronologia hit fisici di MoveAndSlide
  (last_ground_hit, 0.2 s): il salto resta valido anche se i ray non vedono
  il terreno durante la corsa in salita.
- Jump buffer 0.15 s: se premi Space poco prima di toccare terra, il salto
  parte appena diventi grounded.
- Snap al terreno solo entro 0.95 m (non in caduta libera).
- JUMP_SPEED 6.0 -> 7.5.
- Anti double-jump: buffer + coyote + hit consumati al salto.
- Test: salti in camminata e corsa ripetuti — 0 panic, salto sempre attivo.

## v0.0.2.4 — Fase 2.2: salto affidabile con coyote time (2026-11-05)

- Nuovo `GroundedState { grounded_now, coyote_left }` sul player.
- Coyote time 0.12 s: il salto resta valido 0.12 s dopo l'ultimo contatto
  reale, risolvendo i salti mancati in camminata/corsa sulle pendenze.
- Raycast ground-check esteso a 1.25 m (semi-altezza 0.85 + tolleranza 0.40)
  e filtro sulla normale (solo superfici con normal.y >= 0.6 contano come
  suolo: i muri non danno grounded).
- Anti double-jump: dopo un salto valido il coyote viene consumato.
- Tutto il movimento del player (ground-check, input, gravity, MoveAndSlide,
  facing) spostato in FixedUpdate: pipeline unica, delta stabile.
- JUMP_SPEED 6.0 → 7.0 per un salto visibilmente più alto.
- Camera resta in Update dopo il FixedUpdate.
- Test: salto da fermo, in camminata e in corsa (3 ripetizioni) — 0 panic.

## v0.0.2.3 — Fase 2.1: allineamento definitivo mesh/collider (2026-11-05)

- Fix definitivo: matrice collider costruita come heights[x][z] (riga=X,
  colonna=Z), trasposta rispetto alla prima versione: ora il wireframe F3
  copre esattamente tutta la mesh verde su tutto il terreno 100 m.
- Sonda numerica rimossa dopo la verifica (angoli + centro heightmap).
- Verifica: wireframe copre tutta la mesh, camminata 10 s stabile sul
  pendio, salto, menu Esc — 0 panic.

## v0.0.2.1 — Fase 2.1: character controller kinematico + fix collisioni terreno (2026-11-04)

- Player migrato da `RigidBody::Dynamic` a character controller cinematico
  Avian (`RigidBody::Kinematic` + `CustomPositionIntegration` + `MoveAndSlide`
  in `FixedUpdate`): elimina sprofondamenti e cadute nel vuoto sulle pendenze
  dell'heightfield a celle grandi (100 m / 256 = ~0.39 m).
- Gravità manuale (20 m/s²) in `movement`; salto solo se `Grounded`.
- Terreno allargato a 100 m (da 40 m); heightmap mappata su -1..+1 (grigio
  medio = 0) per avere colline sopra e sotto il livello base.
- Collider heightfield Avian corretto: matrice `heights_zx` (righe=Z, colonne=X)
  come richiesto da Parry, allineata alla mesh.
- Cielo procedurale in `Rgba8Unorm` (lineare) invece di Srgb: sRGB causava un
  "double gamma" che rendeva il cielo grigio; `Tonemapping::None` sulla camera.
- Nebbia di distanza rimossa (era troppo densa a 80 m sul terreno piccolo);
  riattivabile in futuro con slider.
- Luci: `GlobalAmbientLight` 80 cd/m², `DirectionalLight` 4000 lux con
  `shadow_depth_bias 0.05` / `shadow_normal_bias 3.0` per evitare shadow acne.
- Debug: F3 toggle wireframe collider Avian (disattivato di default).
- Diagnostica: log `terrain diagnostics` (image size, height range) a ogni rebuild.
- Test automatici: camminata 6 s su colline (player sempre a y≈0.85, mai nel
  vuoto), salto, menu Esc, 0 panic.

## v0.0.2.0 — Fase 2: Scena (terreno, cielo, nebbia, hot-reload) (2026-11-04)

- Terreno procedurale da heightmap PNG (`assets/textures/terrain_heightmap.png`,
  256×256 in scala di grigi): mesh generato a runtime con un piano suddiviso e
  vertici sollevati per pixel; grigio medio = altezza zero.
- Collider Avian `heightfield` generato dalla stessa heightmap: il player
  cammina realmente sulle colline.
- Hot-reload dell’asset: `bevy/file_watcher` + `AssetEvent<Image>::Modified`
  rigenerano mesh e collider senza riavviare il gioco.
- Cielo procedurale: cubemap generata a runtime (`sky.rs`) con gradiente
  orizzonte/zenit calcolato per pixel, senza asset esterni né HDRI da scaricare.
- Nebbia di distanza (`DistanceFog` + `FogFalloff::from_visibility`) e luce
  ambientale globale (`GlobalAmbientLight`) più calda e neutra.
- Rimossa la vecchia luce ambientale per-entità (spawn sbagliato) e il piano
  piatto segnaposto; il terreno ora è un’entità dedicata (`TerrainMesh`).
- Script `scripts/gen_heightmap.py` per rigenerare il terreno senza asset
  esterni (CC0, nessuna dipendenza aggiuntiva).
- Moduli nuovi: `terrain.rs` (heightmap → mesh/collider) e `sky.rs`
  (cubemap procedurale).
- Test: build pulita, runtime stabile, hot-reload verificato con
  heightmap modificata a runtime (mesh rigenerato senza panic).

## v0.0.1.4 — Fase 1.4: fix menu Esc e FPS overlay egui (2026-11-04)

- Fix regressione "menu Esc scomparso": il toggle era rimasto monodirezionale
  (solo chiusura) dopo la riscrittura della 1.3. Ripristinato il toggle
  bidirezionale `Playing ↔ Paused`.
- FPS overlay riscritto come Area egui in alto a destra (dentro
  `EguiPrimaryContextPass`): il vecchio `Text2d` era in coordinate world
  e risultava fuori schermo con la camera orbit.
- Rimosso il modulo `hud.rs` (Text2d + posizionamento viewport): il contatore
  ora vive in `menu.rs` insieme al resto della UI, con checkbox "Mostra FPS".
- `ShowFps` default `true`, persistente tra pause e reset.
- Test automatici: toggle Esc aperto/chiuso/riaperto, 2 reset consecutivi dal
  menu via click simulato — 0 panic, 0 ambiguità camera.

## v0.0.1.3 — Fase 1.3: fix reset e contatore FPS (2026-11-04)

- Fix del crash "Reset scena": introdotto lo stato transitorio `Resetting`;
  il reset avviene in `OnEnter(Resetting)` dove tutti i sistemi di gameplay
  (`run_if(in_state(Playing))`) sono spenti, eliminando la corsa critica con
  il ground-check che scriveva su entità despawnate.
- Fix della camera duplicata al reset: separato `spawn_camera` (solo startup)
  da `spawn_world` (startup + reset). La camera persiste e viene solo
  riposizionata; sparisce il warning "Camera order ambiguities".
- HUD FPS in alto a destra, attivabile/disattivabile dal menu Esc tramite
  checkbox "Mostra FPS". Usa `FrameTimeDiagnosticsPlugin` e `Text2d`.
- Rimossa risorsa `ResetSceneRequest` (ora obsoleta); codice documentato.

## v0.0.1.2 — Fase 1.2: Menu, salto e corsa (2026-11-04)

- Menu Esc (bevy_egui 0.43 + egui 0.36): lista tasti, slider sensibilità mouse,
  pulsanti "Riprendi" e "Reset scena" (solo da menu, per evitare pressioni accidentali).
- Stato applicativo `AppState { Playing, Paused }`: gameplay sospeso in pausa.
- Salto con Space: ground-check via raycast Avian (solo collider marcati `Ground`),
  impulso y=6.0 solo da terra, anti double-jump.
- Corsa con Shift: moltiplicatore 1.7× su WASD.
- Sensibilità mouse default 0.003 (da 0.005), regolabile a runtime dal menu.
- Reset scena da zero: despawn ricorsivo delle entità `SceneNode` (terreno, luci,
  player) e ricostruzione. La camera persiste (il contesto egui è agganciato ad essa
  e bevy_egui non lo ricrea) e viene riposizionata.
- Architettura: nuovi moduli `scene.rs` (spawn/reset) e `menu.rs` (UI).

## v0.0.1.0 — Fase 1: Movimento (2026-11-04)

- Player: capsule dinamica (Avian) con rotazione bloccata, gravità e collisione col terreno.
- Movimento WASD/frecce relativo all'orientamento della camera (piano XZ), 6 m/s.
- Mesh visivo separato (corpo + "naso") con rotazione smooth verso la direzione di movimento.
- Camera terza persona: orbita col mouse (yaw/pitch clampato) + follow con smoothing.
- Codice organizzato in moduli: `main.rs`, `player.rs`, `camera.rs`.
- Verificato: il player si assesta a y=0.850 (capsula r=0.35, semi-lunghezza 0.5).

## v0.0.0.2 — Fase 0 (2026-11-04)

- fix: inserito `CameraRenderGraph::new(Core3d)` esplicitamente prima di `Camera3d`
  per evitare il warning spurio dell'hook di spawn in Bevy 0.20.
- Nota successiva: il warning "render graph not configured" all'avvio è in realtà
  rumore upstream di Bevy 0.20 (si riferisce a entità Observer interne, non alla nostra
  camera). Il fix sopra è superfluo ma innocuo; la fonte è documentata nel codice.

## v0.0.0.1 — Fase 0: Bootstrap (2026-11-04)

- Progetto scaffoldato: Rust + Bevy 0.20.1.
- Finestra 1280×720 con titolo "Planet One".
- Scena base: cubo placeholder (personaggio), piano terra, luce ambientale + direzionale con ombre.
- Camera terza persona statica (il follow arriva in Fase 1).
- Licenza doppia MIT OR Apache-2.0, README, template issue/PR, convenzioni versioning.
