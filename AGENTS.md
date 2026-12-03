# AGENTS.md — Planet One

Istruzioni del progetto per ogni assistente di programmazione (Claude Code, Codex, Gemini CLI, Cursor…).
È il riferimento unico: `CLAUDE.md` rimanda qui. Le modifiche alle regole vanno in questo file.

RPG 3D open source, grafica realistica PBR in corso (ADR 0015), terza persona. Rust + Bevy 0.20.1, fisica Avian 0.8, UI egui (bevy_egui 0.43).

## Stato e roadmap

- Roadmap e stato reale delle fasi: [docs/ROADMAP.md](docs/ROADMAP.md).
- Ultima fase completata: giro completo dei copioni (i soccorritori aspettati dove si fermano) e Fase 5 rimisurata sulla RTX: Medio invariato, luci puntiformi senza costo (`v0.0.94.1`, ultimo rilascio; ADR 0073). Prima: trama, la partenza dal Prologo il 1° giugno (una data fissa già passata porta all'anno dopo, `missions::jump`) e Gaspare ed Ettore che scendono sulla spiaggia al risveglio (`awakening::RESCUERS`; `v0.0.94.0`; ADR 0074). Prima: Fase 5, quarto giro: niente ombre del sole nel preset Integrata (+12–71% sulla Intel), e il gioco messo in pari con la trama riscritta: Hanna, Tiro-Scheria e Cassia a sud, Agnese da ovest, il Viandante dice «Fermalo» e chiude secondo l'esito (`docs/VERIFICA-TRAMA.md`; `v0.0.93.0`; ADR 0073). Prima: Fase 5, terzo giro: sulla Intel integrata il costo nascosto era la luce del cielo rifiltrata a ogni fotogramma, ora filtrata una volta (`sky::freeze_sky_light`), e i mobili interni nascosti da lontano (`graphics::hide_far_interiors`); +21–65% sulla Intel (`v0.0.92.0`; ADR 0073). Prima: Fase 5, secondo giro: misure (RTX limitata dal processore, Intel dalla geometria), profilazione (`--features profiling`, `scripts/riassumi_trace.py`, `PLANET_ONE_CONTA_MOSSI`), tre tagli di lavoro inutile (`v0.0.91.0`; ADR 0073). Prima: Fase 5, primo giro: una sola luce puntiforme con ombra entro 12 m nel Medio, luci spente nascoste, strumenti di misura (`graphics::point_shadow_budget`, `hide_dark_lights`, `scripts/misura_fps.sh`; `v0.0.90.0`; ADR 0073). Prima: 15.33, TAB nella shell: completa comandi, argomenti fissi e nomi del mondo (`src/shell_complete.rs`; `v0.0.89.0`). Prima: 15.32, schede AMD (ROCm) e microfono (whisper già pronto) installati dal gioco (`install::install_rocm`, `install_microphone`; `v0.0.88.0`; ADR 0072). Prima: 15.31, l'IA si installa dal gioco: proposta al primo avvio con il consiglio sull'hardware, progresso dei download, gestione dei modelli (`src/ai/install.rs`, `setup_ui.rs`; `v0.0.87.0`; ADR 0072). Prima: 15.30, la refurtiva dei bauli: ciò che si prende dal baule di qualcuno è confiscato all'arresto (`Thievery.stolen_items`, `thievery::owned_chest`; `v0.0.86.0`); note per la Fase 5 in `docs/perf/NOTE-FASE-5.md`. Prima: 15.29, il tettino del pozzo della piazza ferma la camera (`buildings::well_roof_hull`; `v0.0.85.0`). Prima: 15.28, copioni rimessi in pari: regali davanti all'abitante, ronde che si fermano solo se ti vedono, foto di riferimento aggiornate (`v0.0.84.0`). Prima: 15.27, pesci veri nel laghetto: quattro specie con pinne, coda, occhi e squame (`src/fish.rs`; `v0.0.83.0`). Prima: 15.26, la refurtiva: monete rubate confiscate all'arresto (`Thievery.stolen_coins`; `v0.0.82.0`). Prima: 15.25, lamenti del giocatore colpito in combattimento (`fire_sound::hurt`; `v0.0.81.0`). Prima: 15.24, il cavo di rame della Camera di Risonanza: si riconosce, si accende con la scintilla verso est e si esamina (`places::resonance_cable`; `v0.0.80.0`). Prima: 15.23, le mucche e le pecore spaventate escono dal pascolo e tornano da sole, con una mappa del cammino tutta loro (`nature::animal_map`; `v0.0.79.0`). Prima: 15.22, edifici: terreno attorno alla grata e sopra la Camera di Risonanza, ponte dei portoni, camini cavi, forgia del fabbro, lampadari (`v0.0.78.0`). Prima: 15.21, le guardie: corrono contro i banditi che inseguono il giocatore, e chi le aggredisce viene arrestato (cella, multa, fuori dalla caserma) (`v0.0.77.0`; ADR 0071). Prima: 15.20, suoni del fuoco: crepitio dei fuochi vicini e lamenti del giocatore che si scotta, con la sua voce (`v0.0.76.0`). Prima: 15.19, il faro: finestre vere lungo la chiocciola, stanza di guardia, cabina di vetro col braciere, fascio solo sul mare (`v0.0.75.0`). Prima: 15.18, acqua: ruscello in un canale sempre visibile fino al mare, con la schiuma che scorre, la sorgente, i pozzi profondi con l'acqua (`v0.0.74.0`; ADR 0070). Prima: 15.17, una voce per ogni personaggio (profili in `assets/audio/voci/profili.txt`), oggetti al loro posto dopo un cambio di regione, pacchetto Linux per glibc 2.35 (`v0.0.73.0`, `v0.0.73.1`; ADR 0068, 0069). Prima: 15.16, movimento e acqua: camera senza tremolio, gradini veri, collisioni come la mesh, posizioni C/X con la barra Nascosto/Visto, karma nell'HUD, pose dal codice, fondale profondo e nuoto sott'acqua (`v0.0.72.0`; ADR 0066, 0067). Prima: 15.15, misure delle prestazioni, segnalazioni F12 private e correzioni della beta 068 (`v0.0.71.x`, ultimo rilascio `v0.0.71.1` con la correzione delle viste d'ombra che restavano nel render; ADR 0064, 0065). Prima: 15.14, camminata regolare e VSync di base (`v0.0.70.0`). Prima: 15.13, Ollama avviato e chiuso dal gioco (`v0.0.69.x`, ADR 0063).
- Crediti e licenze di tutti gli asset: [CREDITS.md](CREDITS.md).
- Storia dei rilasci: [CHANGELOG.md](CHANGELOG.md). Schema versioni: [docs/VERSIONING.md](docs/VERSIONING.md).

## Comandi

```bash
cargo run            # dev
cargo run --release  # ottimizzata
cargo fmt            # formattazione (obbligatoria prima di ogni commit)
cargo clippy         # linter (deve essere pulito prima di ogni commit)
```

Su Linux servono `libudev`, `alsa` e un driver Vulkan.

## Versioning

- Formato `vMAJOR.MINOR.FEATURE.BUGFIX`.
- `Cargo.toml` riporta solo i primi tre segmenti (es. `0.0.5` per `v0.0.5.0`). Il quarto vive nei tag e in CHANGELOG.
- Branch principale: `main`. Tag solo su `main`, dopo verifica manuale della build.

## Commit e branch

- Un commit per feature o fix. Messaggio in inglese, formato `feat(area): descrizione`, `fix(area): ...`, `chore(area): ...`.
- Branch: `feat/<slug>`, `fix/<slug>`, `chore/<slug>`.
- Non committare: `context/` (esportazioni di sessione), `target/`, database o dati di opencode.

## Verifica

- `cargo test`: test logici e geometrici, compresa la prova di camminata con fisica vera (`walk_test.rs`).
- `scripts/beta_check.sh`: copioni del pilota automatico in `prove/*.txt` (rapporto in `prove/out/RAPPORTO.md`); un copione nuovo per ogni bug riprodotto.
- Verifica manuale con `cargo run`:
- nessun panic nei log;
- log di riferimento: `[INPUT]`, `[EVENT]`, `[CURSOR]`, `[QUEST]`; `grep "\[QUEST\]" run.log`;
- comportamento descritto nel README (controlli, quest "Denaro Rubato").

## Architettura

- `src/main.rs`: stati dell'app (`MainMenu`, `Loading`, `Playing`, `Paused`, `Journal`, `Wait`, `Map`, `Chat`, `Inventory`, `Character`, `Container`, `Lockpick`, `Awakening`, `Shell`, `Shop`, `BugNote`, `Resetting`) e cablaggio dei sistemi.
- `src/scene.rs`: costruzione e reset della scena.
- `src/region.rs`: regioni del mondo (Isola di Fontevivo, Continente del Nord): misura e passo del terreno, file dei dati, punto d'arrivo; viaggio in `save::start_travel` (ADR 0033). Dati del continente in `assets/world/nord/` e `debug/placements-nord.txt`, generati da `scripts/gen_nord.py`.
- `src/terrain.rs`: heightmap → mesh e collider, hot-reload; `src/water.rs`: alture, scogliere, ruscello, onde da `assets/world/isola.txt` (ADR 0026). Il ruscello scorre in un canale fino al mare con lo shader `assets/shaders/stream.wesl` (`terrain::StreamMaterial`); il suo nastro ha il riquadro del terreno, così lo ordina solo il `depth_bias` (valori degli strati in ADR 0070). `src/spring.rs`: la sorgente (polla, pietre, bolle, gorgoglio).
- `src/player.rs`: movimento, salto (prenotato in `PreUpdate`, `JumpRequest`), corsa, ground-check, gradini in su e in giù (`step_up`, `support_drop`), nuoto e immersione (in `FixedUpdate`, character controller kinematico).
- `src/stance.rs`: posizioni (C accovacciati, X sdraiati, capsula più bassa con i piedi fermi) e panchine (E per sedersi); `src/pose.rs`: pose costruite girando le ossa sopra le clip (accovacciato, sdraiato, a galla, bracciata, seduto, a letto); `src/stealth.rs`: barra Nascosto/Visto (consapevolezza di nemici, guardie e abitanti) e karma nell'HUD (ADR 0066).
- `src/seabed.rs`: fondale del mare dell'isola fino a 30 m, anello di fondale oltre la griglia e confine del mare a 200 m dalla costa (ADR 0067).
- `src/camera.rs`: orbita, terza e prima persona; segue il `Transform` interpolato del corpo, non il `GlobalTransform` (un fotogramma indietro), con smorzamento indipendente dagli FPS; `/vista/scossa` nel pilota.
- `src/entities.rs`: NPC, nemico, dialogo.
- `src/inventory_ui.rs`: inventario (tasto I), filtri, icone egui; icone in `assets/textures/icone/` da `scripts/make_item_icons.py`. Ricompense uniche delle secondarie (Lanterna di Tiro, Mantello, Guanti, Arco Maestro, Scudo dell'Orlo, forno di Marta) in `inventory.rs`/`shop.rs` (ADR 0051).
- `src/combat.rs`, `src/inventory.rs`, `src/hud.rs`: combattimento, inventario, HUD.
- `src/quests/mod.rs`: parser dei dialoghi, voci del diario, fumetti (barks), registro quest.
- `src/quests/<quest>/mod.rs` + `assets/quests/<quest>/dialoghi.txt`: logica e testi (modificabili a mano) di ogni quest. Vedi ADR 0003.
- `src/quests/missions.rs` + `assets/quests/prologo/missioni.txt` e `secondarie.txt`: missioni a tappe guidate dai file di testo (storia principale del Prologo, ADR 0034; secondarie, ADR 0036; `eventi.txt`, ADR 0037); scelte `scegli: testo => effetti` e oggetti di trama `inventory::Relic` (ADR 0044); `dai-se-manca:` (oggetto dato solo a chi non ce l'ha) e `regione:` (regione dei punti della bussola, di base l'isola; ADR 0062).
- `src/sky.rs`: cielo da `assets/textures/sky.png` convertito in cubemap a runtime; la luce del cielo si filtra una volta e poi si tiene (`freeze_sky_light`, ADR 0073).
- `src/weather.rs`: meteo deterministico per data (sereno, nuvoloso, pioggia, temporale, nebbia, neve), temperatura, vento, nebbia di distanza, particelle di pioggia/neve, neve a terra, suoni sintetizzati in locale (ADR 0014).
- `src/seasons.rs`: stagioni visibili (tinte erba/chiome, fiori, neve a terra e sui tetti, foglie che cadono) da `look(giorno)`, ADR 0012.
- `src/daynight.rs`: orologio (1 h = 60 s), data e stagioni (`GameDate`), alba/tramonto stagionali (ADR 0011), sole/luna (luci e dischi), stato `Wait` (tasto T).
- `src/figure.rs`: personaggi glTF CC0 con scheletro comune in `assets/models/characters/` (composti da `scripts/build_characters.py` partendo da `assets_src/`, non in git), clip di riposo e oggetti agganciati alle ossa delle mani (ADR 0015).
- `src/pbr.rs`: materiali PBR condivisi (texture CC0 Poly Haven in `assets/textures/pbr/`, `scripts/fetch_pbr_textures.py`); `src/trees.rs`: abeti con corteccia e rami a carte (ADR 0016).
- `src/par.rs`: calcolo in parallelo deterministico (`par::map`, `par::collect`) per la generazione all'avvio; mesh e texture solo GPU con `pbr::gpu_only`/`pbr::load_gpu` (ADR 0056).
- `src/graphics.rs`: impostazioni grafiche del menu Esc (`GfxOptions` in `AudioSettings`), applicate a camera, sole e particelle; Fase 5 (ADR 0073): poche luci puntiformi con ombra e vicine (`point_shadow_budget`, `point_shadow_range`), luci spente nascoste (`hide_dark_lights`), mobili interni nascosti da lontano (`hide_far_interiors`, `InnerMesh`), interruttori di misura `PLANET_ONE_SENZA`/`OMBRE`/`OMBRE_PUNTI`/`MAPPA_PUNTI`/`RAGGIO_PUNTI` e `scripts/misura_fps.sh`; preset «Integrata» scelto da solo sulle schede integrate e su llvmpipe, se la grafica non è mai stata scelta (ADR 0057); texture ridotte in `assets/textures/pbr/half/` da `scripts/make_half_textures.py`.
- `src/render_scale.rs`: scala di rendering (100/75/50%, `gfx_render_scale`): sotto il 100% la camera 3D disegna su un'immagine stesa sulla finestra da una camera 2D, che riceve il contesto egui (ADR 0058); le query sulla camera di gioco vanno filtrate con `With<Camera3d>`. Al ritorno al 100% va segnalata cambiata la `Projection` della camera: Bevy non ricalcola il target per un solo cambio di `RenderTarget`.
- `src/animation.rs`: macchina a stati delle animazioni per tutti i personaggi, velocità misurata dallo spostamento (ADR 0017).
- `src/nature.rs`: boschi, cespugli, rocce, fiori ed erba a riquadri, da `assets/world/isola.txt` (ADR 0027).
- `src/ambience.rs`: suoni d'ambiente e passi per superficie, sintetizzati in locale (ADR 0028; su moli e barche il passo è di legno se un collider regge i piedi); `src/animals.rs`: mucche, pecore, galline, gabbiani, uccelli, farfalle (i pesci del laghetto in `src/fish.rs`: corpo ad anelli con squame, coda, pinne, quattro specie), dati in `assets/world/isola.txt`; modelli da `scripts/build_animals_trees.py` (Blender) partendo da `assets_src/`.
- `src/walk_test.rs`: prova di camminata con fisica vera (solo test) per scale e torri (ADR 0030).
- `src/village_life.rs`: fumo dei camini del paese e torce sulle mura; falò e focolari accesi scottano (`burn_player`, ADR 0064); `src/forge.rs`: la forgia del fabbro (metallo fuso, scintille, fumo; `Interior.forges`); `src/fire_sound.rs`: crepitio dei fuochi vicini (`ambience::synth_fire`) e lamenti del giocatore che si scotta o viene colpito (`ouch`, `hurt`; clip in `assets/audio/voci/giocatore/`, profilo «Giocatore»); carretti, botti, casse, panni e reti sono piazzamenti (`buildings::model`, `scripts/gen_paese.py`).
- `src/places.rs`: luoghi da scoprire e banditi che ricompaiono (ADR 0029), posizioni da `scripts/gen_luoghi.py`, nomi in `isola.txt` (`luogo:`); luoghi scoperti (`Known`) e viaggio veloce dalla mappa (ADR 0037).
- `src/world_props.rs`: alberi, fiori, panchine, lampioni veri creati da `debug/placements.txt`.
- `src/audio.rs`: musica di sottofondo giorno/notte con dissolvenza (OGG in `assets/audio/music/`), volume musiche salvato in `~/.config/planet-one/settings.txt`; audio posizionale (ascoltatore sulla camera, `spatial_once`, ADR 0032).
- `src/hut.rs`: casetta-chiosco del Viandante (mesh con UV dalla foto `assets/textures/capanna.png`, fondamenta e scale di pietra, interni, oggetti con stato `PropState`: porta, finestre, stufa con fumo, luce, serranda) e routine giornaliera del negoziante (`Keeper`). Gli oggetti si usano col mirino (`Interactable.aim`, vedi `entities::interact`).
- `src/map.rs`: mappa (M): camera ortografica dall'alto sulla scena reale + overlay egui (bussola, segnalino); `MapView` per lo zoom.
- `src/debug_place.rs`: modalità debug piazzamenti (F4), file `debug/placements.txt` (riletto all'avvio).
- `src/autopilot.rs`: pilota automatico (`PLANET_ONE_SCRIPT`, ADR 0031): copioni con `vai` (nel paese segue le strade, `villagers::road_route`), `guarda`, `premi` (anche `+`/`-`), `verifica`, stato JSON (fra gli altri `npc:<nome>:sguardo`, `/personaggio/risveglio_pannello`, `/interfaccia/seguita/verso_qui`), foto; `src/bugreport.rs`: F12 «Segnala bug» e copia delle ultime righe del log.
- `src/perf.rs`: misure della riga `[PERF]` (tempi del fotogramma, tick per fotogramma dei mondi principale e del render, viste) e righe `[EVENTO]` (`perf::event`); `src/diagnosis.rs`: comando `diagnosi` che spegne una parte alla volta e scrive `[DIAGNOSI]`, con un contatore a schermo; `src/privacy.rs`: le segnalazioni F12 senza dati personali (percorsi dell'utente, nome del personaggio, chat con la IA). ADR 0065; guida per la prova su Windows in `docs/beta/PROVA-WINDOWS-FPS.md`.
- `src/devtools.rs`: variabili d'ambiente di debug (`PLANET_ONE_HOUR/POS/LOOK`) per provare il gioco e fare screenshot.
- `src/props.rs`: `SnapToGround` (appoggio a terra con le quote di `TerrainField`) e controllo degli appoggi (`GroundCheck`, `GroundLabel`, `audit`: stato `/appoggi` del pilota, `appoggi` nella shell). `TerrainField` è di una regione (`is_current`): al cambio di regione `reset_scene` lo toglie, e nessuno appoggia oggetti su quello dell'altra (ADR 0068).
- `src/voice.rs`: voci dei personaggi (`assets/audio/voci/`, mappa in `assets/quests/<quest>/voci.txt` generata da `scripts/export_voci.py`); profili di voce Piper per personaggio in `assets/audio/voci/profili.txt` (voce base, altezza, velocità, noise, genere; `voice::profile`), uguali per clip e chat, assegnati da `scripts/assign_voci.py`, da ascoltare con `scripts/ascolto_voci.py` (ADR 0069). Ogni personaggio nuovo che parla ha bisogno del suo profilo (lo controlla un test).
- `src/localtime.rs`: ora locale della macchina per salvataggi, debug e log (`libc::localtime_r` su Unix).
- `src/version.rs`: `GAME_VERSION` mostrata nel menu Esc; aggiornare a ogni rilascio.
- `scripts/gen_voci_abitanti.py`: clip delle prime battute degli abitanti e dei congedi (Piper locale), `voice::greeting_clips`/`farewell_clip`.
- `docs/voci/` + `scripts/export_voci.py`: battute per creare le voci; rigenerare dopo aver cambiato `dialoghi.txt`.
- `src/ui_style.rs`: palette, targhette (`plate`) e tema egui condiviso (stesso stile dei dialoghi).
- `src/ai/`: dialoghi con IA SOLO LOCALE (Ollama su loopback, niente TLS/cloud; ADR 0005). Installazione guidata dal gioco (ADR 0072): `install.rs` scarica col `curl` di sistema Ollama, il supporto ROCm per le Radeon, Piper e voci, whisper già pronto per il microfono (hash, scompattamento; i pacchetti aggiuntivi si uniscono alla cartella, `Unpack::Merge`) e i modelli con `/api/pull`, `hardware.rs` misura il PC e consiglia (`advise`, `pick`), `catalog.rs` legge `assets/ai/modelli.txt`, `setup_ui.rs` è la finestra (proposta al primo avvio con `ai_offered`, progresso, gestione dei modelli); prova senza internet con `scripts/prova_ia_installa.sh`. `server.rs` avvia l'Ollama scaricato da `setup_ai.sh --ollama` nella cartella dati su una porta a caso e lo chiude all'uscita, anche dopo un crash (guardiano `--ollama-guard`, job object su Windows; ADR 0063), `ollama.rs` client, `persona.rs` prompt da `assets/ai/<nome>.txt`, `tts.rs` voce con Piper locale (ADR 0006; altezza del profilo e configurazione compatibile per le voci di Piper 1.5, ADR 0069), `stt.rs` microfono con whisper.cpp locale (ADR 0022), `ui.rs` chat; stato `AppState::Chat`.
- `src/main_menu.rs`, `src/settings_ui.rs`, `src/save.rs`: menu principale, impostazioni e salvataggi di testo (ADR 0025).
- `src/character.rs`: statistiche, classi, portata ed effetti (ADR 0024).
- `src/skills.rs`: abilità che crescono con l'uso, livello, Nodi d'Oro e talenti (`train`, `reward`, `rank`; ADR 0038); pannello in `character.rs`.
- `src/vitals.rs`: vigore e magia (`Vitals`, `spend`); barre in `hud.rs` (ADR 0039). `src/thievery.rs`: scasso dei bauli (`AppState::Lockpick`) e borseggio (`F`/`G` alle spalle); refurtiva (`stolen_coins`, `stolen_items` dei bauli con padrone, `owned_chest`) confiscata all'arresto (ADR 0071). Note sulle prestazioni per la Fase 5 in `docs/perf/NOTE-FASE-5.md`.
- `src/magic.rs`: cinque incantesimi (`Z` sceglie, `Q` lancia), dardi, lume, scudo (`ward_factor`; ADR 0041).
- `src/house.rs`: la casa del giocatore sul Poggio del Naufrago (terreno fisso, legname e pietra col tasto `R`, due tappe, piazzamento `casa-naufrago` in memoria; ADR 0042).
- `src/archery.rs`: la Prova dell'Arco, tre anelli lungo il ruscello da centrare in fila (`Trial`; ADR 0043).
- `src/island_life.rs`: casse delle mareggiate, bottino che torna, banditi del pedaggio (ADR 0046); voci e luoghi esplorati in `places.rs`. `src/island_events.rs`: le cose nel mondo degli eventi raccontati (relitto, bottiglia, farfalle, lampione, ronda, torre, serpente di luce, nave fantasma; ADR 0053).
- `src/awakening.rs`: il risveglio sulla spiaggia, creazione del personaggio nella scena (età, indole, nome; `AppState::Awakening`; ADR 0047); Gaspare ed Ettore che scendono sulla spiaggia (`RESCUERS`, ADR 0074). Battute per età `> [giovane] …` nelle missioni.
- `src/cutscene.rs`: scene raccontate (dissolvenza e righe, durata secondo la lunghezza, voce narrante `prologo/narratore-*` da `scripts/gen_voci_prologo.py`) e viaggio alla fine; la partenza dal Prologo (ADR 0048, 0062). `src/lanterns.rs`: la Sera delle Lanterne (piazza piena, lanterne); la Porta Sommersa in `places.rs`. `src/side_scenes.rs`: scene delle secondarie con persone sul posto (duello e strada del Sud, Silvia alla grotta, il paese al molo, predoni del mulino, cena alla locanda; ADR 0052); Camera di Risonanza e grata del pozzo in `places.rs`; casa di pietra (`house::STONE_HOUSE`); tappe aggiunte e migrazione dei salvataggi in `missions::MOVES`.
- `src/diving.rs`: il fiato sott'acqua (tutti, `C`/`Ctrl` in acqua profonda; il talento del Nuoto allunga il fiato), i suoni attutiti (`muffle`) e la cassa sommersa al largo del relitto (ADR 0055, 0067). Legnaia e porticina sono piazzamenti (`buildings::model`); le carte da sfilare in tasca agli abitanti in `karma::POCKET_CLUES`; `tempo: <ora> giugno|estate` in `missions::jump` (data già passata: l'anno dopo, ADR 0074).
- `src/crossing.rs`: la traversata (ADR 0054): due arrivi all'Approdo delle Brume (molo e fonte a gradoni sotto la quercia), la via sotto il mare nei due sensi (gradini oltre la Porta Sommersa, fonte sul continente).
- `src/companions.rs`: compagni Silvia e Guardia Dino (seguono, combattono, si feriscono e si ritirano; viaggiano con te sul continente, `Traveler`; ramo in `villagers::villager_routine`; battute in `assets/world/compagni.txt`; sezione `[compagni]` nei salvataggi; ADR 0049). Armature in `inventory.rs`, Scatto in `player.rs`, Disarmo in `combat.rs`, Calma in `magic.rs`.
- `src/sfx.rs`: suoni sintetizzati di incantesimi, anelli e serrature (`sfx::play`); voci delle battute del Prologo da `scripts/gen_voci_prologo.py` (`voice::line_clip`, ADR 0050). Battute del gioco fuori dalle missioni in `assets/world/battute.txt` (`quests::bark_line`, `[tutti]` per ogni abitante; i fumetti trovano da soli la voce); lessico di pronuncia di Piper in `assets/audio/voci/pronuncia.txt`.
- `src/karma.rs` + `assets/world/segreti.txt`: karma, fiducia per abitante, regali e segreti confidati (`deed`, `trust`; ADR 0040); sblocchi, indizi (`CLUES`) e valori (`deed_as`, `praise`; ADR 0045); scheda «Volti e segreti» in `menu.rs`.
- `src/tailing.rs`: pedinare un abitante la sera (`pedina:` in `abitanti.txt`, fase `Secret` della routine; ADR 0045).
- `src/containers.rs`: inventari dei mobili (`AppState::Container`, capienze, contenuto iniziale; ADR 0023).
- `src/shell.rs`: shell dei trucchi (tasto `\`, `AppState::Shell`, `Cheats` non salvata; ADR 0021); completamento col TAB in `src/shell_complete.rs` (comandi dall'aiuto, argomenti fissi, nomi del mondo in `Vocab`), nel pilota `completa <riga>` e stato `/shell/riga`.
- `src/interiors.rs`: arredi, solai e scale degli edifici (ADR 0019), porte e luci in `world_props.rs`, spiazzi in `terrain.rs`, letti in `abitanti.txt` (`casa:`).
- `src/village.rs` e `src/buildings.rs`: villaggio murato (mura da piazzamenti `muro`, cancelli, edifici procedurali con parti per materiale PBR e UV in metri; ADR 0007, ADR 0016; dati in `assets/world/villaggio.txt`); di notte gli abitanti aprono i cancelli chiusi (`gate_for_villagers`, ADR 0062).
- `src/guards.rs`: le guardie corrono contro i banditi che inseguono il giocatore e, se aggredite, lo inseguono e lo arrestano (multa, ore in cella, fuori dalla caserma); movimento in `villagers::charge`, shell `bandito`, stato `/guardie` (ADR 0071).
- `src/villagers.rs`: abitanti e guardie (turni, `Phase::Rest` alla caserma, posti calcolati dai cancelli e dai camminamenti; ADR 0013) (dati in `assets/world/abitanti.txt`, persona IA in `assets/ai/`), routine e percorsi sulle strade (ADR 0008; il grafo `RoadGraph` collega incroci a T e piazze, ADR 0062); chi parla si volta verso il giocatore (`face_speaker`), un passante nel mirino si ferma; lancia delle guardie dritta in mano o a tracolla (`upright_spears`, `bend_spear_arms`).
- `src/shop.rs`, `src/equipment.rs`, `src/inventory.rs`, `src/combat.rs`: negozi con le monete, armi/scudo/arco impugnabili e frecce (ADR 0009).
- `src/bells.rs`: campana della chiesa sintetizzata e rintocchi alle ore; porto, faro e molo in `buildings.rs`/`world_props.rs` (ADR 0010, `scripts/gen_porto.py`). Il faro: finestre vere scelte lungo la chiocciola (`lighthouse_windows`, gradini da `interiors::helix_steps`), stanza di guardia in cima, cabina di vetro col braciere (`LIGHTHOUSE_FIRE`), fascio acceso solo verso il mare (`update_lighthouse`, `sea_share`).
- `src/menu.rs`: UI egui (menu Esc, dialogo, FPS, diario J, bussola, fumetti).

## Regole di lavoro

- Scrivere in italiano nelle note e nei documenti per l'utente; il codice, i commit e le identificazioni tecniche restano in inglese.
- Mantenere la scelta di avvio: fullscreen di default, F11 per alternare, cursore catturato solo in fullscreen e in gioco.
- Le decisioni significative vanno in `docs/decisions/` come ADR (template nel file del registro).
- Ogni asset nuovo (modello, texture, suono, voce, font) va in `CREDITS.md` nello stesso commit, con autore, licenza e link.
- Non ottimizzare prima della Fase 5 di performance: la priorità è la giocabilità.

## Repository e sincronizzazione

- Remote GitHub: repo privato `planet-one`. Non committare `target/`, `.claude/`, `context/`, log (vedi `.gitignore`).
- Piattaforme: Linux, Windows e macOS costruiti da GitHub Actions a mano (`gh workflow run release.yml -f tag=… -f linux=true -f windows=true`, `.github/workflows/release.yml`, ADR 0004). Linux su Ubuntu 22.04 perché l'eseguibile chiede la glibc del sistema di build (al massimo 2.35). Nel container (glibc 2.43) un pacchetto Linux da pubblicare si costruisce solo con `scripts/package_linux.sh vX.Y.Z.W --glibc-2.35`, che collega contro il sysroot di Ubuntu 22.04 (`scripts/sysroot_jammy.sh`) e prova l'eseguibile con la glibc 2.35; mai con la build semplice. Windows e macOS non sono provabili da Linux.
- Backup su Google Drive: `scripts/sync_drive.sh` (esclude `target/`, worktree e `context/`); provare prima con `--dry-run`.
