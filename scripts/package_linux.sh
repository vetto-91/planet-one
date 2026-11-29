#!/usr/bin/env bash
# Costruisce il pacchetto Linux di una release (ADR 0004): target/dist/planet-one-<tag>-linux-x86_64.tar.gz.
# Il pacchetto della release lo costruisce GitHub Actions su Ubuntu 22.04 (`-f linux=true`): l'eseguibile
# chiede la glibc del sistema su cui è compilato, e uno costruito qui su un sistema nuovo non parte sulle
# distribuzioni più vecchie. Questo script serve per le prove in locale e lo usa anche la CI.
#
# Uso: ./scripts/package_linux.sh v0.0.69.0
set -euo pipefail
TAG="${1:?serve il tag, es. v0.0.69.0}"
cd "$(dirname "$0")/.."
cargo build --release --locked
N="planet-one-${TAG}-linux-x86_64"
rm -rf "target/dist/$N" "target/dist/$N.tar.gz"
mkdir -p "target/dist/$N"
cp target/release/planet-one "target/dist/$N/"
strip "target/dist/$N/planet-one"
cp -r assets "target/dist/$N/assets"
# setup_ai.sh: Ollama del gioco, modello, voci e microfono (ADR 0063).
cp README.md CREDITS.md LICENSE-MIT LICENSE-APACHE scripts/setup_ai.sh "target/dist/$N/"
tar -czf "target/dist/$N.tar.gz" -C target/dist "$N"
# La glibc più nuova che l'eseguibile chiede: oltre la 2.35 non parte su Ubuntu 22.04 e simili.
MAX_GLIBC="2.35"
need="$(objdump -T "target/dist/$N/planet-one" 2>/dev/null | grep -o 'GLIBC_[0-9.]*' | sed 's/GLIBC_//' | sort -uV | tail -1)"
if [ -n "$need" ] && [ "$(printf '%s\n%s\n' "$MAX_GLIBC" "$need" | sort -V | tail -1)" != "$MAX_GLIBC" ]; then
  echo "ATTENZIONE: l'eseguibile chiede glibc $need (oltre $MAX_GLIBC): non partirà sui sistemi più vecchi."
  echo "            Per la release usa GitHub Actions: gh workflow run release.yml -f tag=$TAG -f linux=true"
fi
echo "Pacchetto: target/dist/$N.tar.gz ($(du -h "target/dist/$N.tar.gz" | cut -f1))"
