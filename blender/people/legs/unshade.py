"""The shirt was painted dark where a waistcoat would cover it, so that it looked like one when worn alone. Takes that out of
wardrobe.glb: blender ... --python unshade.py -- <wardrobe.glb> <new file>   (lib/tops.py says it no longer for the next export)"""
import sys, json, struct, pathlib; import numpy as np
F, OUT = map(pathlib.Path, sys.argv[sys.argv.index("--") + 1:][:2]); L = pathlib.Path.home() / "mindtide-work/models/legs"; sys.path[:0] = [str(L), str(L / "lib")]; sys.dont_write_bytecode = True
import tops, sculpt; from land import smooth
keep = {}
def catch(s, name, field, color, material="Paint", faces=None): keep[name] = color; return None
sculpt.Clay.mesh = catch; tops.shirt(); f = keep["Top_Shirt"]; own = dict(zip(f.__code__.co_freevars, (c.cell_contents for c in f.__closure__))); print("HAS", list(own))
d = bytearray(F.read_bytes()); n = struct.unpack("<I", d[12:16])[0]; g = json.loads(d[20:20 + n]); b = 28 + n
def acc(i):
    a = g["accessors"][i]; v = g["bufferViews"][a["bufferView"]]; t = {5126: "<f4", 5123: "<u2", 5121: "u1"}[a["componentType"]]; w = {"VEC3": 3, "VEC4": 4}[a["type"]]; s = np.dtype(t).itemsize; return np.ndarray((a["count"], w), t, d, b + v.get("byteOffset", 0) + a.get("byteOffset", 0), (v.get("byteStride", w * s), s)), {5126: 1, 5123: 65535, 5121: 255}[a["componentType"]]
a = g["meshes"][next(q for q in g["nodes"] if q["name"] == "Top_Shirt")["mesh"]]["primitives"][0]["attributes"]; P, _ = acc(a["POSITION"]); C, one = acc(a["COLOR_0"]); p = np.c_[P[:, 0], -P[:, 2], P[:, 1]].astype(float)
near = np.asarray(tops.near_(own["s"], own["vest"], p)).reshape(-1); by = .45 + .55 * smooth(-.002, .010, near); c = C[:, :3].astype(float) / one / by[:, None]; print("SHIRT", (by < .99).sum(), "of", len(by), "points lightened, brightest", c.max().round(3)); c = np.clip(c, 0, 1) * one
C[:, :3] = np.rint(c) if one > 1 else c; OUT.write_bytes(d)
