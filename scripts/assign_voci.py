#!/usr/bin/env python3
"""Assegna a ogni personaggio parlante un profilo di voce Piper e lo scrive in
`assets/audio/voci/profili.txt` (ADR 0069). Nessuna rete, nessun Piper: solo un calcolo.

Personaggi: gli abitanti di `assets/world/abitanti.txt` e `assets/world/nord/abitanti.txt` (il genere
viene dal modello: `civile-f-*` e `arciera` sono donne), più chi parla fuori da quei file (EXTRA).

L'assegnazione è deterministica: per ogni voce base c'è una griglia di altezze (semitoni) e velocità
(`length_scale`); i personaggi la occupano uno alla volta prendendo la casella più lontana da quelle già
prese con la stessa voce (massimo della distanza minima). Chi sta insieme (stessa casa, le guardie di una
regione, i compagni) conta il doppio, così finisce più lontano. La velocità preferita è la `velocita:`
che la persona `assets/ai/<nome>.txt` aveva prima dei profili (vedi PREFERRED).

Per non disfare le modifiche a mano, i personaggi già nel file restano come sono e si assegnano solo i
nuovi; `--rifai` ricalcola tutto. `--stampa` mostra il risultato senza scrivere.

Uso: scripts/assign_voci.py [--rifai] [--stampa]
"""
import argparse
import math
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "assets/audio/voci/profili.txt"
VILLAGERS = [ROOT / "assets/world/abitanti.txt", ROOT / "assets/world/nord/abitanti.txt"]

MALE = "it_IT-riccardo-x_low"
PAOLA = "it_IT-paola-medium"
SERENA = "it_IT-serena-medium"

# Valori di base delle voci (dai loro `.onnx.json`): noise_scale, noise_w.
NOISE = {MALE: (0.667, 0.8), PAOLA: (0.8, 0.8), SERENA: (0.6, 0.4)}

# Chi parla ma non è fra gli abitanti: (nome, genere, gruppo).
EXTRA = [
    ("Viandante", "m", ""),
    ("Ladro", "m", ""),
    # Le esclamazioni del giocatore (`fire_sound`), voce scelta a mano.
    ("Giocatore", "m", ""),
    ("Lino il carrettiere", "m", "strada"),
    ("Bandito del ponte", "m", "strada"),
]
# Voce narrante delle scene raccontate: fissa, un po' più lenta.
NARRATOR = ("Narratore", SERENA, 0.0, 1.12, 0.6, 0.4, "f")
# Compagni di strada: viaggiano insieme (ADR 0049).
COMPANIONS = {"Silvia", "Guardia Dino"}
# Velocità che i personaggi avevano prima dei profili (`velocita:` delle persone, ladro e viandante
# dallo script delle voci): restano la preferenza dell'assegnazione.
PREFERRED = {
    "Ladro": 0.92,
    "Agnese": 1.1,
    "Don Anselmo": 1.12,
    "Ettore": 1.15,
    "Ferruccio": 1.05,
    "Gaspare": 1.1,
    "Guardia Aldo": 0.95,
    "Guardia Carlo": 1.1,
    "Guardia Dino": 0.9,
    "Guardia Ennio": 0.95,
    "Guardia Fausto": 0.95,
    "Guardia Gino": 0.95,
    "Guardia Ivo": 0.95,
    "Guardia Livio": 0.95,
    "Guardia Mario": 0.95,
    "Nina": 0.95,
    "Osvaldo": 0.95,
    "Pietro": 0.9,
    "Rosa": 1.15,
    "Tonio": 0.9,
}

# Griglie a nido d'ape: una riga per velocità (passo 0,04) e altezze a un semitono l'una dall'altra,
# spostate di mezzo semitono nelle righe dispari. Così due caselle distano almeno 0,7 (un semitono vale
# quanto 0,08 di velocità): mai due voci a mezzo semitono e stessa velocità.
LENGTHS = [0.86, 0.9, 0.94, 0.98, 1.02, 1.06, 1.1, 1.14]
LENGTH_UNIT = 0.08


