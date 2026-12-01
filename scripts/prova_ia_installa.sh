#!/usr/bin/env bash
# Prova senza internet dell'installazione guidata dell'IA (ADR 0072), solo Linux x86_64.
#
# Prepara un finto Ollama (prove/ia-installa/ollama_finto.py) impacchettato come la release vera
# (.tar.zst con il suo sha256sum.txt), un finto Piper e voci finte; li serve da un server HTTP su
# 127.0.0.1 e lancia il copione prove/ia-installa/copione.txt con PLANET_ONE_AI_MIRROR, in una
# cartella dati nuova. Il copione non sta in prove/*.txt: il giro completo non lo lancia, così non
# scarica niente da internet per sbaglio.
set -euo pipefail
cd "$(dirname "$0")/.."
W="$(mktemp -d "${TMPDIR:-/tmp}/planet-one-ia.XXXXXX")"
M="$W/mirror"
mkdir -p "$M/ollama" "$M/piper" "$W/pkg/bin" "$W/piperpkg/piper"

cp prove/ia-installa/ollama_finto.py "$W/pkg/bin/ollama"
chmod +x "$W/pkg/bin/ollama"
mkdir -p "$W/pkg/lib/ollama"
echo cpu > "$W/pkg/lib/ollama/libggml-cpu.so"
tar -C "$W/pkg" -cf - bin lib | zstd -q -o "$M/ollama/ollama-linux-amd64.tar.zst"
# Il supporto AMD: aggiunge lib/ollama/rocm_v7_2/ senza togliere il resto di lib/.
mkdir -p "$W/rocm/lib/ollama/rocm_v7_2"
echo rocm > "$W/rocm/lib/ollama/rocm_v7_2/libamdhip64.so"
tar -C "$W/rocm" -cf - lib | zstd -q -o "$M/ollama/ollama-linux-amd64-rocm.tar.zst"
(cd "$M/ollama" && sha256sum ollama-linux-amd64.tar.zst ollama-linux-amd64-rocm.tar.zst \
  | sed 's#  #  ./#' > sha256sum.txt)

# Il microfono: un finto whisper-cli in una cartella in cima, come l'archivio vero, e il modello.
mkdir -p "$M/whisper" "$M/whisper-model" "$W/whisper/whisper-bin-ubuntu-x64"
printf '#!/bin/sh\nexit 0\n' > "$W/whisper/whisper-bin-ubuntu-x64/whisper-cli"
chmod +x "$W/whisper/whisper-bin-ubuntu-x64/whisper-cli"
echo lib > "$W/whisper/whisper-bin-ubuntu-x64/libwhisper.so.1"
tar -C "$W/whisper" -czf "$M/whisper/whisper-bin-ubuntu-x64.tar.gz" whisper-bin-ubuntu-x64
(cd "$M/whisper" && sha256sum whisper-bin-ubuntu-x64.tar.gz > sha256sum.txt)
head -c 3000000 /dev/urandom > "$M/whisper-model/ggml-base.bin"
(cd "$M/whisper-model" && sha256sum ggml-base.bin > sha256sum.txt)

printf '#!/bin/sh\nexit 0\n' > "$W/piperpkg/piper/piper"
chmod +x "$W/piperpkg/piper/piper"
tar -C "$W/piperpkg" -czf "$M/piper/piper_linux_x86_64.tar.gz" piper
for v in riccardo/x_low paola/medium serena/medium; do
  n="${v%/*}"; q="${v#*/}"; d="$M/voices/$n/$q"
  mkdir -p "$d"
  head -c 2000000 /dev/urandom > "$d/it_IT-$n-$q.onnx"
  echo '{}' > "$d/it_IT-$n-$q.onnx.json"
done

PORT="$(python3 -c 'import socket; s=socket.socket(); s.bind(("127.0.0.1",0)); print(s.getsockname()[1])')"
python3 -m http.server --bind 127.0.0.1 "$PORT" --directory "$M" > "$W/server.log" 2>&1 &
SERVER=$!
trap 'kill $SERVER 2>/dev/null; rm -rf "$W"' EXIT
sleep 1

export PLANET_ONE_AI_MIRROR="http://127.0.0.1:$PORT"
export PLANET_ONE_DATA_DIR="$W/dati"
scripts/beta_check.sh "${1:-prove/ia-installa/copione.txt}"
