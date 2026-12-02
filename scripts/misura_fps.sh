#!/usr/bin/env bash
# Misura gli FPS di un copione a inquadrature ferme (Fase 5): lo lancia N volte senza limite di FPS,
# col preset Medio e a 1920x1080, e stampa la mediana per vista dei campi `fps` dei dump
# (stato-<vista>-<n>.json). Uso: scripts/misura_fps.sh [copione] [volte] [etichetta] [senza]
# Di base prove/fps-fase5.txt, 2 volte. Il risultato resta in prove/out/misure/<etichetta>.txt.
# Con `senza` (es. luci-spente) misura a corse alterne con e senza quell'ottimizzazione
# (PLANET_ONE_SENZA) e stampa le due mediane e la differenza: il rumore della macchina pesa uguale.
# Con un quinto argomento (cascate,mappa,distanza; 0 cascate = sole senza ombre) le corse «con» usano
# quelle ombre del sole; con PUNTI=n nell'ambiente, n luci puntiformi con ombra; con MAPPA_PUNTI=n la
# mappa d'ombra delle luci puntiformi di lato n; con RAGGIO_PUNTI=m solo le luci entro m metri fanno ombra;
# con CON="VAR=valore …" quelle variabili valgono solo per le corse «con» (es. PLANET_ONE_RENDER_SCALE=50).
# GFX sceglie il preset (di base medio), RIS la risoluzione (di base 1920x1080); WGPU_ADAPTER_NAME=Intel
# fa girare il gioco sulla scheda integrata, se c'è.
set -euo pipefail
cd "$(dirname "$0")/.."
COPIONE="${1:-prove/fps-fase5.txt}"
VOLTE="${2:-2}"
NOME="${3:-$(date +%Y%m%d-%H%M)}"
SENZA="${4:-}"
# Ombre del sole di prova per le corse «con» (cascate,mappa,distanza): le «senza» usano il preset.
OMBRE="${5:-}"
cargo build --release --offline >/dev/null 2>&1 || { echo "build fallita"; exit 2; }
OUT="prove/out/misure/$NOME"
rm -rf "$OUT"; mkdir -p "$OUT"
run() { # run <cartella> <PLANET_ONE_SENZA> [PLANET_ONE_OMBRE] [punti] [mappa] [raggio] [VAR=valore…]
  mkdir -p "$1/dati"
  env ${7:-} PLANET_ONE_SENZA="$2" PLANET_ONE_OMBRE="${3:-}" PLANET_ONE_OMBRE_PUNTI="${4:-}" \
  PLANET_ONE_MAPPA_PUNTI="${5:-}" PLANET_ONE_RAGGIO_PUNTI="${6:-}" \
  PLANET_ONE_HEADLESS=libero PLANET_ONE_GFX="${GFX:-medio}" BEVY_ASSET_ROOT="$PWD" \
  PLANET_ONE_DATA_DIR="$PWD/$1/dati" PLANET_ONE_SCRIPT="$COPIONE" PLANET_ONE_OUT="$PWD/$1" \
  PLANET_ONE_SIZE="${RIS:-1920x1080}" PLANET_ONE_HOUR=11 PLANET_ONE_WEATHER=sereno \
    timeout 1200 target/release/planet-one > "$1/log.txt" 2>&1 || true
  grep -a -o 'AdapterInfo { name: "[^"]*"' "$1/log.txt" | head -1
}
for i in $(seq 1 "$VOLTE"); do
  run "$OUT/con/$i" "" "$OMBRE" "${PUNTI:-}" "${MAPPA_PUNTI:-}" "${RAGGIO_PUNTI:-}" "${CON:-}"
  if [ -n "$SENZA$OMBRE${PUNTI:-}${MAPPA_PUNTI:-}${RAGGIO_PUNTI:-}${CON:-}" ]; then
    run "$OUT/senza/$i" "$SENZA" "" "" "" ""
  fi
done
PROVA="$SENZA${OMBRE:+ombre $OMBRE}${PUNTI:+punti $PUNTI}${MAPPA_PUNTI:+mappa $MAPPA_PUNTI}${RAGGIO_PUNTI:+raggio $RAGGIO_PUNTI}${CON:+$CON}"
python3 -I - "$OUT" "$PROVA" <<'PY' | tee "prove/out/misure/$NOME.txt"
import glob, json, os, re, statistics, sys
out, senza = sys.argv[1], sys.argv[2]
def read(kind):
    views = {}
    for f in glob.glob(os.path.join(out, kind, "*", "stato-*.json")):
        m = re.match(r"stato-(.+)-(\d+)\.json$", os.path.basename(f))
        fps = json.load(open(f)).get("fps")
        if m and fps:
            views.setdefault(m.group(1), []).append(fps)
    return views
con = read("con")
if not senza:
    for v in sorted(con):
        s = con[v]
        print(f"{v:18} mediana {statistics.median(s):6.1f} FPS  ({len(s)} misure, min {min(s):.0f}, max {max(s):.0f})")
else:
    sen = read("senza")
    print(f"{'vista':18} {'senza ' + senza:>22} {'con':>8}  differenza")
    for v in sorted(con):
        a, b = statistics.median(sen.get(v, [0])), statistics.median(con[v])
        d = (b - a) / a * 100 if a else 0
        print(f"{v:18} {a:22.1f} {b:8.1f}  {d:+.0f}%")
PY
