"""python3 newstrands.py <islander-who-b.glb> <islander-who-b.json> <fine.npz> <coarse.npz> <r,g,b> <out.glb>: other hair for a finished islander, from tufts5.py.
The fine locks take the place of `Strands`; the coarse ones, for some metres off, come behind everything as `Strands4`. All else in the file stays.
What the old hair left free is a cap: per direction round the head nothing new goes higher than the old did (`bare`: no cap, no limit). Each lock hangs on the bones of the skin at its root."""
import json, struct, sys, numpy as np
src, js, fine, coarse, dye, out = sys.argv[1:7]; bare = "bare" in sys.argv[7:]; DYE = np.array([float(x) for x in dye.split(",")])
raw = open(src, "rb").read(); k = struct.unpack("<I", raw[12:16])[0]; g = json.loads(raw[20:20 + k]); blob = bytearray(raw[28 + k:]); j = json.load(open(js)); shift, size, lift = np.array(j["head"]), j["size"], np.array([0, j["lift"], 0])
T = {5126: "<f4", 5123: "<u2", 5125: "<u4", 5121: "u1"}; WIDE = dict(SCALAR=1, VEC2=2, VEC3=3, VEC4=4)
def at(i): q = g["accessors"][i]; v = g["bufferViews"][q["bufferView"]]; w = WIDE[q["type"]]; return np.frombuffer(blob, T[q["componentType"]], q["count"] * w, v.get("byteOffset", 0) + q.get("byteOffset", 0)).reshape(-1, w).copy()
def put(a, kind, comp, target, **more):
    while len(blob) % 4: blob.append(0)
    g["bufferViews"].append(dict(buffer=0, byteOffset=len(blob), byteLength=a.nbytes, target=target)); blob.extend(a.tobytes()); g["accessors"].append(dict(bufferView=len(g["bufferViews"]) - 1, componentType=comp, count=a.size if kind == "SCALAR" else len(a), type=kind, **more)); return len(g["accessors"]) - 1
prims = g["meshes"][0]["primitives"]; named = {g["materials"][p["material"]]["name"]: p for p in prims}; game = lambda p: (p - shift + lift) * size
skin = named["Skin"]["attributes"]; SP, SJ, SW = at(skin["POSITION"]).astype(float), at(skin["JOINTS_0"]), at(skin["WEIGHTS_0"])
old = named["Strands"]; OP = at(old["attributes"]["POSITION"]).astype(float)[np.unique(at(old["indices"]))]; mid = game(np.array((0, 1.60, .0))); BINS = 48
def turn(p): return ((np.arctan2(p[:, 0] - mid[0], -(p[:, 2] - mid[2])) / (2 * np.pi) + .5) * BINS).astype(int) % BINS
rim = np.array([OP[turn(OP) == b][:, 1].max() if (turn(OP) == b).any() else np.nan for b in range(BINS)]); rim = np.where(np.isnan(rim), np.nanmedian(rim), rim)
def strands(file):
    h = np.load(file); P, F = game(h["P"]), h["F"]; n = len(P); tag = np.arange(n)   # which corners are one lock
    while True:
        t = tag[F].min(1); new = tag.copy(); [np.minimum.at(new, F[:, c], t) for c in range(3)]
        if (new == tag).all(): break
        tag = new
    first = np.unique(tag); near = {}; off = np.zeros(n)
    for r in first: d = ((SP - (P[r] + P[min(r + 1, n - 1)]) / 2) ** 2).sum(1); near[r] = d.argmin(); off[r] = d.min() ** .5
    on = np.array([near[r] for r in tag]); keep = np.ones(len(F), bool) if bare else ~(P[:, 1] > rim[turn(P)] + .001)[F].any(1); F = F[keep]; use, F = np.unique(F, return_inverse=True); F = F.reshape(-1, 3)
    N = h["N"][use]; N = N / np.maximum(np.linalg.norm(N, axis=1, keepdims=True), 1e-9); G = h["G"][use]; G = G - N * (G * N).sum(1, keepdims=True); G = np.c_[G / np.maximum(np.linalg.norm(G, axis=1, keepdims=True), 1e-9), np.ones(len(G))]; C = h["C"][use]; C = np.c_[(C if C.ndim == 2 else C[:, None]) * DYE, np.ones(len(use))]; P = P[use].astype("<f4")
    print(file.split("/")[-1], len(keep), "->", len(F), "triangles; roots off the skin by at most %.1f mm, half of them under %.1f" % (off[tag[use]].max() * 1000, np.median(off[tag[use]]) * 1000))
    a = dict(COLOR_0=put(C.astype("<f4"), "VEC4", 5126, 34962), TANGENT=put(G.astype("<f4"), "VEC4", 5126, 34962), POSITION=put(P, "VEC3", 5126, 34962, min=P.min(0).tolist(), max=P.max(0).tolist()), NORMAL=put(N.astype("<f4"), "VEC3", 5126, 34962), TEXCOORD_0=put(h["U"][use].astype("<f4"), "VEC2", 5126, 34962), JOINTS_0=put(SJ[on[use]].astype("<u2"), "VEC4", 5123, 34962), WEIGHTS_0=put(SW[on[use]].astype("<f4"), "VEC4", 5126, 34962))
    return dict(attributes=a, indices=put(F.astype("<u4").ravel(), "SCALAR", 5125, 34963))
old.update(strands(fine)); far_ = strands(coarse)
if "Strands4" in named: named["Strands4"].update(far_)
else: g["materials"].append(dict(g["materials"][old["material"]], name="Strands4")); prims.append(dict(far_, material=len(g["materials"]) - 1))
# what nobody asks for any more goes out of the file
asked = sorted({i for p in prims for i in [*p["attributes"].values(), p["indices"]]} | {s["inverseBindMatrices"] for s in g.get("skins", []) if "inverseBindMatrices" in s}); views = sorted({g["accessors"][i]["bufferView"] for i in asked} | {i["bufferView"] for i in g.get("images", []) if "bufferView" in i}); clean, place = bytearray(), {}
for v in views:
    b = g["bufferViews"][v]; clean.extend(b"\0" * (-len(clean) % 4)); place[v] = len(clean); o = b.get("byteOffset", 0); clean.extend(blob[o:o + b["byteLength"]]); b["byteOffset"] = place[v]
new_v = {v: i for i, v in enumerate(views)}; new_a = {a: i for i, a in enumerate(asked)}; g["accessors"] = [dict(g["accessors"][a], bufferView=new_v[g["accessors"][a]["bufferView"]]) for a in asked]; g["bufferViews"] = [g["bufferViews"][v] for v in views]
for i in (i for i in g.get("images", []) if "bufferView" in i): i["bufferView"] = new_v[i["bufferView"]]   # pictures of cloth lie in the file too
for p in prims: p["attributes"] = {n: new_a[i] for n, i in p["attributes"].items()}; p["indices"] = new_a[p["indices"]]
for s in (s for s in g.get("skins", []) if "inverseBindMatrices" in s): s["inverseBindMatrices"] = new_a[s["inverseBindMatrices"]]
clean.extend(b"\0" * (-len(clean) % 4)); g["buffers"] = [dict(byteLength=len(clean))]; J = json.dumps(g, separators=(",", ":")).encode(); J += b" " * (-len(J) % 4)
open(out, "wb").write(struct.pack("<III", 0x46546C67, 2, 28 + len(J) + len(clean)) + struct.pack("<II", len(J), 0x4E4F534A) + J + struct.pack("<II", len(clean), 0x004E4942) + bytes(clean)); print(out.split("/")[-1], len(clean) // 1024, "KB")
