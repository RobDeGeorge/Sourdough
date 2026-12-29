"""The ponytail as it hangs from under a hat: python3 ponylow.py <who>  makes <who>-lying-ponylow.glb out of <who>-lying-pony.glb.
Only the tail stays, moved down and forward so that it comes from the nape and follows the neck; what lies on the head is under the hat, painted. No Blender."""
import json, pathlib, struct, sys; import numpy as np
W = pathlib.Path(__file__).resolve().parents[3] / "assets/things/people/page"; WHO = sys.argv[1]
def load(name):
    d = bytearray((W / name).read_bytes()); n = struct.unpack("<I", d[12:16])[0]; g = json.loads(d[20:20 + n]); p = g["meshes"][0]["primitives"][0]
    def view(i, wide, kind): a = g["accessors"][i]; v = g["bufferViews"][a["bufferView"]]; t = np.dtype(kind); return np.ndarray((a["count"], wide), t, d, 28 + n + v.get("byteOffset", 0) + a.get("byteOffset", 0), (v.get("byteStride", wide * t.itemsize), t.itemsize))
    return d, n, g, p, view(p["attributes"]["POSITION"], 3, "<f4"), view(p["indices"], 1, {5123: "<u2", 5125: "<u4"}[g["accessors"][p["indices"]]["componentType"]])
d, n, g, p, P, I = load(f"{WHO}-lying-pony.glb"); H = load(f"{WHO}.glb")[4].astype(float); T = I.astype(int).reshape(-1, 3); lab = np.arange(len(P))
while True:
    m = lab[T].min(1); new = lab.copy(); [np.minimum.at(new, T[:, i], m) for i in range(3)]; new = new[new]
    if (new == lab).all(): break
    lab = new
back = lambda lo, hi: H[(H[:, 1] > lo) & (H[:, 1] < hi) & (np.abs(H[:, 0]) < .02), 2].max()   # +z is behind
skin = np.array([back(y - .008, y + .008) for y in np.arange(1.50, 1.70, .01)]); off = P[:, 2] - np.interp(P[:, 1], np.arange(1.50, 1.70, .01), skin)
tail = np.zeros(len(P), bool); tail[np.unique(lab[(P[:, 1] < 1.60) & (off > .012) & (np.abs(P[:, 0]) < .05)])] = True; keep = T[tail[lab[T[:, 0]]]]; mine = np.unique(keep)
top = P[mine, 1].max(); at = P[mine][P[mine, 1] > top - .02].mean(0); low = 1.608; to = np.array((0, low, back(low - .01, low + .01) + .004)); print(WHO, "tail", len(keep), "of", len(T), "triangles; from", at.round(3), "to", to.round(3))
P[mine] += (to - np.array((at[0], top, at[2]))).astype("f4"); 
TIE = 1.572   # above it the root lies in the hair of the head, below it the tail hangs free
# The neck goes in under the skull: the tail follows it down, and only then falls out over the collar, where it hung before.
at_y = np.arange(1.38, 1.63, .01); inner = np.array([P[mine][np.abs(P[mine, 1] - y) < .01][:, 2].min() if (np.abs(P[mine, 1] - y) < .01).any() else np.nan for y in at_y]); ok = ~np.isnan(inner); inner = np.interp(at_y, at_y[ok], inner[ok]).astype(float)
lies = np.array([back(y - .008, y + .008) if y > 1.47 else 0 for y in at_y]) + np.interp(at_y, (1.50, 1.535, 1.555, TIE, 1.59, 1.61), (.014, .004, -.001, -.009, -.020, -.030)); out_ = np.clip((1.53 - at_y) / .07, 0, 1); out_ = out_ * out_ * (3 - 2 * out_)
go = (lies - inner) * (1 - out_); go = np.convolve(np.pad(go, 2, mode="edge"), np.ones(5) / 5, "valid"); P[mine, 2] += np.interp(P[mine, 1], at_y, go).astype("f4"); print("  moved in by up to %.0f mm" % (-go.min() * 1000))

# Drawn together where it is tied, and a cord round it, made of points that nobody needs any more: those of the hair on the head.
near_ = P[mine][np.abs(P[mine, 1] - TIE) < .004].astype(float); mid = near_.mean(0); pinch = 1 - .30 * np.exp(-((P[mine, 1] - TIE) / .007) ** 2)
for i in (0, 2): c = mid[i] if i == 0 else mid[2] + (P[mine, 1] - TIE) * .15; P[mine, i] = (c + (P[mine, i] - c) * pinch).astype("f4")
near_ = P[mine][np.abs(P[mine, 1] - TIE) < .004].astype(float); mid = near_.mean(0); wide = np.percentile(np.abs(near_[:, 0] - mid[0]), 97), np.percentile(np.abs(near_[:, 2] - mid[2]), 97); print("  tied at", mid.round(3), "half", np.round(wide, 4))
AROUND, TUBE = 28, 8; spare = np.setdiff1d(np.arange(len(P)), mine)[:3 * AROUND * TUBE]; cord = []
def view(name, w, t): a = g["accessors"][p["attributes"][name]]; v = g["bufferViews"][a["bufferView"]]; t = np.dtype(t); return np.ndarray((a["count"], w), t, d, 28 + n + v.get("byteOffset", 0) + a.get("byteOffset", 0), (v.get("byteStride", w * t.itemsize), t.itemsize))
N, UV, C = view("NORMAL", 3, "<f4"), view("TEXCOORD_0", 2, "<f4"), view("COLOR_0", 4, "<u2"); one = mine[np.argmin(np.linalg.norm(P[mine] - mid, axis=1))]; dark = (np.median(C[mine].astype(float), axis=0) * (.30, .30, .30, 1)).astype("<u2")
for turn in range(3):   # three turns of it, one above the other, a little askew
    ids = spare[turn * AROUND * TUBE:(turn + 1) * AROUND * TUBE].reshape(AROUND, TUBE)
    for i in range(AROUND):
        a = 2 * np.pi * i / AROUND; out = np.array((np.cos(a), 0, np.sin(a)))
        for j in range(TUBE):
            b = 2 * np.pi * j / TUBE; way = out * np.cos(b) + np.array((0, np.sin(b), 0)); k = ids[i, j]
            P[k] = mid + out * ((wide[0] * 1.10 + .0008, 0, wide[1] * 1.10 + .0008)) + way * .0021 + np.array((0, (turn - 1) * .0034 - .10 * wide[1] * np.sin(a) + .0006 * np.sin(a * 2 + turn), 0)); N[k] = way; UV[k] = UV[one]; C[k] = dark
            q = ids[i, j], ids[(i + 1) % AROUND, j], ids[(i + 1) % AROUND, (j + 1) % TUBE], ids[i, (j + 1) % TUBE]; cord += [(q[0], q[2], q[1]), (q[0], q[3], q[2])]
keep = np.concatenate([keep, np.array(cord)])
I[:len(keep) * 3, 0] = keep.ravel(); g["accessors"][p["indices"]]["count"] = len(keep) * 3; a = g["accessors"][p["attributes"]["POSITION"]]; a["min"], a["max"] = P.min(0).tolist(), P.max(0).tolist()
js = json.dumps(g, separators=(",", ":")).encode(); js += b" " * (-len(js) % 4); out = d[:12] + struct.pack("<I4s", len(js), b"JSON") + js + d[20 + n:]; out[8:12] = struct.pack("<I", len(out)); (W / f"{WHO}-lying-ponylow.glb").write_bytes(out)
