#!/usr/bin/env bash
# Le immagini delle regioni per la mappa comune (beta 067): fotografa dall'alto, con la mappa del
# gioco senza scritte, l'isola e il continente in una finestra quadrata e le salva in
# assets/textures/mappa/<regione>.jpg (1024 px, tramite `examples/forge_assets.rs --resize-map`).
# Da rifare quando cambia una regione.
# Uso: scripts/make_region_maps.sh
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build --release --bins --example forge_assets --offline >/dev/null 2>&1 || { echo "build fallita"; exit 2; }
OUT=prove/out/mappa-regioni
rm -rf "$OUT"; mkdir -p "$OUT/dati"
PLANET_ONE_HEADLESS=libero PLANET_ONE_GFX=alto BEVY_ASSET_ROOT="$PWD" \
PLANET_ONE_DATA_DIR="$PWD/$OUT/dati" PLANET_ONE_SCRIPT=prove/mappa-regioni.txt PLANET_ONE_OUT="$PWD/$OUT" \
PLANET_ONE_SIZE=1536x1536 PLANET_ONE_WEATHER=sereno \
  timeout 900 target/release/planet-one > "$OUT/log.txt" 2>&1 || true
mkdir -p assets/textures/mappa
for r in isola nord; do
  src="$OUT/regione-$r.png"
  [ -f "$src" ] || { echo "manca $src (vedi $OUT/log.txt)"; exit 1; }
  target/release/examples/forge_assets --resize-map "$src" "assets/textures/mappa/$r.jpg"
  echo "assets/textures/mappa/$r.jpg"
done
