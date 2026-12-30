#!/usr/bin/env bash
# Estrae `crates/one_engine` in un repository Git autonomo, pronto per essere
# usato o pubblicato su altri progetti (`cargo build`, `cargo test`, `cargo run --example minimal_3d`).
#
# Uso:
#   ./scripts/extract_one_engine.sh <cartella-destinazione> [--verify]
#
# - Se l'albero di lavoro `crates/one_engine` è già interamente committato in Git,
#   usa `git subtree split --prefix=crates/one_engine` preservando l'intera storia dei commit del motore
#   e sincronizza eventuali modifiche locali sopra il commit estratto.
# - Altrimenti inizializza un repository Git pulito direttamente dallo stato corrente di `crates/one_engine`.
# - Con `--verify` esegue automaticamente `cargo test --offline` e `cargo check --examples --offline`
#   nel nuovo repository estratto.

set -euo pipefail

if [ $# -lt 1 ]; then
  echo "Uso: $0 <cartella-destinazione> [--verify]" >&2
  exit 1
fi

DEST="$1"
VERIFY="${2:-}"
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
SRC="$ROOT/crates/one_engine"

if [ ! -f "$SRC/Cargo.toml" ] || [ ! -f "$SRC/macros/Cargo.toml" ]; then
  echo "Errore: $SRC non contiene un albero completo di OneEngine." >&2
  exit 2
fi

if [ -e "$DEST" ]; then
  echo "Errore: la destinazione '$DEST' esiste già. Scegli una nuova cartella o rimuovila prima." >&2
  exit 3
fi

mkdir -p "$DEST"
DEST_ABS="$(cd "$DEST" && pwd)"

# Formato oggetti Git (`sha256` per il repository GitHub `vetto-91/One-Engine`, configurabile con `ONE_ENGINE_OBJECT_FORMAT`).
OBJ_FMT="${ONE_ENGINE_OBJECT_FORMAT:-sha256}"
ROOT_FMT="$(git -C "$ROOT" rev-parse --show-object-format 2>/dev/null || echo sha1)"

# Se il formato coincide e `crates/one_engine` esiste già nella storia Git, preserva i commit con `git subtree split`.
if [ "$OBJ_FMT" = "$ROOT_FMT" ] && git -C "$ROOT" cat-file -e HEAD:crates/one_engine/Cargo.toml 2>/dev/null; then
  SPLIT_SHA="$(git -C "$ROOT" subtree split --prefix=crates/one_engine HEAD)"
  git init --object-format="$OBJ_FMT" -q -b main "$DEST_ABS"
  git -C "$DEST_ABS" pull -q "$ROOT" "$SPLIT_SHA"
else
  git init --object-format="$OBJ_FMT" -q -b main "$DEST_ABS"
fi

# Sincronizza lo stato esatto della cartella di lavoro `crates/one_engine` (escludendo `target/`),
# usando solo `find` + `tar` standard POSIX (nessuna dipendenza da `rsync`).
find "$DEST_ABS" -mindepth 1 -maxdepth 1 ! -name '.git' -exec rm -rf {} +
tar -C "$SRC" --exclude='./target' --exclude='./.git' -cf - . | tar -C "$DEST_ABS" -xf -

if [ -n "$(git -C "$DEST_ABS" status --porcelain)" ]; then
  if ! git -C "$DEST_ABS" config user.name >/dev/null 2>&1; then
    GIT_NAME="$(git -C "$ROOT" config user.name 2>/dev/null || git -C "$ROOT" log -1 --format='%an' 2>/dev/null || echo 'OneEngine Developer')"
    git -C "$DEST_ABS" config user.name "$GIT_NAME"
  fi
  if ! git -C "$DEST_ABS" config user.email >/dev/null 2>&1; then
    GIT_EMAIL="$(git -C "$ROOT" config user.email 2>/dev/null || git -C "$ROOT" log -1 --format='%ae' 2>/dev/null || echo 'dev@localhost')"
    git -C "$DEST_ABS" config user.email "$GIT_EMAIL"
  fi
  git -C "$DEST_ABS" add -A
  if git -C "$DEST_ABS" rev-parse --verify HEAD >/dev/null 2>&1; then
    git -C "$DEST_ABS" commit -q -m "chore(engine): sync working tree snapshot"
  else
    git -C "$DEST_ABS" commit -q -m "feat(engine): initial standalone OneEngine repository"
  fi
fi

echo "[ONE_ENGINE] Repository autonomo estratto in: $DEST_ABS"

if [ "$VERIFY" = "--verify" ]; then
  echo "[ONE_ENGINE] Verifica autonoma (test + esempi)..."
  # Copia temporaneamente Cargo.lock del workspace se presente, così `--offline` risolve le versioni in cache senza rete.
  if [ -f "$ROOT/Cargo.lock" ] && [ ! -f "$DEST_ABS/Cargo.lock" ]; then
    cp "$ROOT/Cargo.lock" "$DEST_ABS/Cargo.lock"
  fi
  (
    cd "$DEST_ABS"
    cargo test --offline
    ONE_ENGINE_HEADLESS=1 cargo run --example minimal_3d --offline
  )
  echo "[ONE_ENGINE] Verifica completata con successo!"
fi
