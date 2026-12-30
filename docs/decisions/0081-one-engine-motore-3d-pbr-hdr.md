# ADR-0081: OneEngine — Motore 3D PBR HDR su misura da zero e prestazioni ad alto frame rate

- Stato: accettato
- Data: 2026-12-30
- Versione: v0.0.101.0

## Contesto

Per compiere un salto generazionale nella resa fotorealistica di Planet One — terreno continuo
multi-bioma senza cuciture, prato 3D massivo su GPU, alberi botanici multi-ordine, acqua 3D con
onde di Gerstner e riflessi screen-space, ombre puntiformi cubemap, nubi volumetriche raymarched,
raggi crepuscolari, skin/cloth/hair/eye PBR dedicati, Foot-IK analitico e post-processing HDR AgX —
eliminando contemporaneamente i colli di bottiglia CPU delle viste multiple e dell'overhead generico
del precedente framework, si è deciso di costruire da zero un motore di gioco 3D completo in Rust
su misura per Planet One (`crates/one_engine`, auto-contenuto con il sub-crate delle macro in
`crates/one_engine/macros` ed estraibile come repository Git autonomo tramite
`scripts/extract_one_engine.sh`), rimuovendo del tutto le dipendenze da `bevy`, `avian3d` e
`bevy_egui` e mantenendo invariati al 100% trama, quest, dialoghi, meccaniche, controlli, IA locale,
voci, salvataggi e fisica di camminata.

## Decisione

### 1. Core di `OneEngine` (`crates/one_engine/`, `crates/one_engine/macros/`)
- **ECS Sparse-Set cache-friendly** (`src/ecs/`): allocatore atomico lock-free delle entità con
  generazioni a 64 bit (`World::reserve_entity` + `flush_reserved`), colonne tipizzate contigue
  `ComponentColumn<T>` con change-detection per entità (`Added<T>`, `Changed<T>`) e contatori
  monotonici di struttura/scrittura (`structural_epoch`, `write_count`), cache diretta `NonNull`
  dei puntatori alle colonne pre-risolta una sola volta per sistema in `Query` / `QueryIter` (zero
  lookup `HashMap<TypeId>` o downcast dinamici nei loop per entità), propagazione gerarchica
  `ChildOf`/`Children` su colonne disgiunte pre-risolte, schedulatore deterministico (`First`,
  `PreUpdate`, `FixedUpdate` a 64 Hz con interpolazione visiva, `Update`, `PostUpdate`, `Last`),
  macchine a stati (`States`, `OnEnter`, `OnExit`), code messaggi a doppio buffer ed eventi
  osservati (`On<E>`).
- **Finestra, input, asset, audio 3D e UI**: ciclo finestra `winit 0.30.13` + modalità headless
  con pacing GPU a 2 fotogrammi (`SubmissionIndex`), caricamento asset tipizzato con generazioni
  e scaricamento automatico dalla RAM per risorse `RENDER_WORLD`, audio spaziale 3D posizionale su
  `rodio 0.22.2` con attenuazione subacquea e ducking, integrazione diretta `egui 0.36.2` su `wgpu`.

### 2. Fisica 3D, Animazione Scheletrica glTF e Foot-IK
- **Fisica 3D e Broad-Phase BVH condivisa** (`src/physics.rs`, `parry3d 0.31.1`): collider
  `TriMesh`, capsule, cilindri, sfere, cuboidi e scafi convessi (`convex_hull` 3D incremental);
  character controller cinematico `MoveAndSlide` con depenetrazione iterativa e scivolamento multi-piano;
  `SharedSpatialBvh` che separa l'albero statico `Bvh` binned del mondo (~2.750 collider statici)
  dalla lista dinamica (~50 personaggi/animali) con guardia `O(1)` sui contatori di scrittura delle
  colonne, evitando scansioni ridondanti sulle centinaia di raycast/shapecast per fotogramma.
- **Animazioni `.gltf`/`.glb` e Foot-IK analitico a 2 ossa** (`src/anim.rs`, `src/foot_ik.rs`):
  loader nativo `.gltf`/`.glb` con cache GPU condivisa `GltfRuntimeCache`, cross-fade LERP/SLERP
  multi-traccia (`AnimationPlayer`, `AnimationTransitions`), normalizzazione dei quaternioni contro
  la deriva di scala nelle pose procedurali e solver `FootIkRig` in `PostUpdate` che adatta bacino,
  ginocchia (legge dei coseni) e caviglie (±28°) a gradini, pendii e rocce entro 26 m dalla camera.

### 3. Renderer PBR HDR Forward+ in `wgpu 30` (Vulkan / DX12 / Metal)
- **Pipeline HDR completa** (`src/render/`): target `Rgba16Float` con scala di rendering interna
  (`100% / 75% / 50%`), hardware instancing automatico ordinato per `(double_sided, materiale, mesh)`
  in un unico upload `instances_vbuf` per fotogramma, slot uniform/bind-group preallocati per tutte
  le viste d'ombra (zero allocazioni Vulkan per frame).
- **Ombre solari e puntiformi**: 4 cascate CSM stabilizzate su texel in atlante `4096×4096`
  `Depth32Float` con filtro PCF 12-tap disco di Vogel + normal-offset bias + contact shadows screen-space;
  atlante `2048×2048` per fino a 10 luci puntiformi simultanee con ombra mediante **cubemap
  prospettiche lineari a 6 facce `90°`** (tile `256×256`, culling per faccia), eliminando ogni
  distorsione sulle pareti interne.
