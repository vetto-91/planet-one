# Roadmap — Planet One

Roadmap a fasi, con stato reale. Versioning e convenzioni: vedi [VERSIONING.md](VERSIONING.md).
Il dettaglio di ogni rilascio è in [CHANGELOG.md](../CHANGELOG.md); i tag Git `vX.Y.Z.W` sono la fonte di verità.

Strategia: **vertical slice prima**. Una demo giocabile (1 quest, 1 NPC, 1 nemico, inventario minimale) viene prima di contenuti e ottimizzazioni.

## Fasi completate

| Fase | Contenuto | Tag |
|---|---|---|
| 0 — Bootstrap | Finestra Bevy, camera, cubo placeholder, piano terra | `v0.0.0.1`–`v0.0.0.2` |
| 1 — Movimento | WASD in terza persona, orbita camera, gravità, salto, corsa, menu Esc, reset scena, FPS | `v0.0.1.0`–`v0.0.1.4` |
| 2 — Scena | Terreno da heightmap (mesh + collider Avian), cielo procedurale, luci, hot-reload asset | `v0.0.2.0`–`v0.0.2.5` |
| 2.x — Character controller | Kinematico Avian con MoveAndSlide, coyote time, jump buffer, ground-check multi-ray | `v0.0.2.1`–`v0.0.2.5` |
| 3 — Entità | NPC "Viandante" con dialogo, nemico in patrol, interazione E | `v0.0.3.0` |
| 4 — HUD / Inventario / Combattimento | Barra vita, crosshair, inventario con pickup, melee, morte e respawn | `v0.0.4.0`–`v0.0.4.9` |
| 4.x — Camera e input | Prima persona (RMB/V), barre nemico/player, fullscreen F11, cattura cursore, log input | `v0.0.4.2`–`v0.0.4.9` |
| 5 — Vertical slice | Quest "Denaro Rubato", bussola, obiettivi (TAB), loot | `v0.0.5.0` |
| 5.1 — Rifiniture | Diario quest (J), quest in cartelle con dialoghi in file, texture erba e cielo, fumetti NPC/ladro, ciclo giorno/notte (T Aspetta), skin dei personaggi, targhette, tema UI | `v0.0.6.0` |
| 5.2 — Mondo vivo | Colonna sonora con volume, casetta-chiosco esplorabile (porta, interni, stufa con fumo), routine giorno/notte del Viandante, voci dei personaggi, versione nel menu | `v0.0.7.0` |
| 5.3 — Mondo vivo, rifiniture | Interazione col mirino, casetta con serranda/interruttore/finestre e luci con ombre, routine del Viandante v2, voci normalizzate con ducking della musica | `v0.0.8.0` |
| 5.4 — Mappa e strumenti | Mappa dall'alto (M) con bussola e zoom, modalità debug piazzamenti (F4) con file `debug/placements.txt`, vetri e scuri spessi, il Viandante chiude porta e finestre | `v0.0.9.0` |
| 5.5 — Strumenti debug e oggetti veri | Poligono/griglia/linea/gomma/sposta in F4, mappa spostabile, musica notturna, alberi/fiori/panchina/lampione da `debug/placements.txt`, tetto spesso, ronda notturna per la luce | `v0.0.10.0` |
| 5.6 — Isola e rifiniture debug | Terreno a isola (300 m) con mare, F4 col mirino e Ctrl, rotazione con freccia rossa, niente compenetrazioni, niente interazioni attraverso i muri | `v0.0.11.0` |
| 5.7 — Casetta e costa | Interazioni da dentro, finestre a vetro scorrevole + scuri, vista attraverso banco e vetri, mare solo attorno all'isola, barriera di riva, spiaggia di sabbia, F3 leggero | `v0.0.12.0` |
| 5.8 — Interazioni e appoggio | Oggetti a parete con lato d'uso, dialoghi solo col mirino, appoggio a terra esatto all'avvio, pannello F4 stabile | `v0.0.13.0` |
| 5.9 — Multipiattaforma | Windows e macOS (CI), impostazioni per piattaforma, piazzamenti incorporati | `v0.0.14.0` |
| 6.1 — IA locale (testo) | Dialoghi con Ollama solo in locale: "Parliamo d'altro…", repliche suggerite e testo libero, interruttore nel menu | `v0.0.15.0` |
| 6.2 — IA locale (voce) | Risposte dei dialoghi IA lette con Piper in locale, voce per personaggio, `gen_tts_voci.py` locale | `v0.0.16.0` |
| 7.1 — Villaggio | Fontevivo: mura, cancelli, selciato, case, chiesa, cartelli, nome sulla mappa | `v0.0.17.0` |
| 7.2 — Abitanti | 6 abitanti e 4 guardie con saluto scritto, chat IA e voce, routine giornaliera | `v0.0.18.0` |
| 7.3 — Mercato e armi | Negozi con le monete, armi/scudo/arco, mercato in piazza, campi | `v0.0.19.0` |
| 7.4 — Porto e campane | Strada del sud, faro, porticciolo con molo e barche, campane della chiesa | `v0.0.20.0` |
| 8.1 — Calendario (Fase 1) | Data dal 21 marzo anno 0, stagioni, sole e orari stagionali, velocità del tempo; mani ai personaggi, abitanti sul molo | `v0.0.21.0` |
| 8.2 — Stagioni visibili | Tinte di erba e chiome, fiori, neve a terra/tetti/alberi, foglie che cadono, luce stagionale | `v0.0.22.0` |
| 8.3 — Guardie e mura | Guardie su tre turni, casa delle guardie, camminamenti e scale sulle mura, guardie di ronda | `v0.0.23.0` |
| 8.4 — Meteo | Sereno, nuvoloso, pioggia, temporale, nebbia e neve per data, temperatura, vento, particelle, neve a terra, suoni locali | `v0.0.24.0` |
| 9.1 — Personaggi veri | Modelli umani con scheletro CC0, posa di riposo, oggetti alle mani | `v0.0.25.0` |
| 9.2 — Mondo PBR | Texture fotografiche CC0 su terreno ed edifici, abeti veri, rendering HDR con ombre a cascata e occlusione | `v0.0.26.0` |
| 9.2.1 — Rifinitura PBR | Tende, ferro e legno ovunque, sotto-menu impostazioni grafiche | `v0.0.27.0` |
| 9.3 — Animazioni | Camminata, corsa, salto, attacchi, colpiti e morte per tutti i personaggi | `v0.0.28.0` |
| 9.4 — Inventario e FPS | Inventario con categorie, ricerca e peso, barra a 10 tasti assegnabile con icone, VSync e limite FPS | `v0.0.29.0` |
| 10.1 — Mura percorribili | Camminamento continuo, torri attraversabili, ponti sui cancelli, ronde | `v0.0.30.0` |
| 10.2 — Interni degli edifici | Case e chiesa visitabili con più piani, scale, sottotetto, arredi; abitanti a letto | `v0.0.31.0` |
| 10.3 — Chiavi e shell | Abitanti che salgono ai piani, serrature e chiavi, shell dei trucchi | `v0.0.32.0` |
| 10.4 — Microfono locale | Riconoscimento vocale nella chat con whisper.cpp, solo in locale | `v0.0.33.0` |
| 10.5 — Contenitori e faro | Inventari di casse, armadi, botti e scaffali; faro visitabile | `v0.0.34.0` |
| 10.6 — Statistiche e peso | Statistiche del personaggio, limite di peso, zaini ed effetti | `v0.0.35.0` |
| 10.7 — Menu e salvataggi | Menu principale, personaggi, salvataggi di testo permanenti | `v0.0.36.0` |
| 11.1 — Terreno e acque | Alture, scogliere, spiagge, ruscello, laghetto, onde, sentieri | `v0.0.37.0` |
| 11.2 — Vegetazione | Boschi, cespugli, rocce, fiori ed erba alta a riquadri | `v0.0.38.0` |
| 11.3 — Suoni e animali | Suoni d'ambiente sintetizzati, passi per superficie, animali, latifoglie CC0 | `v0.0.39.0` |
| 11.4 — Paese vissuto | Fumo dai comignoli, torce sulle mura, carretti, botti, casse, panni e reti | `v0.0.40.0` |
| 11.5 — Luoghi da scoprire | Campi, fattoria, mulino, torre, rovine, grotta, banditi, santuario, nomi sulla mappa | `v0.0.41.0` |
| 12.1 — Correzioni R1 | Crash F4, ora locale, campana, piazza, collisioni degli animali, caduta | `v0.0.42.0` |
| 12.2 — Scale e torri | Rampe sotto i gradini, fori nei solai, faro più largo, prova di camminata automatica | `v0.0.43.0` |
| 12.3 — Suoni e acqua | Passi nuovi, brusio, mare, nuoto, schizzi e pesci | `v0.0.44.0` |
| 12.4 — Personaggi e combattimento | Nemici che attaccano, banditi di notte, andatura, lanterne, prompt IA | `v0.0.45.0` |
| 12.5 — Interfaccia | Icone degli oggetti a terra, barra rapida nell'inventario, R e Tab nei contenitori | `v0.0.46.0` |
| 12.6 — Voci | Saluti degli abitanti e congedi con voce, generati in locale con Piper | `v0.0.47.0` |
| 12.7 — Rifiniture | Guardie, ombre delle luci, case sul pendio, prima persona | `v0.0.48.0` |
| 12.8 — Tetti | Fessura fra muro e falda chiusa, prova di chiusura | `v0.0.49.0` |
| 12.9 — Mura | Cunei fra mura e torri d'angolo chiusi | `v0.0.50.0` |
| 12.10 — Scuri e camini | Scuri apribili nelle case, camino sopra il focolare | `v0.0.51.0` |
| 12.11 — Focolari e scale | Focolare acceso/spento con fumo, scuri a orario, scale delle mura fuori dalle torri | `v0.0.52.0` |
| 12.12 — Grotta e spada | Grotta con corridoio e camera, arma riposta in corsa | `v0.0.53.0` |
| 12.13 — Rifiniture | Rampa della grotta, spada sulla schiena in corsa, stati salvati di focolari e scuri | `v0.0.54.0` |
| 12.14 — Scuri e gallerie | Scuri aperti dagli abitanti con gesto, gallerie sotterranee della grotta | `v0.0.55.0` |
| 13.0 — Beta test: strumenti | Pilota automatico, stato JSON, verifiche, F12, beta_check con foto di riferimento | `v0.0.56.0` |
| 13.1 — Beta test: bug bloccanti | Morte unica, rete sotto il mondo, imbocco delle gallerie, Viandante al banco, scuri della casetta | `v0.0.57.0` |
| 13.2 — Beta test: primo giro dei sistemi | Turni delle ronde e del faro, nuoto, banditi che non ricompaiono subito, nuovi copioni | `v0.0.58.0` |
| 13.3 — Beta test: prove automatiche e grafica | Pilota senza finestra, a casse mute e senza input, a 720p–4K con FPS; ombre col cielo coperto, pioggia e neve, scala dell'interfaccia, insegne, IA locale col contesto giusto | `v0.0.59.0` |
| 13.4 — Beta test: audio e camera | Audio posizionale (ADR 0032), passi sull'erba, voci che non saturano, camera fuori dalle gronde, intoppi segnalati dal pilota | `v0.0.60.0` |
| 14.1 — Continente del Nord: regione esplorabile | Regioni separate e viaggio con Gaspare (ADR 0033); Piana delle Brume: approdo, bosco di querce e betulle, Grande Lago, Fontebruma, i 16 luoghi | `v0.0.61.0` |
| 14.2 — Continente del Nord: abitanti | I 12 di Fontebruma, Olmo, Nereo, le tre famiglie isolate, Barnaba: case, orari, voci, personalità IA, negozi | `v0.0.61.0` |
| 14.3 — Isola: storia principale del Prologo | Motore di missioni a tappe da file (ADR 0034); Il Nome sulla Sabbia, Le Voci delle Pietre Antiche, Sotto l'Arco dei Sei Gradoni, Oltre il Velo del Nord; il continente si apre con la storia | `v0.0.62.0` |
| 14.4 — Isola: bivi e missioni secondarie | Bivi di «Denaro Rubato» (ADR 0035); undici missioni secondarie degli abitanti (ADR 0036); restano sei secondarie che chiedono sistemi nuovi | `v0.0.62.0` |
| 14.5 — Isola: eventi, luoghi e viaggio veloce | Undici eventi casuali, altre tre secondarie (14 in tutto), luoghi scoperti sulla mappa e viaggio veloce (ADR 0037) | `v0.0.62.0` |
| 14.6 — Isola: abilità e livelli | Sedici abilità che crescono con l'uso (undici allenabili), livello del personaggio, punti statistica, Nodi d'Oro e talenti a ranghi (ADR 0038) | `v0.0.62.0` |
| 14.7 — Isola: vigore, magia, scasso e borseggio | Barre di magia, vita e vigore sopra la barra degli oggetti; serrature dei bauli col gioco dei perni; borseggio e borseggio inverso; missione QS-16 (ADR 0039) | `v0.0.62.0` |
| 14.8 — Isola: karma e segreti | Karma globale, fiducia per abitante, regali, i 26 segreti confidati agli amici, scheda «Volti e segreti» nel diario, prezzi e IA locale che ne tengono conto (ADR 0040) | `v0.0.62.0` |
| 14.9 — Isola: incantesimi | Cinque incantesimi che spendono la magia e allenano Magie, scelti con Z e lanciati con Q (ADR 0041) | `v0.0.62.0` |
| 14.10 — Isola: la casa del giocatore | Terreno fuori dalle mura, legname e pietra da raccogliere, fondamenta e casa visitabile con deposito, missione QS-17 (ADR 0042) | `v0.0.62.0` |
| 14.11 — Isola: la Prova dell'Arco | Tre anelli lungo il ruscello da centrare in fila, missione QS-14 di Silvia (ADR 0043) | `v0.0.62.0` |
| 15.1 — Prologo: oggetti di trama e scelte | Quattordici oggetti di trama («Ricordi»), scelte con effetti nelle missioni secondarie, rito che ferma i banditi (ADR 0044) | `v0.0.63.0` |
| 15.2 — Prologo: segreti, indizi e valori | Sblocchi dei 26 segreti, quattro indizi nei mobili, valori personali degli abitanti, guardie che vedono i furti, fama nei saluti (ADR 0045) | `v0.0.63.0` |
| 15.3 — Prologo: mondo vivo | Voci «?» sui luoghi, luoghi esplorati, bottino che torna, casse delle mareggiate, pedaggio del ponte, risposte con requisito (ADR 0046) | `v0.0.63.0` |
| 15.4 — Prologo: il risveglio | Creazione del personaggio nella scena della spiaggia: età nello Specchio della Marea, indole dai rottami, nome a Gaspare (ADR 0047) | `v0.0.63.0` |
| 15.5 — Prologo: storia principale e partenza | Salti di tempo e meteo di scena, Disco di Tiro, stele del Cenote, Quipu Maestro e Porta Sommersa, doni della Sera delle Lanterne, partenza per la via del mare o delle profondità con scena raccontata (ADR 0048) | `v0.0.63.0` |
| 15.6 — Prologo: sistemi rimasti | Armature, Scatto e Disarmo, compagni Silvia e Dino, letto di casa, magia insegnata da Agnese e incantesimo Calma (ADR 0049) | `v0.0.63.0` |
| 15.7 — Prologo: voci, suoni e ronde | Voci di tutte le battute di missioni e confidenze (Piper locale), suoni di magia, arco e serrature, guardie di ronda che si fermano a parlare (ADR 0050) | `v0.0.63.0` |
| 15.8 — Prologo: ciò che restava | Compagni feriti e salvati, indizi mancanti e pedinamenti, eventi con persone vere e le quattro ronde, Porta Sommersa visibile e Sera delle Lanterne con la piazza piena, tono secondo l'età ed Ettore al molo, Controparata e Dita di Mercurio, interruttore di casa, voci delle battute del gioco e lessico di pronuncia (ADR 0044–0050) | `v0.0.64.0` |
| 15.9 — Isola, Prologo e traversata completi | Ricompense uniche e scene delle secondarie, gli otto eventi raccontati nel mondo, la traversata con due arrivi all'Approdo delle Brume e la via sotto il mare nei due sensi, i compagni che viaggiano con te, luoghi nuovi sulla mappa, la legnaia e la pedinata di Pietro, l'apnea, le carte da sfilare e la partenza d'estate (ADR 0051–0055) | `v0.0.65.0` |
| 15.10 — Gioco più leggero e schede integrate | Generazione del mondo su tutti i core, mesh e texture solo sulla GPU, aggiornamenti solo quando serve; preset Integrata scelto da solo su Intel e AMD integrate, texture ridotte e risoluzione della scena (ADR 0056–0058) | `v0.0.66.0` |
| 15.11 — Correzioni della beta v0.0.63 | Le 47 segnalazioni: guida verso la tappa seguita, tipi di missione, pausa vera, nome nei dialoghi, prima persona, finestre e camini veri, scale a L, faro, mare che sfuma, brusio del mercato, F4 con annulla e camera libera (ADR 0059–0061) | `v0.0.67.0` |
| 15.12 — Correzioni della beta 067 | Le segnalazioni del 18–19 novembre in sei blocchi: FPS e ombre, grotta, collisioni, modelli, luci e ombre, abitanti che si voltano e si fermano, cancelli di notte, grafo delle strade, risveglio col mirino, mobili «(Vuoto)», arco prestato, passi su molo e acqua, bussola per regione; crediti in `CREDITS.md` (ADR 0062) | `v0.0.68.0` |
| 15.13 — IA locale avviata dal gioco | Ollama scaricato una volta da `setup_ai --ollama` nella cartella dati, avviato dal gioco solo su 127.0.0.1 a una porta a caso e chiuso all'uscita, con la IA spenta o dopo un crash (guardiano, job object); script di installazione nei pacchetti, `package_linux.sh`; README riscritto (ADR 0063) | `v0.0.69.0`, `v0.0.69.1` |
| 15.14 — Camminata e prestazioni | Posizione del giocatore e dei nemici interpolata fra i passi di fisica, snap a terra in discesa (copione `camminata-discesa`), VSync acceso di base, `[PERF]` con ora/meteo/regione, prove senza limite di FPS | `v0.0.70.0` |
| 15.15 — Misure e beta 068 | `[PERF]` con tempi del fotogramma, tick e viste; `diagnosi` e `salta` nella shell; segnalazioni F12 private con `prestazioni.txt`; guida per la prova su Windows; orto, interazione da vicino, pozzo, nemici sulle scale, fuoco che scotta; dialoghi sullo Stretto (ADR 0064, 0065); viste d'ombra che restavano nel render e facevano calare gli FPS | `v0.0.71.1` |
| 15.16 — Movimento e acqua | Camera senza tremolio, salto sempre, gradini veri e scale a scalini, collisioni che seguono la mesh (sassi, alberi, fieno, porte, panchine, barche, cartelli), accovacciarsi e sdraiarsi con la barra Nascosto/Visto, karma nell'HUD, pose dal codice, fondale fino a 30 m e nuoto sott'acqua per tutti, mucche che si scostano (ADR 0066, 0067) | `v0.0.72.0`, `v0.0.72.1` |
| 15.17 — Voci e appoggi | Una voce per ogni personaggio: 52 profili da tre voci libere di Piper con altezza, velocità e intonazione proprie, uguali nelle clip e nella chat; oggetti al loro posto dopo un cambio di regione (controllo `appoggi`); pacchetto Linux per glibc 2.35 anche in locale (ADR 0068, 0069) | `v0.0.73.0`, `v0.0.73.1` |
| 15.18 — Acqua | Ruscello sempre visibile in un canale con le sponde e il letto di sassi, fino al mare; schiuma che scorre nelle rapide (shader del ruscello); la sorgente fra le pietre con il gorgoglio; pozzo della spiaggia profondo con l'acqua, acqua visibile nel pozzo della piazza (ADR 0070) | `v0.0.74.0` |
| 15.19 — Il faro | Finestre vere con vetro e scuri lungo la chiocciola (anche a est e a ovest, mai dietro i gradini), muro beige del primo piano fino al pavimento, stanza di guardia in cima, cabina di vetro col braciere sopra il tetto, fascio acceso solo verso il mare col cono di luce | `v0.0.75.0` |
| 15.20 — Suoni del fuoco | Crepitio di falò, focolari e braciere del faro (sintetizzato, posizionale, solo vicino); lamenti del giocatore che si scotta, con un profilo di voce suo | `v0.0.76.0` |
| 15.21 — Le guardie | Le guardie a piedi corrono contro i banditi che inseguono il giocatore; chi le aggredisce mette in allarme le guardie e, con poca vita, viene arrestato: cella, multa di metà delle monete, ore che passano, fuori dalla caserma (ADR 0071) | `v0.0.77.0` |
| 15.22 — Edifici | Terreno piano sopra la Camera di Risonanza e cordolo della grata, ponte dei portoni più spesso, camini cavi e anneriti, forgia del fabbro con metallo fuso, scintille e fumo, lampadari a ogni luce delle stanze | `v0.0.78.0` |
| 15.23 — Mucche | Mucche e pecore spaventate attraversano strade e sentieri e scappano fuori dal pascolo, poi tornano da sole; mappa del cammino solo per gli animali (paese murato ed edifici) | `v0.0.79.0` |
| 15.24 — Il cavo della Risonanza | Il cavo di rame della Luce Viva sotto il pozzo: tondo, col verderame, staffe, collare e piastra; si accende con una scintilla che corre verso est e si può esaminare | `v0.0.80.0` |
| 15.25 — Lamenti nei combattimenti | Colpito da banditi, frecce e guardie, il giocatore si lamenta con la sua voce (sei battute, al più una ogni 1,8 s) | `v0.0.81.0` |
| 15.26 — La refurtiva | Le monete sfilate agli abitanti restano segnate come rubate e all'arresto si confiscano prima della multa; `dietro` della shell di nuovo alle spalle | `v0.0.82.0` |
| 15.27 — Pesci veri | I pesci del laghetto con corpo affusolato, squame, coda che batte, pinne e occhi; quattro specie (trota, persico, carpa, alborella), 17 pesci | `v0.0.83.0` |
| 15.28 — Copioni in pari | Regali col tasto G davanti all'abitante; le ronde si fermano solo per chi vedono arrivare o le guarda (il taccuino di Mario si sfila); `invisibile` toglie subito la barra; copioni e foto di riferimento rimessi in pari | `v0.0.84.0` |
| 15.29 — La piazza da sud | Il tettino del pozzo ferma la camera: dietro il pozzo il timpano non copre più il giocatore | `v0.0.85.0` |
| 15.30 — La refurtiva dei bauli | Ciò che si prende dai bauli con un padrone (case altrui, sacrestia) è rubato e le guardie lo confiscano all'arresto; gli oggetti di trama restano; note per la Fase 5 | `v0.0.86.0` |
| 15.31 — L'IA si installa dal gioco | Al primo avvio la proposta con il consiglio sull'hardware; download di Ollama, modello e voci con il progresso; sette modelli da scaricare, usare o togliere dal menu (ADR 0072) | `v0.0.87.0` |
| 15.32 — Schede AMD e microfono | Il supporto ROCm per le Radeon e il microfono (whisper già pronto e il modello base) si installano dal gioco, con il progresso | `v0.0.88.0` |
| 15.33 — TAB nella shell | TAB completa comandi, argomenti fissi e nomi del mondo (abitanti, luoghi, oggetti, missioni, modelli) e con più scelte le elenca | `v0.0.89.0` |
| 5 (prestazioni), primo giro | Le ombre delle luci puntiformi erano la voce più cara: una sola luce con ombra entro 12 m nel Medio, luci spente nascoste, misure a corse alternate (ADR 0073) | `v0.0.90.0` |
| 5 (prestazioni), secondo giro | Dove va il tempo: sulla RTX il limite è il processore, sulla Intel integrata la geometria; profilazione con la traccia di Bevy e tre tagli di lavoro inutile (ADR 0073) | `v0.0.91.0` |
| 5 (prestazioni), terzo giro | La Intel integrata: la luce del cielo rifiltrata a ogni fotogramma ora si filtra una volta, mobili interni nascosti da lontano; +21–65% sulla Intel (ADR 0073) | `v0.0.92.0` |
| 5 (prestazioni), quarto giro | Niente ombre del sole nel preset Integrata (+12–71% sulla Intel); testi in pari con la trama riscritta (Hanna e Tiro-Scheria a sud, Agnese da ovest, «Fermalo») | `v0.0.93.0` |
| Trama: partenza e risveglio | Partenza dal Prologo il 1° giugno, a fine primavera (una data già passata porta all'anno dopo); Gaspare ed Ettore scendono sulla spiaggia al risveglio (ADR 0074) | `v0.0.94.0` |
| Giro dei copioni e RTX | Tutti i 119 copioni di nuovo verdi (soccorritori aspettati dove si fermano); Fase 5 rimisurata sulla RTX: ombre del Medio invariate, luci puntiformi di giorno senza costo (ADR 0073) | `v0.0.94.1` |
| Richieste beta 067 | Pugno destro col tasto destro e prima persona sul centrale; faro più alto con scala, cabina con porta e riflettore a ingranaggi; mappa dei sotterranei; isola e continente in una mappa comune; elenco delle segnalazioni F12 (ADR 0075) | `v0.0.95.0` |
| Atto I, trama principale | Cinque missioni sul Continente del Nord dall'Approdo delle Brume all'Arco di Pietra, personaggi nuovi e bivi, la nebbia che si apre al centro, sagome all'orizzonte; strade di Fontebruma corrette (ADR 0076) | `v0.0.96.0` |
| Atto I, segreti di Fontebruma | Tutti i 22 abitanti stabili della piana con il loro segreto e la voce; sette indizi nei mobili, quattro carte da sfilare di tasca, quattro pedinamenti serali; indizi legati alla regione (ADR 0077) | `v0.0.97.0` |
| Atto I, secondarie (primo giro) | Sette secondarie della piana: Lauro e Rosa, il Corriere in Rosso, la Corazza di Ferro Bruno, Rocco e Brenno, la Cera d'Oro, la Bussola Gemella, Barnaba; mantello di giunchi, mappa di Barnaba, sassi parlanti (ADR 0078) | `v0.0.98.0` |
| Atto I, eventi | I dodici eventi della piana con luogo, ora e meteo: Martino, la tettoia, il cervo bianco, la barca, la corda tesa, la quercia spaccata, il carretto del sale, i fuochi azzurri, la contesa, i funghi d'argento, il nascondiglio sul Rio, la campana nella nebbia; sette personaggi di passaggio (ADR 0079) | `v0.0.99.0` |
| Atto I, suite dei copioni | Missioni, eventi, segreti, orizzonte e secondarie (con i bivi) coperti dai copioni; 34 foto di riferimento e teletrasporti riportati sul terreno | `v0.0.99.1` |
| Grafica realistica PBR e preset Alto | Cielo atmosferico Rayleigh/Mie, ombre Gaussian e ContactShadows, mare Gerstner + Beer-Lambert, mappe PBR procedurali e bagnato dinamico, erba/chiome al vento su GPU, dettagli architettonici, armi scolpite, fumo volumetrico, fiamme multistrato, cinematica personaggi e +22–30% FPS sul preset Alto (ADR 0080) | `v0.0.100.0` |
| Motore 3D OneEngine e PBR HDR | Motore 3D proprietario `OneEngine` scritto da zero in Rust (`wgpu 30` Vulkan/DX12/Metal, ECS sparse-set, fisica 3D `parry3d`, animazioni glTF + Foot-IK, audio 3D `rodio`, UI `egui`, shader `.wgsl` esterni, estraibile su `One-Engine`), terreno splatting 5 biomi, 131.072 fili d'erba 3D GPU, alberi botanici, acqua 3D SSR, ombre cubemap 6-facce, nubi volumetriche, god-rays, AgX e **212–326 FPS** a 1080p sul preset Alto (ADR 0081) | `v0.0.101.0` |
| Licenza GPLv3 e asset 100% originali | Codice di `Planet One` e `OneEngine` sotto `GPL-3.0-or-later`, tutela non commerciale di storia/marchio/asset (`LICENSE-ASSETS.md`) e generazione procedurale da zero di tutti i modelli 3D, animazioni, erbivori `.glb`, 14 set PBR `1024×1024` e 24 cartelli vettoriali (`examples/forge_assets.rs`) | `v0.0.102.0` |
| Realismo PBR, interni asciutti, scale e audio | Pioggia direzionale con riparo CSM, pelle a doppio lobo + micro-pori, luci puntiformi multi-dominio, GTAO dual-scale multi-bounce di Jimenez (**237 FPS medi** a 1080p Alto), personaggi con dita 3D singole e texture `512×512`, interni 100% asciutti (`Sheltered`, `get_indoor`), vani scale liberi nelle case e attenuazione pulita dell'audio spaziale e d'ambiente | `v0.0.103.0` |
| Protagonista donna, NPC realistici e PBR fotografiche | Protagonista donna principale predefinita (`giocatrice`, `Sex::Female`) con scelta Donna/Uomo e cambio modello dal vivo, revisione anatomica/facciale/sartoriale dei 12 personaggi (palpebre 3D, atlante 4 iridi `1024×1024`, barbe continue, abiti multistrato a 9 materiali PBR) e revisione fotorealistica non cartoon delle 14 texture PBR `1024×1024` e delle facciate | `v0.0.104.0` |
| Anatomia umana continua, mare coerente e PBR fotografiche v2 | Busto continuo `88×96` volto+collo con naso integrato e vere aperture palpebrali a mandorla, postura naturale delle braccia in tutte le 16 animazioni, quadtree marino isotropo senza spigoli sulla battigia e onde Lagrangiane per-pixel coerenti senza settori (`OneEngine v0.1.3`), AO multi-raggio e dettaglio fotografico sulle texture PBR `1024×1024` e sincronizzazione con `One-Engine` (`scripts/sync_one_engine.sh`) | `v0.0.105.0` |
| Battigia coerente, rocce geologiche, atterraggi e PNG unici | Conche interne 100% asciutte (`ocean_inland_swash_cells`) e onde/schiuma sincronizzate sulla battigia col treno Lagrangiano di Gerstner (`OneEngine v0.1.4`), 15° set PBR geologico `Mat::Cliff` triplanare su versanti/massi/grotte, suoni di atterraggio `synth_land` distinti per tutti gli 8 materiali, 28 modelli `.gltf` con copricapi/barbe e aspetto unico per ogni personaggio, cortecce `512×512`, micro-ombre AO e *peach-fuzz* | `v0.0.106.0` |
| Orizzonte marino continuo, rocce grigie scolpite e realismo PBR | Orizzonte oceanico cucito fino a `24 km` senza scalini né Moiré (validazione 3D SSR sopra il mare, filtro di Nyquist per-pixel + LEADR, continuità C¹ cielo-mare `OneEngine v0.1.5`), correzione `NaN` sulle pareti rocciose e calibrazione di `Mat::Cliff` in vero calcare/granito grigio con clivaggio 3D, massi cubo-sfera in scala metrica e grotta scolpita (`crag_boulder`, `crag_dome`), detrito di falda `talus_scree`, micro-scintillio minerale e prati con varietà dorata (**230–293 FPS** a 1080p Alto) | `v0.0.107.0` |
| Erba notturna naturale, furtività sensoriale e prati fitti 3D | Eliminazione della fosforescenza notturna dell'erba (ombre cubemap 6-facce sulle luci puntiformi anche per l'erba, riflettanza clorofilliana fisica, soglia Bloom selettiva `1,85`, calibrazione Sfera di luce/lanterna ed effetto di Purkinje in `OneEngine v0.1.6`), percezione PNG realistica a 3 settori (davanti/fianco/dietro) con buio, ombre portate, postura/erba, vicinanza, udito e livello/grado/Agilità/armatura (`StealthProfile` + gemma HUD), prati 12× più fitti (`262.144` steli anche nelle conche), cielo stellato con Via Lattea e tende `ShadingDomain::Cloth` | `v0.0.108.0` |
| Realismo foto-simile: GI solare, POM 3D, vetro, ruscello e foreste 1024px | Illuminazione globale indiretta da rimbalzo solare (`Sun-Bounce GI`), calibrazione radiometrica diurna (`15.200 lux`) e prospettiva aerea di Rayleigh, Parallax Occlusion Mapping (POM) metrico 3D con auto-ombra solare, vetro soffiato di Fresnel (`Mat::Glass`), ruscello cristallino con caustiche fisiche + increspature `f32` a 32-bit e SSR a bisezione binaria, chiome/cortecce `1024×1024` con biforcazioni tangenti C¹ e doppio verticillo d'abete, tende anti-Moiré, GTAO a 6 direzioni + ottica lente `cos⁴ θ` e micro-AO anatomico/sartoriale sui 28 personaggi (**188–241 FPS** diurni a 1080p Alto, `OneEngine v0.1.7`) | `v0.0.109.0` |

