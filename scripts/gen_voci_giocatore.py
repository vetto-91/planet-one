#!/usr/bin/env python3
"""Le esclamazioni del giocatore (quando si scotta o viene colpito), generate con Piper LOCALE e ffmpeg (nessuna rete).

Il personaggio del giocatore ha il suo profilo «Giocatore» in `assets/audio/voci/profili.txt` (ADR 0069).
Scrive `assets/audio/voci/giocatore/<chiave>.ogg` per ogni riga di `LINES`; il gioco le sceglie a caso
(`pain::PAIN_LINES`, stesse chiavi).

Genera solo i clip mancanti (`--force` li rifà tutti).
Richiede Piper e le voci italiane installate: `./scripts/setup_ai.sh --tts`.

Uso: scripts/gen_voci_giocatore.py [--force] [--piper PERCORSO]
"""
import argparse
import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from gen_tts_voci import convert_to_ogg, find_piper, load_profiles, synthesize  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "assets/audio/voci/giocatore"

# chiave: testo detto (segnalazione 2026-11-28_20-21-54: «ahi», «oooh», «caldo caldo», «brucia»).
LINES = {
    "ahi": "Ahi!",
    "ahia": "Ahia!",
    "oooh": "Oooh!",
    "caldo-caldo": "Caldo, caldo!",
    "brucia": "Brucia!",
    "scotta": "Ahi, scotta!",
    # Colpito in combattimento (`fire_sound::HIT_LINES`).
    "argh": "Argh!",
    "accidenti": "Accidenti!",
    "uff": "Uff!",
}


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--force", action="store_true", help="rigenera anche i clip già esistenti")
    ap.add_argument("--piper", help="percorso dell'eseguibile di Piper")
    args = ap.parse_args()
    piper = find_piper(args.piper)
    prof = load_profiles()["giocatore"]
    OUT.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory() as tmp:
        for key, text in LINES.items():
            out = OUT / f"{key}.ogg"
            if out.exists() and not args.force:
                continue
            wav = Path(tmp) / f"{key}.wav"
            synthesize(piper, prof, text, wav)
            convert_to_ogg(wav, out)
            print(out.relative_to(ROOT))


if __name__ == "__main__":
    main()
