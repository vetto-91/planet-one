#!/usr/bin/env python3
"""Voci delle battute del Prologo, generate con Piper LOCALE e ffmpeg (nessuna rete). ADR 0050.

Legge le battute («> testo») delle missioni (`assets/quests/prologo/{missioni,secondarie,eventi}.txt`,
dette da chi è nella condizione `quando: parla <abitante>` della tappa) e delle confidenze
(`assets/world/segreti.txt`, dette dall'abitante della sezione) e dei compagni di strada
(`assets/world/compagni.txt`, righe «chiave: battuta» nella sezione del compagno) e dei fumetti
(`assets/world/battute.txt`, stesso formato). Per ogni battuta scrive
`assets/audio/voci/prologo/<abitante>-<hash>.ogg`, con la voce del suo profilo
(`assets/audio/voci/profili.txt`, ADR 0069).

L'hash è FNV-1a a 64 bit del testo della battuta così com'è nel file (con `{nome}`): il gioco lo
ricalcola (`voice::line_clip`) e trova la clip senza bisogno di una mappa. Nella voce `{nome}` diventa
«viaggiatore», perché il nome del giocatore non si può registrare prima.

Genera solo i clip mancanti (`--force` li rifà tutti; con `--solo NOME` solo quelli di un personaggio) e
toglie quelli di battute che non esistono più.
Richiede Piper e le voci italiane installate: `./scripts/setup_ai.sh --tts`.

Uso: scripts/gen_voci_prologo.py [--force] [--solo NOME] [--piper PERCORSO] [--elenco]
"""
import argparse
import re
import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from gen_tts_voci import convert_to_ogg, find_piper, load_profiles, synthesize  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent
MISSIONS = [ROOT / f"assets/quests/prologo/{n}.txt" for n in ("missioni", "secondarie", "eventi")] + [
    ROOT / "assets/quests/atto1/missioni.txt",
    ROOT / "assets/quests/atto1/secondarie.txt",
    ROOT / "assets/quests/atto1/eventi.txt",
]
SECRETS = ROOT / "assets/world/segreti.txt"
COMPANIONS = ROOT / "assets/world/compagni.txt"
BARKS = ROOT / "assets/world/battute.txt"
VILLAGERS = ROOT / "assets/world/abitanti.txt"
OUT = ROOT / "assets/audio/voci/prologo"


def fnv1a(text: str) -> str:
    h = 0xCBF29CE484222325
    for b in text.encode("utf-8"):
        h ^= b
        h = (h * 0x100000001B3) & 0xFFFFFFFFFFFFFFFF
    return f"{h:016x}"


def slug(name: str) -> str:
    return name.lower().replace(" ", "-")


def clip_name(speaker: str, line: str) -> str:
    return f"{slug(speaker)}-{fnv1a(line.strip())}"


def mission_lines(path: Path):
    """(abitante, battuta) per ogni tappa con `quando: parla`."""
    speaker, lines = None, []
    out = []

    def flush():
        if speaker:
            out.extend((speaker, l) for l in lines)

    for raw in path.read_text(encoding="utf-8").splitlines():
        line = raw.strip()
        if line.startswith("["):
            flush()
            speaker, lines = None, []
        elif line.startswith(">"):
            # «> [giovane] testo»: la battuta per un'età sola (ADR 0047); «> [se via-mare] testo»: solo
            # se qualcosa è sbloccato (ADR 0076). La voce è del solo testo.
            text = re.sub(r"^\[se [^\]]*\]\s*", "", line[1:].strip())
            lines.append(re.sub(r"^\[(giovane|adulto|maturo)\]\s*", "", text))
        elif line.startswith("quando:"):
            m = re.match(r"quando:\s*parla\s+(.+)$", line)
            if m:
                speaker = m.group(1).strip()
    flush()
    return out


def secret_lines(path: Path):
    out, speaker = [], None
    for raw in path.read_text(encoding="utf-8").splitlines():
        line = raw.strip()
        if line.startswith("[") and line.endswith("]"):
            speaker = line[1:-1].strip()
        elif line.startswith(">") and speaker:
            out.append((speaker, line[1:].strip()))
    return out


