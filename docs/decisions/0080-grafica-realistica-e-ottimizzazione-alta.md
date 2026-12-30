# ADR-0080: Grafica realistica PBR, shader atmosferici e ottimizzazione del preset Alto

- Stato: accettato
- Data: 2026-12-30
- Versione: v0.0.99.1 (`feat/grafica-realistica`)

## Contesto

Il progetto puntava a portare l'aspetto visivo del mondo di Planet One verso una resa realistica PBR
(ADR 0015) senza alterare trama, quest, dialoghi, meccaniche di gioco, fisica di camminata o formato
dei salvataggi, mantenendo al contempo un frame rate elevato e costante anche sul preset **Alto** a
1920×1080.

## Decisione

### 1. Volta celeste, illuminazione, ombre e post-processing
- **Volta celeste fisica** (`assets/shaders/sky_dome.wesl`, `src/sky.rs`, `src/daynight.rs`): cupola
  `SkyDome` (`NotShadowCaster`, `NotShadowReceiver`) con diffusione atmosferica Rayleigh/Mie, aurora e
  tramonto dorato con Cintura di Venere, disco solare con limb-darkening e corona, luna 3D con mari e
  crateri illuminata dalla direzione reale del sole, volta stellata rotante a 48°N con Via Lattea e
  nuvole dinamiche estratte in una texture panoramica 1024×256 `RENDER_WORLD` prima di liberare
  `SkyTexture` dalla RAM (ADR 0056).
- **Ombre, occlusione e nitidezza** (`src/graphics.rs`, `src/weather.rs`): `ShadowFilteringMethod::Gaussian`
  sui preset Alto e Medio, `ContactShadows`, `ScreenSpaceAmbientOcclusion` (GTAO `High`), `Bloom`
  naturale calibrato (`0.11`), `ContrastAdaptiveSharpening` (`0.24` al 100%, `0.42` sotto il 100%) e
  prospettiva aerea con forward-scattering Mie in `DistanceFog`.

### 2. Acque, terreno PBR, bagnato dinamico e vento su GPU
- **Mare, battigia e corsi d'acqua** (`assets/shaders/distance_fade.wesl`, `assets/shaders/stream.wesl`,
  `src/terrain.rs`, `src/water.rs`): sostituita la piastrella ripetuta 8×8 m del mare con onde lunghe
  analitiche Gerstner multi-scala + increspature capillari FBM contro-scorrente, anti-aliasing
  speculare con la distanza (Toksvig), riflessi di Fresnel e assorbimento Beer-Lambert dalla secca
  turchese al blu profondo (`ATTRIBUTE_UV_1` sui quad costieri suddivisi); schiuma di battigia con treni
  d'onda frangenti e sabbia bagnata scurita; ruscello con doppia onda analitica e caustiche solari senza
  riscritture CPU dei materiali a ogni fotogramma.
- **Mappe PBR procedurali solo GPU e pioggia** (`src/pbr.rs`, `src/nature.rs`, `src/animals.rs`,
  `src/weather.rs`): generate all'avvio con mipmap e filtro anisotropico 16× (`RENDER_WORLD`) le mappe
  albedo/normal/ARM per terra battuta con ciottoli (`dirt_material`), cortecce di betulla e quercia
  (`bark_detail_maps`), chiome (`leaf_detail_maps`) e manti di lana/pelo (`coat_detail_maps`), oltre a
  normali morbide sui modelli `.glb` degli erbivori, occlusione ambientale nei vertici di terreno e
  alberi e bagnato dinamico quantizzato sotto la pioggia (`update_surface_wetness`).
- **Vegetazione scolpita e vento su GPU** (`assets/shaders/foliage_wind.wesl`,
  `assets/shaders/foliage_wind_prepass.wesl`, `src/nature.rs`, `src/seasons.rs`): `FoliageWindMaterial`
  anima chiome, cespugli, ciuffi d'erba arcuati a 12 fili, fiori a 5 petali e massi stratificati
  direttamente nel vertex shader (inclusi shadow-map e prepass SSAO), a costo CPU nullo e con radici e
  tronchi fermi a terra.

