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
    text = json.dumps(doc, separators=(",", ":")).encode()
    text += b" " * (-len(text) % 4)
    rest = bytes(data[20 + size:])
    whole = 20 + len(text) + len(rest)
    with open(path, "wb") as f:
        f.write(struct.pack("<4sII", b"glTF", 2, whole) + struct.pack("<I4s", len(text), b"JSON") + text + rest)
