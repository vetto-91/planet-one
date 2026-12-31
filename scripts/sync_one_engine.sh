#!/usr/bin/env bash
# Sincronizza `crates/one_engine` con il repository autonomo `/home/agent/One-Engine`
# (https://github.com/vetto-91/One-Engine.git), mantenendo `Project-One` auto-contenuto
# e il repository `One-Engine` sempre allineato per commit, tag e push dedicati.
#
# Uso:
#   ./scripts/sync_one_engine.sh            # copia crates/one_engine -> ../One-Engine e mostra git status
#   ./scripts/sync_one_engine.sh --from-repo # direzione inversa: ../One-Engine -> crates/one_engine
#   ./scripts/sync_one_engine.sh --check    # verifica che le due copie siano identiche byte per byte

set -euo pipefail

MODE="${1:-to-repo}"
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
CRATE_DIR="$ROOT/crates/one_engine"
REPO_DIR="${ONE_ENGINE_REPO:-/home/agent/One-Engine}"

if [ ! -d "$CRATE_DIR" ]; then
  echo "Errore: cartella $CRATE_DIR non trovata." >&2
  exit 1
fi
if [ ! -d "$REPO_DIR/.git" ]; then
  echo "Errore: repository Git di One-Engine non trovato in $REPO_DIR." >&2
  exit 1
fi

case "$MODE" in
  --check)
    diff -rq -x .git -x target -x Cargo.lock "$CRATE_DIR" "$REPO_DIR"
    echo "[ONE_ENGINE] Allineamento verificato: crates/one_engine e $REPO_DIR sono identici."
    ;;
  --from-repo)
    find "$CRATE_DIR" -mindepth 1 -maxdepth 1 ! -name 'target' -exec rm -rf {} +
    tar -C "$REPO_DIR" --exclude='./.git' --exclude='./target' --exclude='./Cargo.lock' -cf - . | tar -C "$CRATE_DIR" -xf -
    echo "[ONE_ENGINE] Sincronizzato $REPO_DIR -> crates/one_engine"
    git -C "$ROOT" status -sb -- crates/one_engine
    ;;
  to-repo|--to-repo)
    find "$REPO_DIR" -mindepth 1 -maxdepth 1 ! -name '.git' ! -name 'target' ! -name 'Cargo.lock' -exec rm -rf {} +
    tar -C "$CRATE_DIR" --exclude='./.git' --exclude='./target' --exclude='./Cargo.lock' -cf - . | tar -C "$REPO_DIR" -xf -
    echo "[ONE_ENGINE] Sincronizzato crates/one_engine -> $REPO_DIR"
    git -C "$REPO_DIR" status -sb
    ;;
  *)
    echo "Uso: $0 [--to-repo | --from-repo | --check]" >&2
    exit 2
    ;;
esac