- **Domini materiali PBR dedicati**: GGX multi-scattering + IBL emisferica cielo/rimbalzo al suolo
  attenuata negli interni e sottoterra; subsurface scattering avvolgente per la pelle (`Skin`) e il
  fogliame in controluce (`Foliage`), sheen microfibra Charlie + micro-trama tessile procedurale per
  gli abiti (`Cloth`), riflesso anisotropo Kajiya-Kay per i capelli (`Hair`), clearcoat corneale
  per gli occhi (`Eye`), bagnato dinamico sotto la pioggia, accumulo neve orientato per normale e
  supporto runtime per shader `.wgsl` esterni compilati su misura (`WgslShader`).
- **Terreno splatting a 5 biomi, 131.072 fili d'erba 3D GPU e alberi botanici** (`src/terrain.rs`,
  `src/trees.rs`, `src/pbr.rs`, `crates/one_engine/src/render/shaders.rs`): mappa di controllo
  continua a 5 biomi (prato, sentiero, sabbia, roccia stratificata triplanare, sottobosco) fusa per
  altezza delle cavità + dettaglio micro/macro anti-tiling; campo anulare attorno alla camera fino a
  `131.072` fili d'erba e fiori di campo 3D curvi a 7 vertici generati interamente nel vertex shader
  con vento FBM, calpestamento del giocatore e auto-ombreggiatura dalle cascate CSM e dalle nubi;
  abeti e tutte e 3 le specie di latifoglie (betulla, quercia, castagno/faggio) con tronchi e rami
  3D rastremati multi-ordine, radici contraffortate e atlanti procedurali `512×512` di rametti
  fogliari seghettati con nervature.
- **Architettura 3D scolpita e Acqua 3D Gerstner + SSR** (`src/buildings.rs`, `src/interiors.rs`):
  coppi 3D estrusi sui tetti, stipiti/architravi e conci angolari in pietra, telai a croce con vetri
  riflettenti, camini in muratura e arredi torniti; mare, laghi e ruscelli con dislocazione 3D a
  4 treni d'onda di Gerstner, assorbimento volumetrico Beer-Lambert, rifrazione distorta del fondale
  con aberrazione cromatica, caustiche solari animate, riflessi screen-space raymarched (SSR),
  frangenti spumeggianti sulla battigia e increspature interattive attorno al giocatore.
- **Atmosfera, Nubi Volumetriche 3D e Post-Processing Cinematografico** (`post_shader.rs`):
  scattering fisico Rayleigh/Mie giorno-tramonto-notte, luna craterizzata illuminata dalla fase
  reale, campo stellare, **nubi cumulo volumetriche 3D raymarched** con silver-lining Henyey-Greenstein
  e ombre delle nubi proiettate sul terreno, **raggi crepuscolari (God-Rays)** radiali occlusi dal
  depth buffer, **GTAO** multi-direzione sul buffer di profondità, **Dual-Kawase HDR Bloom** a 5 mip
  con filtro anti-luccichio di Karis, auto-esposizione adattiva morbida, tonemapping cinematografico
  **AgX** con punch cromatico, **FXAA/SMAA**, **CAS** (Contrast Adaptive Sharpening) e dithering
  triangolare anti-banding.

## Conseguenze e Risultati (NVIDIA GeForce RTX 3080 Ti, 1920×1080, mediana su 3 giri / 36 misure per vista)

Tutti i **388 test automatici** (`6` in `one_engine` + `382` in `planet-one`, incluse tutte le prove
fisiche di camminata `walk_test.rs` su scale, torri, soffitte, grotte e letti), l'audit geometrico
`/appoggi` (`204/204` oggetti appoggiati, `0` sepolti, `0` sospesi) e i copioni del pilota automatico
(`giro`, `movimento`, `combattimento`, `camminata-discesa`, `acqua`, `b-mare-tramonto`,
`atto1-orizzonte`, `beta-068-fuoco`) passano con **`0` fallimenti**.

A parità di hardware (`RTX 3080 Ti`) e risoluzione (`1920×1080`), `OneEngine` supera nettamente il
precedente motore Bevy ottimizzato (`v0.0.100.0`, ADR-0080) su **tutte** le viste nonostante il
massiccio incremento di complessità geometrica e illuminotecnica:

| Vista (`prove/fps-fase5.txt`) | Bevy Alto (ADR-0080) | **`OneEngine` Alto** | Diff. Alto | Bevy Medio (ADR-0080) | **`OneEngine` Medio** | Diff. Medio | **`OneEngine` Integrata** |
|---|---:|---:|---:|---:|---:|---:|---:|
| `porto-sera` | 135,0 FPS | **326,5 FPS** | **+141,9%** | 129,0 FPS | **336,0 FPS** | **+160,5%** | **524,0 FPS** |
| `paese-giorno` | 145,0 FPS | **239,0 FPS** | **+64,8%** | 148,0 FPS | **247,0 FPS** | **+66,9%** | **402,0 FPS** |
| `forno-dentro` | 128,0 FPS | **223,0 FPS** | **+74,2%** | 135,0 FPS | **226,5 FPS** | **+67,8%** | **423,5 FPS** |
| `campagna-giorno` | 142,5 FPS | **222,0 FPS** | **+55,8%** | 150,0 FPS | **234,0 FPS** | **+56,0%** | **417,0 FPS** |
| `paese-sera` | 128,0 FPS | **212,0 FPS** | **+65,6%** | 147,0 FPS | **243,0 FPS** | **+65,3%** | **296,0 FPS** |
