#!/usr/bin/env python3
"""Pagina d'ascolto delle voci: la stessa frase detta da ogni personaggio dei profili (ADR 0068).

Scrive `docs/voci/ascolto/<nome>.ogg` e `docs/voci/ascolto/index.html` (si apre nel browser, nessuna
rete). Serve per sentire i profili di `assets/audio/voci/profili.txt` prima di rigenerare le clip del
gioco. La cartella non va in git.

Uso: scripts/ascolto_voci.py [--frase "…"] [--solo NOME] [--piper PERCORSO]
"""
import argparse
import html
import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from gen_tts_voci import convert_to_ogg, find_piper, load_profiles, slug, synthesize  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "docs/voci/ascolto"
SENTENCE = "Buongiorno, viaggiatore. Il mare stamattina è calmo, ma verso sera la nebbia salirà fino al faro."


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--frase", default=SENTENCE)
    ap.add_argument("--solo", help="rifà solo questo personaggio")
    ap.add_argument("--piper")
    args = ap.parse_args()
    piper = find_piper(args.piper)
    profiles = load_profiles()
    OUT.mkdir(parents=True, exist_ok=True)
    for key, prof in profiles.items():
        if args.solo and key != slug(args.solo):
            continue
        with tempfile.TemporaryDirectory() as tmp:
            wav = Path(tmp) / "clip.wav"
            synthesize(piper, prof, args.frase, wav)
            convert_to_ogg(wav, OUT / f"{key}.ogg")
        print(f"  {prof.name}")
    rows = []
    for key, p in sorted(profiles.items(), key=lambda kv: (kv[1].voice, kv[1].pitch, kv[1].length)):
        rows.append(
            f"<tr><td>{html.escape(p.name)}</td><td>{p.voice.removeprefix('it_IT-')}</td>"
            f"<td>{p.pitch:+.1f}</td><td>{p.length:.2f}</td><td>{p.noise_scale:.2f}</td>"
            f"<td>{p.noise_w:.2f}</td><td>{'f' if p.female else 'm'}</td>"
            f'<td><audio controls preload="none" src="{key}.ogg"></audio></td></tr>'
        )
    page = f"""<!doctype html>
<html lang="it"><head><meta charset="utf-8"><title>Voci dei personaggi</title>
<style>
body{{font:15px/1.4 system-ui,sans-serif;margin:2rem;max-width:60rem}}
table{{border-collapse:collapse;width:100%}}td,th{{padding:.3rem .5rem;border-bottom:1px solid #ccc;text-align:left}}
th{{position:sticky;top:0;background:#fff}}audio{{height:2rem}}
</style></head><body>
<h1>Voci dei personaggi</h1>
<p>La frase: «{html.escape(args.frase)}». Ordinate per voce base e altezza: le vicine nella tabella
sono le più simili. I valori si cambiano in <code>assets/audio/voci/profili.txt</code>; poi
<code>scripts/ascolto_voci.py --solo NOME</code> rifà la clip di un personaggio.</p>
<table><tr><th>Personaggio</th><th>Voce base</th><th>Altezza</th><th>Velocità</th><th>noise_scale</th>
<th>noise_w</th><th>Genere</th><th>Ascolta</th></tr>
{chr(10).join(rows)}
</table></body></html>
"""
    (OUT / "index.html").write_text(page, encoding="utf-8")
    print(f"{len(profiles)} voci: {(OUT / 'index.html').relative_to(ROOT)}")


if __name__ == "__main__":
    main()
