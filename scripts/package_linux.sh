#!/usr/bin/env bash
# Costruisce il pacchetto Linux di una release (ADR 0004): target/dist/planet-one-<tag>-linux-x86_64.tar.gz.
#
# L'eseguibile chiede la glibc del sistema su cui è collegato: costruito su un sistema nuovo non parte
# sulle distribuzioni più vecchie («manca GLIBC_2.43»). Le due strade per un pacchetto da pubblicare:
#   - GitHub Actions su Ubuntu 22.04: gh workflow run release.yml -f tag=vX.Y.Z.W -f linux=true
#   - qui, con il sysroot di Ubuntu 22.04 (scripts/sysroot_jammy.sh): l'opzione --glibc-2.35.
# Senza opzione costruisce col sistema di questa macchina: va bene per le prove e sulla CI.
#
# Uso:
#   ./scripts/package_linux.sh v0.0.72.0               # col sistema di questa macchina
#   ./scripts/package_linux.sh v0.0.72.0 --glibc-2.35  # chiede al massimo glibc 2.35
set -euo pipefail
TAG=""
OLD_GLIBC=0
for arg in "$@"; do
  case "$arg" in
    --glibc-2.35) OLD_GLIBC=1 ;;
    -*) echo "Opzione sconosciuta: $arg"; exit 2 ;;
    *) TAG="$arg" ;;
  esac
done
[ -n "$TAG" ] || { echo "Serve il tag, es. ./scripts/package_linux.sh v0.0.72.0 [--glibc-2.35]"; exit 2; }
cd "$(dirname "$0")/.."

# La glibc più nuova che l'eseguibile può chiedere: Ubuntu 22.04, Debian 12, Fedora 36 e successivi.
MAX_GLIBC="2.35"

if [ "$OLD_GLIBC" = 1 ]; then
  SR="${PLANET_ONE_SYSROOT:-$HOME/.local/share/planet-one-build/sysroot-jammy}"
  [ -f "$SR/.pronto" ] || PLANET_ONE_SYSROOT="$SR" scripts/sysroot_jammy.sh
  TRIPLE="x86_64-unknown-linux-gnu"
  # Con --target esplicito questi flag valgono solo per il gioco, non per gli script di build, che
  # girano su questa macchina e usano la sua glibc. Cartella di build a parte: non tocca target/release.
  export CARGO_TARGET_DIR="target/jammy"
  # Le cartelle di librerie e header di questa macchina non devono entrare nella build.
  unset LIBRARY_PATH CPATH C_INCLUDE_PATH PKG_CONFIG_PATH PKG_CONFIG_ALLOW_SYSTEM_LIBS \
    PKG_CONFIG_ALLOW_SYSTEM_CFLAGS
  LIBS="$SR/usr/lib/x86_64-linux-gnu"
  # Anche con --sysroot, gcc cerca prima in /usr/lib/x86_64-linux-gnu (percorsi relativi alla sua
  # installazione): -L e -B mettono in testa le librerie e i file di avvio (crt1.o) del sysroot.
  export RUSTFLAGS="-C link-arg=--sysroot=$SR -C link-arg=-B$LIBS -C link-arg=-L$LIBS \
-C link-arg=-L$SR/lib/x86_64-linux-gnu -C link-arg=-Wl,-rpath-link,$LIBS:$SR/lib/x86_64-linux-gnu"
  # Il C compilato dai crate: con gli header nuovi gcc userebbe simboli di glibc più recenti.
  export CFLAGS_x86_64_unknown_linux_gnu="--sysroot=$SR"
  export PKG_CONFIG_SYSROOT_DIR="$SR"
  export PKG_CONFIG_LIBDIR="$LIBS/pkgconfig:$SR/usr/share/pkgconfig"
  cargo build --release --locked --target "$TRIPLE"
  BIN="target/jammy/$TRIPLE/release/planet-one"
else
  cargo build --release --locked
  BIN="target/release/planet-one"
fi

N="planet-one-${TAG}-linux-x86_64"
rm -rf "target/dist/$N" "target/dist/$N.tar.gz"
mkdir -p "target/dist/$N"
cp "$BIN" "target/dist/$N/"
strip "target/dist/$N/planet-one"

need="$(objdump -T "target/dist/$N/planet-one" 2>/dev/null | grep -o 'GLIBC_[0-9.]*' | sed 's/GLIBC_//' | sort -uV | tail -1)"
echo "glibc richiesta al massimo: ${need:-?}"
if [ -n "$need" ] && [ "$(printf '%s\n%s\n' "$MAX_GLIBC" "$need" | sort -V | tail -1)" != "$MAX_GLIBC" ]; then
  if [ "$OLD_GLIBC" = 1 ]; then
    echo "ERRORE: con il sysroot l'eseguibile chiede ancora glibc $need (oltre $MAX_GLIBC)."
    exit 1
  fi
  echo "ATTENZIONE: l'eseguibile chiede glibc $need (oltre $MAX_GLIBC): non partirà sui sistemi più vecchi."
  echo "            Per la release: --glibc-2.35, oppure gh workflow run release.yml -f tag=$TAG -f linux=true"
fi
if [ "$OLD_GLIBC" = 1 ]; then
  # Prova vera: l'eseguibile parte col loader e le librerie di Ubuntu 22.04 del sysroot. La modalità
  # guardiano (`--ollama-guard`, ADR 0063) non apre finestre né la scheda video ed esce a stdin chiuso.
  if ! env -u LD_LIBRARY_PATH "$SR/lib64/ld-linux-x86-64.so.2" \
      --library-path "$SR/lib/x86_64-linux-gnu:$SR/usr/lib/x86_64-linux-gnu" \
      "target/dist/$N/planet-one" --ollama-guard 999999 < /dev/null; then
    echo "ERRORE: l'eseguibile non parte con la glibc $MAX_GLIBC del sysroot."
    exit 1
  fi
  echo "Prova con glibc $MAX_GLIBC (Ubuntu 22.04): l'eseguibile parte."
fi

cp -r assets "target/dist/$N/assets"
# setup_ai.sh: Ollama del gioco, modello, voci e microfono (ADR 0063).
cp README.md CREDITS.md LICENSE-MIT LICENSE-APACHE scripts/setup_ai.sh "target/dist/$N/"
tar -czf "target/dist/$N.tar.gz" -C target/dist "$N"
echo "Pacchetto: target/dist/$N.tar.gz ($(du -h "target/dist/$N.tar.gz" | cut -f1))"
