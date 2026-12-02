#!/usr/bin/env python3
"""Riassume una traccia di Bevy (feature `profiling`, file trace-*.json di Chrome) per la Fase 5.

Legge il file riga per riga (può pesare gigabyte), tiene gli ultimi SECONDI secondi e somma, per
ogni thread, quanto durano i sistemi e le fasi (inizio B, fine E; durata inclusiva, quindi una fase
contiene i suoi sistemi). Stampa i nomi più costosi in millisecondi per secondo di gioco e la
quota del tempo del thread. Uso: scripts/riassumi_trace.py trace-….json [secondi] [quanti]
"""
import json
import re
import sys
from collections import defaultdict

path = sys.argv[1]
window = float(sys.argv[2]) if len(sys.argv) > 2 else 9.0
top = int(sys.argv[3]) if len(sys.argv) > 3 else 25

ev = re.compile(r'"name":"((?:[^"\\]|\\.)*)","ph":"([BEM])","pid":\d+,"tid":(\d+)(?:,"ts":([\d.]+))?')
end_ts = 0.0
# Primo passaggio veloce: il tempo dell'ultimo evento.
with open(path, "rb") as f:
    f.seek(0, 2)
    size = f.tell()
    f.seek(max(0, size - 4_000_000))
    for line in f.read().decode("utf-8", "replace").splitlines():
        m = ev.search(line)
        if m and m.group(4):
            end_ts = max(end_ts, float(m.group(4)))
start_ts = end_ts - window * 1e6

names = {}
stacks = defaultdict(list)
total = defaultdict(float)
calls = defaultdict(int)
busy = defaultdict(float)
with open(path, "r", encoding="utf-8", errors="replace") as f:
    for line in f:
        m = ev.search(line)
        if not m:
            continue
        name, ph, tid, ts = m.group(1), m.group(2), int(m.group(3)), m.group(4)
        if ph == "M":
            if name == "thread_name":
                a = re.search(r'"args":\{"name":"([^"]*)"', line)
                if a:
                    names[tid] = a.group(1)
            continue
        ts = float(ts)
        if ph == "B":
            stacks[tid].append((name, ts))
        elif stacks[tid]:
            open_name, t0 = stacks[tid].pop()
            if ts < start_ts:
                continue
            d = ts - max(t0, start_ts)
            total[(tid, open_name)] += d
            calls[(tid, open_name)] += 1
            if not stacks[tid]:
                busy[tid] += d

def short(n):
    n = n.replace('\\"', '"')
    m = re.search(r'name="([^"]+)"', n)
    if m:
        n = n.split(":")[0] + ": " + m.group(1)
    return n.replace("bevy_", "").replace("planet_one::", "pone::")[:110]

per_s = 1e3 / window / 1e6 * 1e3  # µs nella finestra -> ms al secondo
# Somma su tutti i thread dei sistemi (girano dove capita): quali costano di più in tutto.
sums = defaultdict(float)
ncalls = defaultdict(int)
for (t, n), d in total.items():
    if n.startswith("system:"):
        sums[n] += d
        ncalls[n] += calls[(t, n)]
print("== sistemi, sommati su tutti i thread")
for n in sorted(sums, key=lambda n: -sums[n])[:top * 2]:
    print(f"{sums[n] * per_s / 1e3:8.1f} ms/s  {ncalls[n] / window:7.0f}/s  {short(n)}")

# Il thread principale e quello del render hanno uno span che resta aperto per tutta la sessione:
# si ordinano i thread per la loro voce più pesante, non per il tempo occupato.
heaviest = defaultdict(float)
for (t, n), d in total.items():
    heaviest[t] = max(heaviest[t], d)
for tid in sorted(heaviest, key=lambda t: -heaviest[t]):
    tname = names.get(tid, f"thread {tid}")
    occ = f", occupato {busy[tid] / window / 1e4:.0f}% del tempo" if busy[tid] else ""
    print(f"\n== {tname} (tid {tid}){occ}")
    rows = sorted(((d, n) for (t, n), d in total.items() if t == tid), reverse=True)[:top]
    for d, n in rows:
        print(f"{d * per_s / 1e3:8.1f} ms/s  {calls[(tid, n)] / window:7.0f}/s  {short(n)}")
