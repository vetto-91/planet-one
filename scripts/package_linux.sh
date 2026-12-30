#!/usr/bin/env bash
# Costruisce il pacchetto Linux di una release (ADR 0004): target/dist/planet-one-<tag>-linux-x86_64.tar.gz.
#
# L'eseguibile chiede la glibc del sistema su cui è collegato: costruito su un sistema nuovo non parte
# sulle distribuzioni più vecchie («manca GLIBC_2.43»). Per pubblicare sull'host un pacchetto compatibile
# con le distribuzioni Linux dal 2020 in su (Ubuntu 20.04+, Debian 11+, Mint 20+, Fedora 32+):
#   ./scripts/package_linux.sh vX.Y.Z.W --glibc-2.31 --upload
#
# Uso:
#   ./scripts/package_linux.sh v0.0.100.0 --glibc-2.31 [--upload]  # distro dal 2020+ (Ubuntu 20.04, glibc 2.31)
#   ./scripts/package_linux.sh v0.0.100.0 --glibc-2.35 [--upload]  # distro dal 2022+ (Ubuntu 22.04, glibc 2.35)
#   ./scripts/package_linux.sh v0.0.100.0                          # col sistema di questa macchina (prove/CI)
set -euo pipefail
TAG=""
SYSROOT_KIND=""
UPLOAD=0
for arg in "$@"; do
  case "$arg" in
    --glibc-2.31) SYSROOT_KIND="focal" ;;
    --glibc-2.35) SYSROOT_KIND="jammy" ;;
    --upload) UPLOAD=1 ;;
    -*) echo "Opzione sconosciuta: $arg"; exit 2 ;;
    *) TAG="$arg" ;;
  esac
done
[ -n "$TAG" ] || { echo "Serve il tag, es. ./scripts/package_linux.sh v0.0.100.0 --glibc-2.31 [--upload]"; exit 2; }
cd "$(dirname "$0")/.."

case "$SYSROOT_KIND" in
  focal)
    MAX_GLIBC="2.31"
    SUITE_LABEL="Ubuntu 20.04"
    DEFAULT_SR="$HOME/.local/share/planet-one-build/sysroot-focal"
    SYSROOT_SCRIPT="scripts/sysroot_focal.sh"
    TARGET_SUBDIR="target/focal"
    ;;
  jammy)
    MAX_GLIBC="2.35"
    SUITE_LABEL="Ubuntu 22.04"
    DEFAULT_SR="$HOME/.local/share/planet-one-build/sysroot-jammy"
    SYSROOT_SCRIPT="scripts/sysroot_jammy.sh"
    TARGET_SUBDIR="target/jammy"
    ;;
  *)
    MAX_GLIBC="2.31"
    SUITE_LABEL=""
    ;;
esac

if [ -n "$SYSROOT_KIND" ]; then
  SR="${PLANET_ONE_SYSROOT:-$DEFAULT_SR}"
  [ -f "$SR/.pronto" ] || PLANET_ONE_SYSROOT="$SR" "$SYSROOT_SCRIPT"
  TRIPLE="x86_64-unknown-linux-gnu"
  # Con --target esplicito questi flag valgono solo per il gioco, non per gli script di build, che
  # girano su questa macchina e usano la sua glibc. Cartella di build a parte: non tocca target/release.
  export CARGO_TARGET_DIR="$TARGET_SUBDIR"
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
  BIN="$TARGET_SUBDIR/$TRIPLE/release/planet-one"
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
  if [ -n "$SYSROOT_KIND" ]; then
    echo "ERRORE: con il sysroot l'eseguibile chiede ancora glibc $need (oltre $MAX_GLIBC)."
    exit 1
  fi
  echo "ATTENZIONE: l'eseguibile chiede glibc $need (oltre $MAX_GLIBC): non partirà sulle distribuzioni dal 2020."
  echo "            Per la release sull'host: ./scripts/package_linux.sh $TAG --glibc-2.31 --upload"
fi
if [ -n "$SYSROOT_KIND" ]; then
  # Prova vera: l'eseguibile parte col loader e le librerie del sysroot. La modalità guardiano
  # (`--ollama-guard`, ADR 0063) non apre finestre né la scheda video ed esce a stdin chiuso.
  LOADER="$SR/lib64/ld-linux-x86-64.so.2"
  [ -e "$LOADER" ] || LOADER="$SR/lib/x86_64-linux-gnu/ld-linux-x86-64.so.2"
  if ! env -u LD_LIBRARY_PATH "$LOADER" \
      --library-path "$SR/lib/x86_64-linux-gnu:$SR/usr/lib/x86_64-linux-gnu" \
      "target/dist/$N/planet-one" --ollama-guard 999999 < /dev/null; then
    echo "ERRORE: l'eseguibile non parte con la glibc $MAX_GLIBC ($SUITE_LABEL) del sysroot."
    exit 1
  fi
  echo "Prova con glibc $MAX_GLIBC ($SUITE_LABEL): l'eseguibile parte."
fi

cp -r assets "target/dist/$N/assets"
# setup_ai.sh: Ollama del gioco, modello, voci e microfono (ADR 0063).
cp README.md CREDITS.md LICENSE-MIT LICENSE-APACHE scripts/setup_ai.sh "target/dist/$N/"
tar -czf "target/dist/$N.tar.gz" -C target/dist "$N"
echo "Pacchetto: target/dist/$N.tar.gz ($(du -h "target/dist/$N.tar.gz" | cut -f1))"

if [ "$UPLOAD" = 1 ]; then
  if [ -z "$SYSROOT_KIND" ]; then
    echo "ERRORE: per caricare su GitHub usa --glibc-2.31 (o --glibc-2.35), non la glibc dell'host."
    exit 1
  fi
  NOTES="$(awk -v v="## ${TAG} " 'index($0, v)==1{f=1;next} /^## v/{f=0} f' CHANGELOG.md)"
  gh release view "$TAG" >/dev/null 2>&1 || gh release create "$TAG" --title "$TAG" --notes "$NOTES"
  gh release upload "$TAG" "target/dist/$N.tar.gz" --clobber
  echo "Caricato su GitHub Release $TAG: target/dist/$N.tar.gz"
fi