### 3. Architettura, oggetti, armi, fuoco, fumo e cinematica personaggi
- **Architettura, arredi, armi e volatili** (`src/buildings.rs`, `src/interiors.rs`,
  `src/world_props.rs`, `src/equipment.rs`, `src/combat.rs`, `src/animals.rs`): spessore dei tetti con
  sottogronda, mantovane e colmo, conci angolari sulle case intonacate, scuri falegnamati a Z,
  ferramenta in ferro battuto sulle porte, lampioni e lanterne a gabbia fusi in poche mesh, bancarelle
  con cassette scolpite, incudine in ferro battuto su ceppo cerchiato, spade a sezione romboidale,
  ascia barbuta, arco ricurvo, scudo convesso borchiato, frecce impennate, galline anatomiche loftate in
  3 mesh, uccelli con ali profilate e farfalle a 4 ali.
- **Fumo volumetrico e fiamme multistrato** (`assets/shaders/smoke_wisp.wesl`, `src/hut.rs`,
  `src/village_life.rs`, `src/forge.rs`): `SmokeMaterial` + `SmokePalette` preallocata (zero
  `Assets::add` o `Assets::get_mut` a runtime) con decadimento radiale morbido, turbolenza FBM 3D e
  illuminazione reale giorno/notte; falò con pietre sfaccettate, ceppi carbonizzati, tizzoni, lingue di
  fuoco additive e faville a spirale; torce in ferro battuto; forgia con carbone coke sfaccettato e
  colata fusa ribollente.
- **Cinematica e animazioni** (`src/animation.rs`, `src/player.rs`, `src/pose.rs`): durate di
  transizione contestuali (scattanti per attacchi/colpi/salto, morbide per i cambi d'andatura),
  inclinazione fisica in curva durante la corsa, ammortizzamento elastico all'atterraggio, micro-respiro
  asincrono e sguardo procedurale collo/testa verso il giocatore vicino o in dialogo.

### 4. Ottimizzazioni CPU e GPU per il preset Alto
- **Fusione statica e taglio delle viste d'ombra ridondanti**: lampadari interni fusi in 3 mesh con
  `InnerMesh` + `NotShadowCaster` (da 11 a 4 entità per stanza, nascosti oltre 30 m), panchine fuse in 2
  mesh, cartelli fusi, varianti di rocce e fiori per riquadro fuse in una sola mesh per materiale, LOD
  `ico(1)` senza ombre per le rocce lontane (`FarTrees`), `NotShadowCaster` su scuri a filo muro e
  cespugli ravvicinati.
- **Budget intelligente delle viste d'ombra puntiformi** (`graphics::budget_point_shadows`): sul preset
  Alto tre cascate solari 4096×4096 Gaussian fino a 145 m + la luce puntiforme più vicina entro 18 m con
  cubemap d'ombra completa (compresi i lampioni stradali); la seconda cubemap (sei viste CPU extra) si
  attiva solo per una seconda sorgente entro 2,2 m dalla camera (es. lanterna/lume in prima persona),
  evitando che il lampadario del piano superiore oltre il solaio dimezzi il frame rate.
- **Eliminazione di lavoro per-frame inutile**: arresto delle scritture `Changed<PointLight>` e
  `Changed<Transform>` su lampioni a regime, focolari spenti o lontani, forgia lontana, gabbiani e
  uccellini nascosti di notte e ali ferme; buffer su stack senza allocazioni heap in `pose::model_rotation`.

## Risultato (NVIDIA GeForce RTX 3080 Ti, 1920×1080, thin-LTO, mediana su 3 giri / 36 misure per vista)

| Vista (`prove/fps-fase5.txt`) | Alto prima | **Alto dopo** | Diff. Alto | Medio prima | **Medio dopo** | Diff. Medio |
|---|---:|---:|---:|---:|---:|---:|
| `paese-sera` | 98,5 FPS | **128,0 FPS** | **+29,9%** | 147,0 FPS | **147,0 FPS** | 0,0% |
| `forno-dentro` | 104,5 FPS | **128,0 FPS** | **+22,5%** | 132,0 FPS | **135,0 FPS** | **+2,3%** |
| `porto-sera` | 110,5 FPS | **135,0 FPS** | **+22,2%** | 128,5 FPS | **129,0 FPS** | **+0,4%** |
| `paese-giorno` | 150,5 FPS | **145,0 FPS** | −3,7% | 153,0 FPS | **148,0 FPS** | −3,3% |
| `campagna-giorno` | 159,0 FPS | **142,5 FPS** | −10,4% | 141,5 FPS | **150,0 FPS** | **+6,0%** |
