#!/usr/bin/env python3
"""Voci degli abitanti e dei congedi, generate con Piper LOCALE e ffmpeg (nessuna rete).

Per ogni persona in `assets/ai/<nome>.txt` legge le prime battute (`saluto:`, separate da « / ») e le
scrive con la voce del suo profilo (`assets/audio/voci/profili.txt`, ADR 0069) in
`assets/audio/voci/abitanti/<nome>-<n>.ogg`. Poi genera i congedi: due saluti di commiato per ogni
personaggio dei profili (tranne il Narratore), con la sua voce, in `assets/audio/voci/congedo/<nome>-<n>.ogg`
(`voice::farewell_clip`).

Genera solo i clip mancanti (`--force` li rifà tutti; con `--solo NOME` solo quelli di un personaggio).
Richiede Piper e le voci italiane installate: `./scripts/setup_ai.sh --tts`.

Uso: scripts/gen_voci_abitanti.py [--force] [--solo NOME] [--piper PERCORSO]
"""
import argparse
import re
import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from gen_tts_voci import (  # noqa: E402
    Profile, convert_to_ogg, find_piper, load_profiles, slug, synthesize,
)

ROOT = Path(__file__).resolve().parent.parent
PERSONE = ROOT / "assets/ai"
OUT = ROOT / "assets/audio/voci"
CONGEDI = [
    "Arrivederci.",
    "A presto, viaggiatore.",
    "Buona strada!",
    "Che il cammino vi sia lieve.",
    "Tornate a trovarci.",
    "Fate buon viaggio.",
]
# Quanti congedi per personaggio (`voice::FAREWELLS`).
FAREWELLS = 2
NARRATOR = "narratore"


def fnv1a(text: str) -> int:
    h = 0xCBF29CE484222325
    for b in text.encode("utf-8"):
        h ^= b
        h = (h * 0x100000001B3) & 0xFFFFFFFFFFFFFFFF
    return h


def farewells(name: str) -> list[str]:
    """I due congedi del personaggio, scelti dal suo nome (sempre gli stessi, diversi fra loro)."""
    h = fnv1a(name)
    first = h % len(CONGEDI)
    second = (first + 1 + (h // len(CONGEDI)) % (len(CONGEDI) - 1)) % len(CONGEDI)
    return [CONGEDI[first], CONGEDI[second]]


def greetings(path: Path) -> list[str]:
    for raw in path.read_text(encoding="utf-8").splitlines():
        line = raw.strip()
        if line.startswith("saluto:"):
            return [s.strip() for s in re.split(r"\s/\s", line.split(":", 1)[1]) if s.strip()]
    return []


def make(piper: Path, prof: Profile, text: str, out: Path, force: bool):
    if out.exists() and not force:
        return
    out.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory() as tmp:
        wav = Path(tmp) / "clip.wav"
        synthesize(piper, prof, text, wav)
        convert_to_ogg(wav, out)
    print(f"  {out.relative_to(OUT)}: {text}")


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--force", action="store_true")
    ap.add_argument("--solo", help="solo questo personaggio (nome come nei profili)")
    ap.add_argument("--piper")
    args = ap.parse_args()
    piper = find_piper(args.piper)
    profiles = load_profiles()
    only = slug(args.solo) if args.solo else None
    if only and only not in profiles:
        sys.exit(f"Nessun profilo per «{args.solo}»")
    for path in sorted(PERSONE.glob("*.txt")):
        # `modelli.txt` è il catalogo dei modelli della IA (ADR 0072), non una persona.
        if path.stem in ("README", "modelli") or (only and path.stem != only):
            continue
        prof = profiles.get(path.stem)
        if prof is None:
            sys.exit(f"Nessun profilo di voce per {path.name}: scripts/assign_voci.py")
        for n, text in enumerate(greetings(path), 1):
            make(piper, prof, text, OUT / "abitanti" / f"{path.stem}-{n}.ogg", args.force)
    wanted = set()
    for key, prof in profiles.items():
        if key == NARRATOR:
            continue
        for n, text in enumerate(farewells(prof.name), 1):
            out = OUT / "congedo" / f"{key}-{n}.ogg"
            wanted.add(out.name)
            if not only or key == only:
                make(piper, prof, text, out, args.force)
    # I congedi di prima (uno maschile e uno femminile per tutti) e quelli di chi non c'è più.
    for old in (OUT / "congedo").glob("*.ogg"):
        if old.name not in wanted:
            old.unlink()
            print(f"  tolto congedo/{old.name}")


if __name__ == "__main__":
    main()
