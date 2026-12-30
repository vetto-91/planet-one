# ADR — Architecture Decision Records (lite)

Registro delle decisioni tecniche significative. Un ADR per decisione, nome file: `NNNN-titolo-breve.md`.

## Template

```markdown
# ADR-NNNN: <titolo>

- Data: YYYY-MM-DD
- Stato: proposto | accettato | sostituito da ADR-XXXX
- Versione: vX.Y.Z.W

## Contesto
Perché siamo davanti a questa decisione.

## Decisione
Cosa abbiamo scelto.

## Conseguenze
Pro, contro, impatto sul codice e sulla roadmap.
```

## Registro

| ADR | Titolo | Stato |
|---|---|---|
| 0001 | Rust + Bevy come stack del motore | sostituito da ADR-0081 |
| 0002 | Versioning a 4 segmenti vMAJOR.MINOR.FEATURE.BUGFIX | accettato (solo nel registro: vedi [VERSIONING.md](../VERSIONING.md)) |
| 0003 | Quest in cartelle con dialoghi in file di testo | accettato |
| 0004 | Porting Windows e macOS con build in CI | accettato |
| 0005 | Dialoghi con IA solo locale (Ollama) | accettato |
| 0006 | Voce dei dialoghi IA con Piper locale | accettato |
| 0007 | Villaggio murato con edifici procedurali | accettato |
| 0008 | Abitanti e guardie con dialoghi IA | accettato |
| 0009 | Negozi, armi e mercato | accettato |
| 0010 | Strada del sud, faro, porticciolo e campane | accettato |
| 0011 | Calendario, velocità del tempo e sole stagionale | accettato (Fase 1) |
| 0012 | Stagioni visibili | accettato (Fase 2) |
| 0013 | Guardie con turni, casa delle guardie e mura percorribili | accettato |
| 0014 | Meteo | accettato (Fase 3) |
| 0015 | Grafica realistica, personaggi CC0 | accettato (Fase 1) |
| 0016 | Mondo e materiali PBR | accettato (Fase 2) |
| 0017 | Animazioni dei personaggi | accettato (Fase 3) |
| 0018 | Mura percorribili e torri attraversabili | accettato |
| 0019 | Interni degli edifici | accettato |
| 0020 | Abitanti ai piani, chiavi e serrature | accettato |
| 0021 | Shell dei trucchi | accettato |
| 0022 | Riconoscimento vocale locale | accettato |
| 0023 | Contenitori e faro visitabile | accettato |
| 0024 | Statistiche, peso e zaini | accettato |
| 0025 | Menu principale e salvataggi | accettato |
| 0026 | Forma dell'isola e acque | accettato |
| 0027 | Vegetazione dell'isola | accettato |
| 0028 | Suoni d'ambiente e animali | accettato |
| 0029 | Luoghi da scoprire | accettato |
| 0030 | Rampe sotto le scale | accettato |
| 0031 | Pilota automatico e segnalazioni per il beta test | accettato |
| 0032 | Audio posizionale | accettato |
| 0033 | Regioni del mondo e Continente del Nord | accettato |
| 0034 | Missioni a tappe da file di testo e storia principale del Prologo | accettato |
| 0035 | I bivi di «Denaro Rubato» | accettato |
| 0036 | Missioni secondarie del Prologo | accettato |
| 0037 | Eventi casuali, luoghi scoperti e viaggio veloce | accettato |
| 0038 | Abilità che crescono con l'uso e livelli | accettato |
| 0039 | Vigore, magia, scasso e borseggio | accettato |
| 0040 | Karma, fiducia e segreti degli abitanti | accettato |
| 0041 | Incantesimi dell'Accordo | accettato |
| 0042 | La casa del giocatore sul Poggio del Naufrago | accettato |
| 0043 | La Prova dell'Arco | accettato |
| 0044 | Oggetti di trama e scelte nelle missioni | accettato |
| 0045 | Ciò che sbloccano i segreti, la via degli indizi e i valori degli abitanti | accettato |
| 0046 | Mondo vivo dell'isola: voci sui luoghi, esplorazione, bottino, mareggiate, pedaggio | accettato |
| 0047 | Il risveglio sulla spiaggia: la creazione del personaggio nella scena | accettato |
| 0048 | La storia principale del Prologo completa e la partenza a due vie | accettato |
| 0049 | Armatura, talenti attivi, compagni, il letto di casa e la magia insegnata | accettato |
| 0050 | Le voci delle battute del Prologo, i piccoli suoni e le ronde che si fermano | accettato |
| 0051 | Le ricompense uniche delle missioni secondarie | accettato |
| 0052 | Le scene delle missioni secondarie | accettato |
| 0053 | Gli eventi dell'isola nel mondo | accettato |
| 0054 | La traversata e l'arrivo all'Approdo delle Brume | accettato |
| 0055 | Le rifiniture dell'isola | accettato |
| 0056 | Ottimizzazione del codice | accettato |
| 0057 | Schede video integrate | accettato |
| 0058 | Scala di rendering | accettato |
| 0059 | Le correzioni della beta v0.0.63 | accettato |
| 0060 | Finestre vere, focolari aperti e scale a L | accettato |
| 0061 | Mare opaco con la distanza e cronologia dell'editor F4 | accettato |
| 0062 | Le correzioni della beta 067 | accettato |
| 0063 | Ollama avviato e chiuso dal gioco | accettato |
| 0064 | Il fuoco scotta | accettato |
| 0065 | Misure delle prestazioni e segnalazioni private | accettato |
| 0066 | Posizioni, pose dal codice e furtività | accettato |
| 0067 | Fondale profondo, confine del mare e nuoto sott'acqua | accettato |
| 0068 | Il terreno appartiene a una regione, e il controllo degli appoggi | accettato |
| 0069 | Una voce per personaggio | accettato |
| 0070 | Il ruscello in un canale, sempre visibile, fino al mare | accettato |
| 0071 | Le guardie difendono il giocatore e arrestano chi le aggredisce | accettato |
| 0072 | Installazione guidata dell'IA dal gioco | accettato |
| 0073 | Fase 5: le ombre delle luci e le luci spente | accettato |
| 0074 | Trama: la partenza il 1° giugno e i soccorritori in spiaggia | accettato |
| 0075 | Le funzioni chieste nella beta 067 | accettato |
| 0076 | Atto I: la trama principale della Piana delle Brume | accettato |
| 0077 | Atto I: i segreti di Fontebruma e della piana | accettato |
| 0078 | Atto I: le secondarie del primo giro | accettato |
| 0079 | Atto I: i dodici eventi della Piana delle Brume | accettato |
| 0080 | Grafica realistica PBR, shader atmosferici e ottimizzazione del preset Alto | accettato |
| 0081 | OneEngine — Motore 3D PBR HDR su misura da zero e prestazioni ad alto frame rate | accettato |
