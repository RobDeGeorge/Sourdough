"""The old man's sideburns as short uneven tufts instead of one long lock: python3 sideburns.py <in.glb> <out.glb>
Locks before the ear that come from under the cap in one piece go; on both sides tufts like the beard's grow on the skin from the cap down to where the beard begins, thinner towards the cheek."""
import json, struct, sys, numpy as np
KIND = {5126: "<f4", 5125: "<u4", 5123: "<u2", 5121: "u1", 5120: "i1", 5122: "<i2"}; WIDE = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4, "MAT4": 16}
def load(path):
    d = open(path, "rb").read(); n = struct.unpack("<I", d[12:16])[0]; return json.loads(d[20:20 + n]), d[28 + n:]
def read(g, b, i):
    a = g["accessors"][i]; v = g["bufferViews"][a["bufferView"]]; w = WIDE[a["type"]]; t = np.dtype(KIND[a["componentType"]]); return np.ndarray((a["count"], w), t, b, v.get("byteOffset", 0) + a.get("byteOffset", 0), (v.get("byteStride", w * t.itemsize), t.itemsize)).copy()
def save(path, g, b, new):
    """`new`: accessor -> its new numbers. Views nobody uses any more are left out."""
    for i, x in new.items():
        a = g["accessors"][i]; x = np.ascontiguousarray(x.astype(KIND[a["componentType"]])); a["count"] = len(x); a.pop("byteOffset", None); old = g["bufferViews"][a["bufferView"]]; g["bufferViews"].append({k: v for k, v in dict(buffer=0, byteLength=x.nbytes, target=old.get("target"), data=x.tobytes()).items() if v is not None}); a["bufferView"] = len(g["bufferViews"]) - 1
        if "min" in a: a["min"], a["max"] = x.min(0).tolist(), x.max(0).tolist()
    used = sorted({a["bufferView"] for a in g["accessors"] if "bufferView" in a} | {m["bufferView"] for m in g.get("images", []) if "bufferView" in m}); to = {o: k for k, o in enumerate(used)}; out = bytearray(); views = []
    for o in used:
        v = dict(g["bufferViews"][o]); s = v.pop("data", None) or b[v.get("byteOffset", 0):v.get("byteOffset", 0) + v["byteLength"]]; out += b"\0" * (-len(out) % 4); v["byteOffset"] = len(out); out += s; views.append(v)
    out += b"\0" * (-len(out) % 4); g["bufferViews"] = views; g["buffers"][0]["byteLength"] = len(out)
    for a in [*g["accessors"], *g.get("images", [])]:
        if "bufferView" in a: a["bufferView"] = to[a["bufferView"]]
    j = json.dumps(g, separators=(",", ":")).encode(); j += b" " * (-len(j) % 4); open(path, "wb").write(struct.pack("<III", 0x46546C67, 2, 28 + len(j) + len(out)) + struct.pack("<II", len(j), 0x4E4F534A) + j + struct.pack("<II", len(out), 0x004E4942) + bytes(out))
def pieces(n, F):
    k = np.arange(n)
    while True:
        o = k.copy(); m = k[F].min(1); [np.minimum.at(k, F[:, i], m) for i in range(3)]; k = k[k]
        if (k == o).all(): return k
def grow(S, H, many=64, seed=5):
    """S the skin's, H the hair's attributes with F. Gives H anew."""
    r = np.random.default_rng(seed); P, F = H["POSITION"].astype(float), H["F"]; k = pieces(len(P), F); X = S["POSITION"].astype(float); ear = X[(np.abs(X[:, 0]) > .083) & (X[:, 1] > 1.57) & (X[:, 1] < 1.66)]; front = ear[:, 2].min(); top = 1.634; low = 1.597
    drop = []; beard = []
    for i in np.unique(k):
        p = P[k == i]; m = p.mean(0)
        if abs(m[0]) > .06 and np.ptp(p[:, 1]) > .015 and p[:, 1].max() > 1.630 and p[p[:, 1].argmin(), 2] < front + .006 and m[2] < front + .004: drop.append(i)
        elif len(p) == 6 and abs(m[0]) > .05 and 1.56 < m[1] < 1.60 and m[2] < front: beard.append(i)
    keep = ~np.isin(k, drop); add = {n: [] for n in H if n != "F"}; tri = []; n0 = int(keep.sum()); cheek = X[(np.abs(X[:, 0]) > .045) & (X[:, 1] > low - .03) & (X[:, 1] < top + .01) & (X[:, 2] < front + .012)]; at = np.where((np.abs(X[:, 0]) > .045) & (X[:, 1] > low - .03) & (X[:, 1] < top + .01) & (X[:, 2] < front + .012))[0]
    def on(y, z, side):
        d = np.hypot(cheek[:, 1] - y, cheek[:, 2] - z) + 9 * (cheek[:, 0] * side < 0); q = np.argsort(d)[:6]; w = 1 / (d[q] + 1e-4); return (cheek[q, 0] * w).sum() / w.sum(), at[q[0]]
    for side in (1, -1):
        for _ in range(many):
            y = low + (top - low) * r.random() ** .8; across = r.beta(1.3, 2.0); z = front - .0125 - .0035 * np.clip((top - y) / (top - low), 0, 1) - across * .019; src = r.choice(beard); s = np.where(k == src)[0]; s = s[np.argsort(H["TEXCOORD_0"][s, 1], kind="stable")]; long = r.uniform(.008, .0155) * (1 - .35 * across); wide = r.uniform(.0030, .0060); lean = np.radians(r.normal(8, 13)); down = np.array((-np.cos(lean), np.sin(lean))); cross = np.array((down[1], -down[0])) * side; mine = {}
            for j, v in enumerate(s):
                f = (j // 2) / 2; h = -1 if j % 2 == 0 else 1; c = np.array((y, z)) + down * long * f + cross * wide * h * (1 - .25 * f); x, near = on(*c, side); p = np.array((x + side * (.0004 + .0016 * f ** 1.5), *c)); mine[v] = n0 + len(add["POSITION"])
                for n in add:
                    a = H[n][v].copy()
                    if n == "POSITION": a = p
                    elif n == "NORMAL": a = S["NORMAL"][near]
                    elif n[:6] in ("JOINTS", "WEIGHT"): a = S[n][near]
                    elif n == "COLOR_0": a = a * np.r_[[r.uniform(.8, 1.05)] * (len(a) - 1), 1]
                    add[n].append(a)
            tri += [[mine[a] for a in t] for t in F[np.isin(F[:, 0], s)]]
    num = np.cumsum(keep) - 1; out = {n: np.r_[H[n][keep], np.array(v, float).reshape(-1, H[n].shape[1])] for n, v in add.items()}; out["F"] = np.r_[num[F[keep[F].all(1)]], np.array(tri)]; print("locks gone %d, tufts new %d, points %d -> %d, triangles %d -> %d" % (len(drop), 2 * many, len(P), len(out["POSITION"]), len(F), len(out["F"]))); return out
if __name__ == "__main__":
    g, b = load(sys.argv[1]); part = {g["materials"][p["material"]]["name"]: p for m in g["meshes"] for p in m["primitives"]}; S, H = [{**{n: read(g, b, i) for n, i in part[k]["attributes"].items()}, "F": read(g, b, part[k]["indices"]).astype(int).reshape(-1, 3)} for k in ("Skin", "Strands")]; new = grow(S, H); p = part["Strands"]
    save(sys.argv[2], g, b, {**{i: new[n] for n, i in p["attributes"].items()}, p["indices"]: new["F"].reshape(-1, 1)})
