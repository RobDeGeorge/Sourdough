#!/usr/bin/env python3
"""The shirt was painted under the vest: without it the vest's shape stood on it, dark. This takes that shadow out of the
shirt's colours and leaves its folds. Twice does no harm.   blender/people/shirt.py assets/things/people/page/tops.glb"""
import json, struct, sys
import numpy as np

path = sys.argv[1]
raw = bytearray(open(path, "rb").read()); n = struct.unpack("<I", raw[12:16])[0]; j = json.loads(raw[20:20 + n])
ours = next(m for m in j["meshes"] if m["name"] == "Top_Shirt")["primitives"][0]["attributes"]

def table(i, kind):
    a = j["accessors"][i]; v = j["bufferViews"][a["bufferView"]]; wide = {"VEC3": 3, "VEC4": 4}[a["type"]]; size = np.dtype(kind).itemsize
    at = 28 + n + v.get("byteOffset", 0) + a.get("byteOffset", 0)
    return np.ndarray((a["count"], wide), kind, raw, at, (v.get("byteStride") or wide * size, size))

at, color = table(ours["POSITION"], "<f4").astype(float), table(ours["COLOR_0"], "<u2")
rgb = np.maximum(color[:, :3].astype(float), 1.0); light = np.log(rgb.mean(1))
bright = np.median(rgb[light > np.log(22000)], 0)
# What it is like round about, counting only what is about as light: so the vest's edge is not smeared.
round_about = np.empty_like(rgb)
for k in range(0, len(at), 400):
    far = ((at[k:k + 400, None] - at[None]) ** 2).sum(2)
    much = np.exp(-far / (2 * 0.012 ** 2) - (light[k:k + 400, None] - light[None]) ** 2 / (2 * 0.16 ** 2))
    round_about[k:k + 400] = np.exp(much @ np.log(rgb) / much.sum(1)[:, None])
dark = np.clip((23500 - round_about.mean(1)) / 3500, 0, 1)[:, None]
rgb *= 1 + dark * (np.clip(bright / round_about, 1, 3.2) - 1)
color[:, :3] = np.clip(rgb, 0, 65535)
open(path, "wb").write(raw); print(f"{int((dark > 0).sum())} of {len(at)} points lighter")
