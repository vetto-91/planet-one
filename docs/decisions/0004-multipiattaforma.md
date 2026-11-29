# ADR-0004: Porting Windows e macOS con build in CI

- Data: 2026-11-08
- Stato: accettato
- Versione: v0.0.14.0

## Contesto
Il gioco usciva solo per Linux x86_64, con il tarball costruito in locale. Si vogliono
supportare anche Windows e macOS, che non si possono compilare né provare dalla macchina
di sviluppo (Linux).

## Decisione
- Il codice resta unico e portabile: percorso delle impostazioni per piattaforma
  (`%APPDATA%`, `~/Library/Application Support`, `$XDG_CONFIG_HOME`/`~/.config`), cursore
  `Confined` su Windows (`Locked` non supportato) e `Locked` altrove, niente finestra di
  console in release su Windows, piazzamenti di `debug/placements.txt` incorporati con
  `include_str!` come fallback (i pacchetti non hanno la cartella `debug/`).
- Gli archivi Windows (`.zip`, x86_64) e macOS (`.tar.gz`, binario universale Intel +
  Apple Silicon creato con `lipo`) sono costruiti da GitHub Actions
  (`.github/workflows/release.yml`) a mano (`gh workflow run release.yml -f tag=… -f windows=true -f macos=true`, scelta per sistema operativo per contenere i costi) e allegati alla release. Linux
  resta costruito in locale come prima.
- **Aggiornamento del 29-11-2026**: anche Linux si costruisce su GitHub Actions, su Ubuntu 22.04
  (`-f linux=true`). Costruito in locale su Ubuntu 26.04, l'eseguibile della v0.0.72.0 chiedeva glibc
  2.43 e non partiva sui sistemi più vecchi («manca GLIBC_2.43»). Ora chiede al massimo glibc 2.35, cioè
  Ubuntu 22.04, Debian 12, Fedora 36 e successivi. `scripts/package_linux.sh` resta per le prove e
  avvisa se il pacchetto chiede una glibc più nuova della 2.35.
- **Seconda via, nel container** (29-11-2026): `scripts/sysroot_jammy.sh` scarica da archive.ubuntu.com
  glibc, libgcc, ALSA e udev di Ubuntu 22.04, ne verifica firma e hash, e li estrae senza installarli in
  `~/.local/share/planet-one-build/sysroot-jammy/`. `scripts/package_linux.sh vX.Y.Z.W --glibc-2.35`
  collega contro quel sysroot, in `target/jammy/`:
  - toglie dall'ambiente `LIBRARY_PATH`, `CPATH` e `PKG_CONFIG_PATH`;
  - mette in testa le cartelle del sysroot con `-L` e `-B`, perché anche con `--sysroot` gcc cerca
    prima in `/usr/lib/x86_64-linux-gnu`;
  - compila il C dei crate con `--sysroot`;
  - avvia l'eseguibile col loader e le librerie di jammy, in modalità guardiano, prima di impacchettare.
  Il pacchetto ha le stesse librerie richieste e la stessa glibc massima di quello della CI.
- Pacchetti non firmati (niente notarizzazione Apple né firma Authenticode): il README
  spiega come superare Gatekeeper e SmartScreen.

## Conseguenze
- Per un repo privato i minuti macOS costano 10× e Windows 2× (circa 100 min a release di
  macOS sul piano gratuito).
- Windows e macOS non sono provati dallo sviluppatore su queste piattaforme: i problemi
  emergono dal test degli archivi della CI.
- La procedura di release attende la CI prima di sincronizzare Drive.
- Un eventuale bundle `.app`, firma e notarizzazione restano lavoro futuro.