## Backlog (fasi future, non ancora pianificate nel dettaglio)

- **Atto I sul Continente del Nord**: trama principale, secondarie ed eventi (in corso, `docs/PIANO-ATTO-I.md`).
- **Input gamepad**: opzionale.
- **UI**: restano da valutare i confini tra egui (attuale) e bevy_ui.
- **Fuori scope v1**: multiplayer. Web build (WASM) da valutare dopo la stabilità su Linux.

Già fatti e tolti dal backlog: salvataggi su file (`v0.0.36.0`), effetti sonori e voci dei personaggi (`v0.0.39.0`,
`v0.0.47.0`, `v0.0.63.0`), personaggi glTF, mondo PBR e animazioni (ADR 0015–0017).

Scelto di non fare: game over e schermata di vittoria. Il gioco non finisce: dopo la trama resta
aperto per finire ciò che manca o per esplorare.

## Decisioni architetturali

Vedi [docs/decisions/](decisions/README.md) (ADR-lite). Stack: Rust + motore 3D proprietario `OneEngine` (`wgpu 30.0.1`, `parry3d 0.31.1`, `rodio 0.22.2`, `egui 0.36.2`).

## Convenzioni di sviluppo

- Ogni task è un commit atomico con messaggio `feat(area): descrizione` (o `fix`/`chore`).
- Prima di ogni commit: `cargo fmt` e `cargo clippy`.
- Verifica manuale con `cargo run`, controllando i log `[INPUT]`, `[QUEST]`, `[CURSOR]`, ecc.
- Gli asset binari pesanti non vanno nel repo (usare LFS o release).
