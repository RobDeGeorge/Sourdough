"""Make a .glb squeeze well. Blender writes numbers finer than anybody can see,
and the noise in their last digits is what fills the download. Same file, same
layout: only the digits past a fraction of a millimetre go."""

import json
import struct

import numpy as np

# Steps per metre (or per unit). Things you can hold keep a quarter of a
# millimetre; land and forests, wider than BROAD metres, keep one.
FINE = {"POSITION": 4096, "NORMAL": 256, "TANGENT": 512, "TEXCOORD_0": 8192, "TEXCOORD_1": 8192}
COARSE = {"POSITION": 1024, "NORMAL": 128, "TANGENT": 512, "TEXCOORD_0": 1024, "TEXCOORD_1": 1024}
BROAD = 30
# Forests nobody can walk to.
FAR = {"POSITION": 256, "NORMAL": 48, "TEXCOORD_0": 256}
WIDE = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4}


def slim(path):
    data = bytearray(open(path, "rb").read())
    size, = struct.unpack_from("<I", data, 12)
    doc = json.loads(data[20:20 + size])
    body = 20 + size + 8
    done = set()
    for mesh in doc.get("meshes", []):
        for part in mesh["primitives"]:
            box = doc["accessors"][part["attributes"]["POSITION"]]
            wide = max(b - a for a, b in zip(box["min"], box["max"])) > BROAD
            steps = FAR if mesh.get("name", "").startswith("Woods_Far") else COARSE if wide else FINE
            for what, index in part["attributes"].items():
                a = doc["accessors"][index]
                if index in done or "bufferView" not in a:
                    continue
                done.add(index)
                view = doc["bufferViews"][a["bufferView"]]
                if view.get("byteStride"):
                    continue
                at = body + view.get("byteOffset", 0) + a.get("byteOffset", 0)
                count = a["count"] * WIDE[a["type"]]
                if a["componentType"] == 5126 and what in steps:
                    v = np.frombuffer(data, "<f4", count, at)
                    v = (np.round(v.astype(np.float64) * steps[what]) / steps[what] + 0.0).astype("<f4")
                    if "min" in a:
                        rows = v.reshape(a["count"], -1)
                        a["min"], a["max"] = rows.min(0).tolist(), rows.max(0).tolist()
                elif a["componentType"] == 5123 and what.startswith("COLOR"):
                    v = np.frombuffer(data, "<u2", count, at).astype(np.int64)
                    # Twelve bits, with nothing and everything still exact.
                    v = (np.round(v / 65535 * 4095) * 65535 / 4095).round().astype("<u2")
                else:
                    continue
                data[at:at + v.nbytes] = v.tobytes()
    inside_out(doc, data, body)
    text = json.dumps(doc, separators=(",", ":")).encode()
    text += b" " * (-len(text) % 4)
    rest = bytes(data[20 + size:])
    whole = 20 + len(text) + len(rest)
    with open(path, "wb") as f:
        f.write(struct.pack("<4sII", b"glTF", 2, whole) + struct.pack("<I4s", len(text), b"JSON") + text + rest)


def inside_out(doc, data, body):
    """Say loudly which closed parts have their faces turned inwards. The game draws a face from its front only,
    Blender from both sides, so such a thing looks right there and is missing in the game (the steak, 28 December 2026)."""
    kinds, found, dark = {5121: "u1", 5123: "<u2", 5125: "<u4"}, [], []

    def start(a):
        return body + doc["bufferViews"][a["bufferView"]].get("byteOffset", 0) + a.get("byteOffset", 0)

    for mesh in doc.get("meshes", []):
        for part in mesh["primitives"]:
            stuff = doc["materials"][part["material"]] if "material" in part else {}
            at, order = doc["accessors"][part["attributes"]["POSITION"]], doc["accessors"][part["indices"]] if "indices" in part else None
            if not order or part.get("mode", 4) != 4 or "bufferView" not in at or "bufferView" not in order:
                continue
            if order["count"] > 1500000 or any(doc["bufferViews"][a["bufferView"]].get("byteStride") for a in (at, order)):
                continue
            p = np.frombuffer(data, "<f4", at["count"] * 3, start(at)).reshape(-1, 3).astype(float)
            t = np.frombuffer(data, kinds[order["componentType"]], order["count"], start(order)).astype(np.int64).reshape(-1, 3)
            _, same = np.unique(np.round(p, 5), axis=0, return_inverse=True)
            w = same.ravel()[t]
            # Which faces hang together: every point takes the lowest number it can reach.
            own = np.arange(w.max() + 1)
            while True:
                low, new = own[w].min(1), own.copy()
                for k in range(3):
                    np.minimum.at(new, w[:, k], low)
                new = new[new]
                if (new == own).all():
                    break
                own = new
            _, piece = np.unique(own[w[:, 0]], return_inverse=True)
            piece = piece.ravel()
            many = piece.max() + 1
            edges = np.sort(np.concatenate([w[:, [0, 1]], w[:, [1, 2]], w[:, [2, 0]]]), 1)
            _, back, times = np.unique(edges, axis=0, return_inverse=True, return_counts=True)
            shut = np.bincount(np.tile(piece, 3), times[back.ravel()] == 2, many) / np.bincount(np.tile(piece, 3), minlength=many)
            q = p[t]
            count = np.bincount(piece, minlength=many)
            mid = np.stack([np.bincount(piece, q[:, :, k].mean(1), many) / count for k in range(3)], -1)
            q = q - mid[piece][:, None]
            room = np.bincount(piece, (q[:, 0] * np.cross(q[:, 1], q[:, 2])).sum(1) / 6, many)
            wrong = (room < -1e-9) & (shut > (0.999 if stuff.get("doubleSided") else 0.95))
            if wrong.any():
                (dark if stuff.get("doubleSided") else found).append(f"{mesh.get('name', '?')} ({stuff.get('name', 'no material')}): {wrong.sum()} of {many}")
    if found:
        print("!!! INSIDE OUT, the game will not draw these from outside: " + "; ".join(found))
    if dark:
        print("!!! INSIDE OUT but drawn from both sides, so lit from the wrong side, dark: " + "; ".join(dark))