def lattice(low: float, high: float):
    """Caselle (altezza, velocità) con le altezze fra `low` e `high`."""
    cells = []
    for row, length in enumerate(LENGTHS):
        pitch = low + (0.5 if row % 2 else 0.0)
        while pitch <= high + 1e-9:
            cells.append((pitch, length))
            pitch += 1.0
    return cells


MALE_CELLS = lattice(-4.0, 3.0)
FEMALE_CELLS = lattice(-2.5, 2.5)


def fnv1a(text: str) -> int:
    h = 0xCBF29CE484222325
    for b in text.encode("utf-8"):
        h ^= b
        h = (h * 0x100000001B3) & 0xFFFFFFFFFFFFFFFF
    return h


def slug(name: str) -> str:
    return name.lower().replace(" ", "-")


def villagers():
    """(nome, genere, gruppo) degli abitanti, nell'ordine dei file, senza doppioni."""
    out, seen = [], set()
    for path in VILLAGERS:
        region = path.parent.name
        name = model = house = None

        def flush():
            if name and name not in seen:
                seen.add(name)
                female = model.startswith("civile-f") or model == "arciera"
                guard = model == "guardia" or name.startswith(("Guardia", "Capitano"))
                if name in COMPANIONS:
                    group = "compagni"
                elif guard or (model == "arciera" and name.startswith("Guardia")):
                    group = f"guardie-{region}"
                else:
                    group = f"casa-{region}-{house}" if house else ""
                out.append((name, "f" if female else "m", group))

        for raw in path.read_text(encoding="utf-8").splitlines():
            line = raw.strip()
            if line.startswith("[") and line.endswith("]"):
                flush()
                name, model, house = line[1:-1].strip(), "", None
            elif line.startswith("modello:"):
                model = line.split(":", 1)[1].strip()
            elif line.startswith("casa:"):
                parts = line.split(":", 1)[1].split()
                house = " ".join(parts[:2])
        flush()
    return out


def read_profiles():
    """Profili già scritti: nome → tupla come NARRATOR."""
    out = {}
    if OUT.is_file():
        for raw in OUT.read_text(encoding="utf-8").splitlines():
            line = raw.strip()
            if not line or line.startswith("#"):
                continue
            f = [p.strip() for p in line.split("|")]
            if len(f) == 7:
                out[f[0]] = (f[0], f[1], float(f[2]), float(f[3]), float(f[4]), float(f[5]), f[6])
    return out


def distance(a, b):
    return math.hypot(a[0] - b[0], (a[1] - b[1]) / LENGTH_UNIT)


