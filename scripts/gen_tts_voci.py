#!/usr/bin/env python3
"""Genera i clip OGG delle voci registrate con Piper (TTS LOCALE) e ffmpeg.

Tutto gira in locale, senza rete (vincolo del progetto: nessun servizio cloud, nemmeno in
sviluppo). Richiede Piper e almeno una voce italiana: `./scripts/setup_ai.sh --tts`.

Legge docs/voci/ladro.txt e docs/voci/viandante.txt e salva in:
  - assets/audio/voci/ladro/{ID}.ogg
  - assets/audio/voci/viandante/{ID}.ogg

La voce di ogni personaggio (voce base, altezza, velocità, noise) sta in
`assets/audio/voci/profili.txt` (ADR 0069); qui ci sono anche le funzioni comuni agli altri script
delle voci (`profile`, `synthesize`, `convert_to_ogg`).

Per sicurezza genera SOLO i clip mancanti (quelli esistenti non vengono toccati); usa --force per
rigenerarli.

Uso: scripts/gen_tts_voci.py [--force] [--solo viandante|ladro] [--piper PERCORSO]
"""
import argparse
import os
import re
import shutil
import subprocess
import sys
import tempfile
import wave
from dataclasses import dataclass
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
DOCS_VOCI = ROOT / "docs/voci"
AUDIO_VOCI = ROOT / "assets/audio/voci"

PROFILES = AUDIO_VOCI / "profili.txt"

# Battute registrate del ladro e del Viandante: cartella → (personaggio nei profili, testi).
CHARACTERS = {
    "ladro": ("Ladro", DOCS_VOCI / "ladro.txt"),
    "viandante": ("Viandante", DOCS_VOCI / "viandante.txt"),
}


@dataclass(frozen=True)
class Profile:
    """Una riga di `assets/audio/voci/profili.txt` (come `voice::VoiceProfile` nel gioco)."""

    name: str
    voice: str
    pitch: float
    length: float
    noise_scale: float
    noise_w: float
    female: bool

    @property
    def factor(self) -> float:
        """Fattore di frequenza dell'altezza: 2^(semitoni/12)."""
        return 2 ** (self.pitch / 12)


def slug(name: str) -> str:
    return name.strip().lower().replace(" ", "-")


def load_profiles() -> dict[str, Profile]:
    """I profili, per nome in forma di slug («don-anselmo»)."""
    out = {}
    for raw in PROFILES.read_text(encoding="utf-8").splitlines():
        line = raw.strip()
        if not line or line.startswith("#"):
            continue
        f = [p.strip() for p in line.split("|")]
        if len(f) != 7 or f[6] not in ("m", "f"):
            sys.exit(f"Riga dei profili non valida: {line}")
        num = [float(x.replace(",", ".").replace("−", "-")) for x in f[2:6]]
        out[slug(f[0])] = Profile(f[0], f[1], *num, f[6] == "f")
    return out


def profile(name: str) -> Profile:
    """Il profilo del personaggio `name`; esce con un errore se manca."""
    p = load_profiles().get(slug(name))
    if p is None:
        sys.exit(f"Nessun profilo di voce per «{name}»: aggiungilo con scripts/assign_voci.py")
    return p


def data_dir() -> Path:
    if sys.platform == "win32":
        return Path(os.environ.get("LOCALAPPDATA", ".")) / "planet-one"
    if sys.platform == "darwin":
        return Path.home() / "Library/Application Support/planet-one"
    return Path(os.environ.get("XDG_DATA_HOME", Path.home() / ".local/share")) / "planet-one"


def find_piper(explicit: str | None) -> Path:
    exe = "piper.exe" if sys.platform == "win32" else "piper"
    cands = [explicit, os.environ.get("PLANET_ONE_PIPER")]
    ai = data_dir() / "ai" / "piper"
    cands += [ai / "piper" / exe, ai / exe, shutil.which("piper")]
    for c in cands:
        if c and Path(c).is_file():
            return Path(c)
    sys.exit("Piper non trovato: esegui ./scripts/setup_ai.sh --tts (installazione locale una tantum).")


def parse_voci_file(path: Path) -> list[tuple[str, str, str]]:
    """Ritorna lista di (id_battuta, quando, testo)."""
    items = []
    pattern = re.compile(r"^([LV]-\d{3})\s*\|\s*([^|]+)\s*\|\s*(.+)$")
    for raw in path.read_text(encoding="utf-8").splitlines():
        m = pattern.match(raw.strip())
        if m:
            items.append((m.group(1).strip(), m.group(2).strip(), m.group(3).strip()))
    return items


LEXICON = Path(__file__).resolve().parent.parent / "assets" / "audio" / "voci" / "pronuncia.txt"


def lexicon() -> list[tuple[str, str]]:
    """Le coppie (parola, come leggerla) di `assets/audio/voci/pronuncia.txt`."""
    pairs = []
    if LEXICON.is_file():
        for raw in LEXICON.read_text(encoding="utf-8").splitlines():
            line = raw.strip()
            if line and not line.startswith("#") and "=>" in line:
                word, said = (p.strip() for p in line.split("=>", 1))
                if word and said:
                    pairs.append((word, said))
    return pairs


