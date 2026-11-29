#!/usr/bin/env bash
# Prepara un sysroot con le librerie di sistema di Ubuntu 22.04 (glibc 2.35), per costruire il pacchetto
# Linux su un sistema più nuovo senza che l'eseguibile chieda una glibc recente (ADR 0004).
#
# Scarica da archive.ubuntu.com i pacchetti che servono al collegamento del gioco, ne verifica la firma
# (InRelease con le chiavi dell'archivio Ubuntu) e l'hash, e li estrae con `dpkg-deb -x` in una cartella.
# Non installa nulla nel sistema e non chiede root.
#
# Uso:
#   ./scripts/sysroot_jammy.sh           # una tantum (~15 MB); se il sysroot c'è già non fa nulla
#   ./scripts/sysroot_jammy.sh --force   # lo rifà da capo (aggiornamenti di sicurezza di jammy)
# Poi: ./scripts/package_linux.sh vX.Y.Z.W --glibc-2.35
set -euo pipefail

DEST="${PLANET_ONE_SYSROOT:-$HOME/.local/share/planet-one-build/sysroot-jammy}"
MIRROR="https://archive.ubuntu.com/ubuntu"
# In ordine di preferenza a parità di versione; si prende comunque la versione più alta.
SUITES="jammy-updates jammy-security jammy"
PKGS="libc6 libc6-dev linux-libc-dev libgcc-s1 libasound2 libasound2-dev libudev1 libudev-dev"
KEYRING="/usr/share/keyrings/ubuntu-archive-keyring.gpg"

if [ -f "$DEST/.pronto" ] && [ "${1:-}" != "--force" ]; then
  echo "Sysroot già pronto: $DEST"
  exit 0
fi
for tool in curl gpgv xz dpkg-deb sha256sum awk; do
  command -v "$tool" >/dev/null || { echo "Serve $tool."; exit 1; }
done
[ -f "$KEYRING" ] || { echo "Manca il portachiavi dell'archivio Ubuntu ($KEYRING)."; exit 1; }

# I file scaricati stanno accanto al sysroot, in una cartella a parte, e si cancellano alla fine.
work="$(dirname "$DEST")/scarico-jammy"
rm -rf "$work" "$DEST"
mkdir -p "$work" "$DEST"
trap 'rm -rf "$work"' EXIT

# Indici dei pacchetti, verificati: firma dell'InRelease, poi hash di Packages.xz scritto lì dentro.
for suite in $SUITES; do
  curl -fsSL -o "$work/$suite.InRelease" "$MIRROR/dists/$suite/InRelease"
  gpgv --keyring "$KEYRING" --output "$work/$suite.Release" "$work/$suite.InRelease" 2>/dev/null \
    || { echo "Firma di $suite non valida: annullato."; exit 1; }
  want="$(awk '/^SHA256:/{s=1;next} /^[A-Za-z]/{s=0} s && $3=="main/binary-amd64/Packages.xz"{print $1}' "$work/$suite.Release")"
  [ -n "$want" ] || { echo "Indice di $suite senza Packages.xz: annullato."; exit 1; }
  curl -fsSL -o "$work/$suite.Packages.xz" "$MIRROR/dists/$suite/main/binary-amd64/Packages.xz"
  got="$(sha256sum "$work/$suite.Packages.xz" | cut -d' ' -f1)"
  [ "$got" = "$want" ] || { echo "Hash dell'indice di $suite errato: annullato."; exit 1; }
  xz -dc "$work/$suite.Packages.xz" > "$work/$suite.Packages"
done

: > "$DEST/VERSIONI.txt"
for pkg in $PKGS; do
  # La versione più alta fra le suite, con file e hash dall'indice verificato.
  best=""
  for suite in $SUITES; do
    line="$(awk -v p="$pkg" '
      /^Package: /{name=$2; ver=""; file=""; sum=""}
      /^Version: /{ver=$2}
      /^Filename: /{file=$2}
      /^SHA256: /{sum=$2}
      /^$/{ if (name==p && ver!="") { print ver, file, sum }; name="" }
      END{ if (name==p && ver!="") print ver, file, sum }' "$work/$suite.Packages" | head -1)"
    [ -n "$line" ] || continue
    if [ -z "$best" ] || dpkg --compare-versions "${line%% *}" gt "${best%% *}"; then
      best="$line"
    fi
  done
  [ -n "$best" ] || { echo "Pacchetto $pkg non trovato in jammy: annullato."; exit 1; }
  read -r ver file sum <<< "$best"
  deb="$work/$(basename "$file")"
  curl -fsSL -o "$deb" "$MIRROR/$file"
  [ "$(sha256sum "$deb" | cut -d' ' -f1)" = "$sum" ] || { echo "Hash di $pkg errato: annullato."; exit 1; }
  dpkg-deb -x "$deb" "$DEST"
  echo "$pkg $ver" >> "$DEST/VERSIONI.txt"
  echo "  $pkg $ver"
done

# I link simbolici assoluti (es. libasound.so -> /usr/lib/...) puntano al sistema: si rifanno relativi,
# dentro il sysroot. Gli script ld come libc.so restano così: ld cerca i loro percorsi nel sysroot.
while IFS= read -r link; do
  target="$(readlink "$link")"
  case "$target" in
    /*) ln -sfn "$(realpath -m --relative-to="$(dirname "$link")" "$DEST$target")" "$link" ;;
  esac
done < <(find "$DEST" -type l)

touch "$DEST/.pronto"
echo "Sysroot di Ubuntu 22.04 pronto: $DEST"
