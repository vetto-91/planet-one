#!/usr/bin/env python3
"""Aggiunge ad `animations.gltf` la copia speculare di una clip (beta 067: il pugno destro).

Uso: `python3 -I scripts/mirror_clip.py <cartella assets/models/characters> [clip] [nome nuovo]`
(di base `Punch_Jab` → `Punch_Jab_R`). Va lanciato dopo `build_characters.py`, che riscrive il file;
se la clip nuova c'è già, la rifà.

Lo scheletro ha le ossa in coppia (`hand_l`/`hand_r`), ma gli assi locali delle due parti non sono
speculari, quindi non basta scambiare i canali. Per ogni fotogramma si calcolano le rotazioni globali
(dal `root`), si prende di ogni osso la variazione rispetto al riposo del suo gemello, la si riflette
sul piano di mezzo del corpo e la si applica al riposo dell'osso; poi si torna alle rotazioni locali.
Il bacino, che si sposta, ha anche la traslazione riflessa. Solo Python, senza numpy.
"""

import json
import math
import struct
import sys
from pathlib import Path


def qmul(a, b):
    ax, ay, az, aw = a
    bx, by, bz, bw = b
    return (
        aw * bx + ax * bw + ay * bz - az * by,
        aw * by - ax * bz + ay * bw + az * bx,
        aw * bz + ax * by - ay * bx + az * bw,
        aw * bw - ax * bx - ay * by - az * bz,
    )


def qinv(q):
    x, y, z, w = q
    n = x * x + y * y + z * z + w * w
    return (-x / n, -y / n, -z / n, w / n)


def qnorm(q):
    n = math.sqrt(sum(c * c for c in q))
    return tuple(c / n for c in q)


def qrot(q, v):
    x, y, z, _ = qmul(qmul(q, (v[0], v[1], v[2], 0.0)), qinv(q))
    return (x, y, z)


def reflect_q(q, axis):
    """Rotazione `M R M` con `M` la riflessione che cambia segno all'asse `axis`."""
    return tuple(c if i == axis or i == 3 else -c for i, c in enumerate(q))


def reflect_v(v, axis, centre):
    return tuple(2 * centre - c if i == axis else c for i, c in enumerate(v))


def twin(name):
    """Il gemello dall'altra parte del corpo (`hand_l` → `hand_r`); le ossa di mezzo restano sé stesse."""
    for a, b in (("_l", "_r"), ("_r", "_l")):
        if name.endswith(a):
            return name[: -len(a)] + b
    return name