def companion_lines(path: Path):
    out, speaker = [], None
    for raw in path.read_text(encoding="utf-8").splitlines():
        line = raw.strip()
        if not line or line.startswith("#"):
            continue
        if line.startswith("[") and line.endswith("]"):
            speaker = line[1:-1].strip()
        elif ":" in line and speaker:
            out.append((speaker, line.split(":", 1)[1].strip()))
    return out


def villagers() -> list[str]:
    """Nomi degli abitanti (sezioni di `abitanti.txt`)."""
    names = []
    for raw in VILLAGERS.read_text(encoding="utf-8").splitlines():
        line = raw.strip()
        if line.startswith("[") and line.endswith("]"):
            names.append(line[1:-1].strip())
    return names


def bark_lines(path: Path):
    """Come `companion_lines`, ma la sezione [tutti] vale per ogni abitante, con la sua voce."""
    out = []
    for speaker, line in companion_lines(path):
        if speaker == "tutti":
            out.extend((name, line) for name in villagers())
        else:
            out.append((speaker, line))
    return out


# Voce narrante delle scene raccontate (la traversata, `src/cutscene.rs`): profilo «Narratore».
NARRATOR = "Narratore"
# Funzioni Rust con le righe delle scene raccontate: (file, nome della funzione).
NARRATED = [(ROOT / "src/cutscene.rs", "departure_lines"), (ROOT / "src/crossing.rs", "return_lines")]


def narration_lines():
    """(Narratore, riga) per ogni stringa delle funzioni in NARRATED (fino alla graffa di chiusura in colonna 0)
    e per ogni `racconto:` delle missioni (la soglia dell'Arco, ADR 0076)."""
    out = []
    for path in MISSIONS:
        for raw in path.read_text(encoding="utf-8").splitlines():
            if raw.strip().startswith("racconto:"):
                out.append((NARRATOR, raw.split(":", 1)[1].strip()))
    for path, fn in NARRATED:
        src = path.read_text(encoding="utf-8")
        start = src.index(f"fn {fn}(")
        end = src.index("\n}\n", start)
        for m in re.finditer(r'"((?:[^"\\]|\\.)*)"', src[start:end]):
            text = m.group(1).strip()
            if text and text not in ("profonda", "mare"):
                out.append((NARRATOR, text))
    return out


def spoken(line: str) -> str:
    return line.replace("{nome}", "viaggiatore")


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--force", action="store_true")
    ap.add_argument("--piper")
    ap.add_argument("--solo", help="solo le battute di questo personaggio")
    ap.add_argument("--elenco", action="store_true", help="mostra le battute senza generare nulla")
    args = ap.parse_args()
    pairs = [p for path in MISSIONS for p in mission_lines(path)] + secret_lines(SECRETS) + companion_lines(COMPANIONS) + bark_lines(BARKS) + narration_lines()
    wanted = {clip_name(s, l): (s, l) for s, l in pairs}
    if args.elenco:
        for name, (s, l) in sorted(wanted.items()):
            print(f"{name}\t{s}\t{l}")
        print(f"{len(wanted)} battute")
        return
    profiles = load_profiles()
    missing = sorted({s for s, _ in wanted.values() if slug(s) not in profiles})
    if missing:
        sys.exit(f"Nessun profilo di voce per: {', '.join(missing)} (scripts/assign_voci.py)")
    piper = find_piper(args.piper)
    OUT.mkdir(parents=True, exist_ok=True)
    made = 0
    for name, (speaker, line) in sorted(wanted.items()):
        if args.solo and slug(speaker) != slug(args.solo):
            continue
        out = OUT / f"{name}.ogg"
        if out.exists() and not args.force:
            continue
        with tempfile.TemporaryDirectory() as tmp:
            wav = Path(tmp) / "clip.wav"
            synthesize(piper, profiles[slug(speaker)], spoken(line), wav)
            convert_to_ogg(wav, out)
        made += 1
        print(f"  {name}: {line}")
    stale = [p for p in OUT.glob("*.ogg") if p.stem not in wanted]
    for p in stale:
        p.unlink()
    print(f"{made} voci nuove, {len(stale)} tolte, {len(wanted)} in tutto")


if __name__ == "__main__":
    main()