def respell(text: str) -> str:
    """Applica il lessico di pronuncia, a parole intere."""
    import re

    for word, said in lexicon():
        text = re.sub(rf"(?<!\w){re.escape(word)}(?!\w)", said, text)
    return text


def model_of(prof: Profile) -> Path:
    model = data_dir() / "ai" / "voices" / f"{prof.voice}.onnx"
    if not model.is_file():
        sys.exit(f"Voce non installata: {model.name} (./scripts/setup_ai.sh --tts)")
    return model


def config_for(model: Path) -> list[str]:
    """`--config` per le voci di Piper 1.5 (serena), come `ai::tts::compat_config` nel gioco: il Piper
    del gioco non carica una mappa dei fonemi con simboli di due caratteri (dittonghi inglesi, inutili
    in italiano), quindi si usa una copia della configurazione senza di loro. ADR 0069."""
    import json

    cfg = json.loads(model.with_suffix(".onnx.json").read_text(encoding="utf-8"))
    ids = cfg.get("phoneme_id_map", {})
    keep = {k: v for k, v in ids.items() if len(k) == 1}
    if len(keep) == len(ids):
        return []
    cfg["phoneme_id_map"] = keep
    out = model.with_suffix(".onnx.compat.json")
    out.write_text(json.dumps(cfg, ensure_ascii=False), encoding="utf-8")
    return ["--config", str(out)]


def synthesize(piper: Path, prof: Profile, text: str, out_wav: Path):
    """Piper locale: testo su stdin, WAV su file (nessuna rete). Il lessico di pronuncia si applica qui.

    L'altezza come nel gioco (`ai::tts::synthesize`, ADR 0069): Piper genera più lento del fattore
    d'altezza, poi il WAV si dichiara a una frequenza moltiplicata per lo stesso fattore."""
    text = respell(text)
    model = model_of(prof)
    subprocess.run(
        [
            str(piper), "--model", str(model), *config_for(model),
            "--length_scale", f"{prof.length * prof.factor:.3f}",
            "--noise_scale", f"{prof.noise_scale:.3f}",
            "--noise_w", f"{prof.noise_w:.3f}",
            "--output_file", str(out_wav),
        ],
        input=text.encode("utf-8"), stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, check=True,
    )
    with wave.open(str(out_wav), "rb") as w:
        params, frames = w.getparams(), w.readframes(w.getnframes())
    with wave.open(str(out_wav), "wb") as w:
        w.setparams(params._replace(framerate=round(params.framerate * prof.factor)))
        w.writeframes(frames)


def convert_to_ogg(in_wav: Path, out_ogg: Path):
    """Converte in OGG Vorbis 48 kHz mono normalizzato con ffmpeg (locale)."""
    cmd = [
        "ffmpeg", "-y", "-i", str(in_wav),
        "-af", "highpass=f=80,loudnorm=I=-16:TP=-1.0:LRA=11,afade=t=in:ss=0:d=0.01",
        "-ar", "48000", "-ac", "1", "-c:a", "libvorbis", "-q:a", "6", str(out_ogg),
    ]
    subprocess.run(cmd, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, check=True)
    # loudnorm non è affidabile sulle clip brevi: si alza a mano se il picco è basso.
    sys.path.insert(0, str(Path(__file__).resolve().parent))
    from normalize_voci import normalize_file

    normalize_file(out_ogg)


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--force", action="store_true", help="rigenera anche i clip già esistenti")
    ap.add_argument("--piper", help="percorso dell'eseguibile di Piper")
    ap.add_argument("--solo", choices=sorted(CHARACTERS), help="genera solo questo personaggio")
    args = ap.parse_args()

    piper = find_piper(args.piper)
    for key, (who, txt) in CHARACTERS.items():
        if args.solo and key != args.solo:
            continue
        out_dir = AUDIO_VOCI / key
        out_dir.mkdir(parents=True, exist_ok=True)
        prof = profile(who)
        items = parse_voci_file(txt)
        print(f"=== {key.upper()} ({len(items)} battute, voce {prof.voice} {prof.pitch:+.1f}) ===")
        for item_id, _when, text in items:
            out_ogg = out_dir / f"{item_id}.ogg"
            if out_ogg.exists() and not args.force:
                print(f"  [{item_id}] già presente, salto")
                continue
            # Battuta componibile (V-004): versione predefinita con i valori del chiosco.
            tts_text = text.replace("{direzione}", "nord-est").replace("{N}", "45")
            with tempfile.TemporaryDirectory() as tmp:
                wav = Path(tmp) / "clip.wav"
                print(f'  [{item_id}] "{tts_text}" -> {out_ogg.name}')
                synthesize(piper, prof, tts_text, wav)
                convert_to_ogg(wav, out_ogg)


if __name__ == "__main__":
    main()