def main():
    folder = Path(sys.argv[1])
    source = sys.argv[2] if len(sys.argv) > 2 else "Punch_Jab"
    target = sys.argv[3] if len(sys.argv) > 3 else "Punch_Jab_R"
    gltf_path = folder / "animations.gltf"
    j = json.loads(gltf_path.read_text())
    bin_path = folder / j["buffers"][0]["uri"]
    blob = bytearray(bin_path.read_bytes())
    j["animations"] = [a for a in j["animations"] if a["name"] != target]

    def read(acc_index):
        acc = j["accessors"][acc_index]
        bv = j["bufferViews"][acc["bufferView"]]
        n = {"SCALAR": 1, "VEC3": 3, "VEC4": 4}[acc["type"]]
        off = bv.get("byteOffset", 0) + acc.get("byteOffset", 0)
        flat = struct.unpack_from(f"<{acc['count'] * n}f", blob, off)
        return [tuple(flat[i * n : (i + 1) * n]) for i in range(acc["count"])]

    def append(values, kind):
        while len(blob) % 4:
            blob.append(0)
        off = len(blob)
        for v in values:
            blob.extend(struct.pack(f"<{len(v)}f", *v))
        j["bufferViews"].append({"buffer": 0, "byteOffset": off, "byteLength": len(blob) - off})
        j["accessors"].append(
            {"bufferView": len(j["bufferViews"]) - 1, "componentType": 5126, "count": len(values), "type": kind}
        )
        return len(j["accessors"]) - 1

    nodes = j["nodes"]
    names = [n.get("name", "") for n in nodes]
    index = {n: i for i, n in enumerate(names)}
    parent = {}
    for i, n in enumerate(nodes):
        for c in n.get("children", []):
            parent[c] = i
    rest_r = [tuple(n.get("rotation", (0, 0, 0, 1))) for n in nodes]
    rest_t = [tuple(n.get("translation", (0, 0, 0))) for n in nodes]

    def order(i):
        chain = []
        while i in parent:
            chain.append(i)
            i = parent[i]
        chain.append(i)
        return chain[::-1]

    def globals_of(rot, tr):
        g_r, g_t = {}, {}
        for i in range(len(nodes)):
            r, t = (0, 0, 0, 1), (0, 0, 0)
            for k in order(i):
                t = tuple(a + b for a, b in zip(t, qrot(r, tr[k])))
                r = qnorm(qmul(r, rot[k]))
            g_r[i], g_t[i] = r, t
        return g_r, g_t

    rest_gr, rest_gt = globals_of(rest_r, rest_t)
    side = [a - b for a, b in zip(rest_gt[index["hand_l"]], rest_gt[index["hand_r"]])]
    axis = max(range(3), key=lambda k: abs(side[k]))
    centre = (rest_gt[index["hand_l"]][axis] + rest_gt[index["hand_r"]][axis]) / 2

    anim = next(a for a in j["animations"] if a["name"] == source)
    inputs = {s["input"] for s in anim["samplers"]}
    assert len(inputs) == 1, "le clip con tempi diversi per osso non sono gestite"
    times = read(next(iter(inputs)))
    curves = {}
    for ch in anim["channels"]:
        curves[(ch["target"]["node"], ch["target"]["path"])] = read(anim["samplers"][ch["sampler"]]["output"])
    bones = [i for i in range(len(nodes)) if i in parent or names[i] == "root"]
    bones = [i for i in bones if "root" in [names[k] for k in order(i)]]

    out_r = {i: [] for i in bones}
    out_t = {i: [] for i in bones if (i, "translation") in curves}
    for f in range(len(times)):
        rot = [curves.get((i, "rotation"), [rest_r[i]] * len(times))[f] for i in range(len(nodes))]
        tr = [curves.get((i, "translation"), [rest_t[i]] * len(times))[f] for i in range(len(nodes))]
        g_r, g_t = globals_of(rot, tr)
        new_gr, new_gt = {}, {}
        for i in range(len(nodes)):
            if i not in bones:
                new_gr[i], new_gt[i] = g_r[i], g_t[i]
                continue
            s = index.get(twin(names[i]), i)
            delta = qmul(g_r[s], qinv(rest_gr[s]))
            new_gr[i] = qnorm(qmul(reflect_q(delta, axis), rest_gr[i]))
            new_gt[i] = reflect_v(g_t[s], axis, centre) if s == i else g_t[i]
        for i in bones:
            p = parent.get(i)
            pr = new_gr[p] if p is not None else (0, 0, 0, 1)
            local = qnorm(qmul(qinv(pr), new_gr[i]))
            if out_r[i] and sum(a * b for a, b in zip(out_r[i][-1], local)) < 0:
                local = tuple(-c for c in local)
            out_r[i].append(local)
            if i in out_t:
                pt = new_gt[p] if p is not None else (0, 0, 0)
                d = tuple(a - b for a, b in zip(new_gt[i], pt))
                out_t[i].append(qrot(qinv(pr), d))

    samplers, channels = [], []
    time_acc = next(iter(inputs))
    for path, data, kind in (("rotation", out_r, "VEC4"), ("translation", out_t, "VEC3")):
        for i, values in data.items():
            if (i, path) not in curves and (index.get(twin(names[i]), i), path) not in curves:
                continue
            samplers.append({"input": time_acc, "output": append(values, kind), "interpolation": "LINEAR"})
            channels.append({"sampler": len(samplers) - 1, "target": {"node": i, "path": path}})
    j["animations"].append({"name": target, "samplers": samplers, "channels": channels})
    j["buffers"][0]["byteLength"] = len(blob)
    bin_path.write_bytes(bytes(blob))
    gltf_path.write_text(json.dumps(j, separators=(",", ":")))
    print(f"{target}: {len(channels)} canali, asse {'XYZ'[axis]}, {len(times)} fotogrammi")


if __name__ == "__main__":
    main()