def noise(name: str, voice: str):
    ns, nw = NOISE[voice]
    h = fnv1a(name)
    ns += (-0.12, -0.06, 0.0, 0.06, 0.12)[h % 5]
    nw += (-0.2, -0.1, 0.0, 0.1, 0.2)[(h // 5) % 5]
    return round(min(max(ns, 0.3), 1.0), 2), round(min(max(nw, 0.2), 1.0), 2)


def assign(people, kept):
    """Profili per `people` (nome, genere, gruppo), tenendo fermi quelli in `kept`."""
    group_of = {n: g for n, _, g in people}
    taken = {}  # voce → [(altezza, velocità, nome)]
    for p in [*kept.values(), NARRATOR]:
        taken.setdefault(p[1], []).append((p[2], p[3], p[0]))
    # Prima i gruppi più numerosi (le guardie), poi gli altri nell'ordine dei file.
    sizes = {}
    for _, _, g in people:
        if g:
            sizes[g] = sizes.get(g, 0) + 1
    order = sorted(
        (p for p in people if p[0] not in kept),
        key=lambda p: -sizes.get(p[2], 0) if p[2] else 0,
    )
    result = dict(kept)
    for name, sex, group in order:
        voices = [MALE] if sex == "m" else [PAOLA, SERENA]
        cells = MALE_CELLS if sex == "m" else FEMALE_CELLS
        pref = PREFERRED.get(name, 1.0)
        best = None
        for voice in voices:
            for pitch, length in cells:
                if any(abs(p - pitch) < 1e-9 and abs(l - length) < 1e-9 for p, l, _ in taken.get(voice, [])):
                    continue
                near = 10.0
                for p, l, other in taken.get(voice, []):
                    d = distance((pitch, length), (p, l))
                    if group and group_of.get(other) == group:
                        d *= 0.5
                    near = min(near, d)
                # Meglio vicino alla velocità preferita e alle altezze centrali.
                score = near - abs(length - pref) / LENGTH_UNIT * 0.3 - abs(pitch) * 0.05
                if best is None or score > best[0] + 1e-9:
                    best = (score, voice, pitch, length)
        _, voice, pitch, length = best
        ns, nw = noise(name, voice)
        result[name] = (name, voice, pitch, length, ns, nw, sex)
        taken.setdefault(voice, []).append((pitch, length, name))
    return result


HEADER = """\
# Profili delle voci dei personaggi (ADR 0069). Unica fonte: li leggono il gioco (`src/voice.rs`, per le
# clip e per la chat con la IA) e gli script delle voci (`scripts/gen_*voci*.py`).
#
# Una riga per personaggio, campi separati da «|»:
#   nome | voce base | altezza | velocità | noise_scale | noise_w | genere
# - nome: come nel gioco (sezione di abitanti.txt, «Viandante», «Ladro», «Narratore»…).
# - voce base: file `.onnx` di Piper senza estensione (riccardo per gli uomini, paola o serena per le donne).
# - altezza: semitoni, da −4 a +3. Piper genera più lento di 2^(altezza/12) e l'audio si dichiara a una
#   frequenza più alta (o più bassa) dello stesso fattore: la voce sale (o scende) e la durata torna giusta.
# - velocità: length_scale di Piper (1 normale, più grande = più lenta).
# - noise_scale: quanto varia l'intonazione; noise_w: quanto varia la durata dei suoni.
# - genere: m o f (i congedi e la voce di riserva se quella base non è installata).
#
# Si possono cambiare a mano; poi si rigenerano le clip di quel personaggio:
#   scripts/gen_voci_abitanti.py --force --solo NOME, scripts/gen_voci_prologo.py --force --solo NOME,
#   scripts/gen_tts_voci.py --force --solo viandante|ladro.
# Chi parla e non è nel file si aggiunge con scripts/assign_voci.py (lascia stare le righe già scritte).
"""


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--rifai", action="store_true", help="ricalcola anche i profili già scritti")
    ap.add_argument("--stampa", action="store_true", help="mostra senza scrivere")
    args = ap.parse_args()
    people = villagers() + EXTRA
    kept = {} if args.rifai else {k: v for k, v in read_profiles().items() if k != NARRATOR[0]}
    profiles = assign(people, {k: v for k, v in kept.items() if k in {p[0] for p in people}})
    lines = [HEADER]
    for name, *_ in people:
        n, voice, pitch, length, ns, nw, sex = profiles[name]
        lines.append(f"{n} | {voice} | {pitch:+.1f} | {length:.2f} | {ns:.2f} | {nw:.2f} | {sex}")
    n, voice, pitch, length, ns, nw, sex = read_profiles().get(NARRATOR[0], NARRATOR) if not args.rifai else NARRATOR
    lines.append(f"{n} | {voice} | {pitch:+.1f} | {length:.2f} | {ns:.2f} | {nw:.2f} | {sex}")
    text = "\n".join(lines) + "\n"
    if args.stampa:
        print(text)
    else:
        OUT.write_text(text, encoding="utf-8")
        print(f"{len(people) + 1} profili in {OUT.relative_to(ROOT)}")


if __name__ == "__main__":
    main()
