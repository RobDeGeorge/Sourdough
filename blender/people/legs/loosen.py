"""The bare hands in wardrobe.glb brought from one state of barehands.py to another without building all the clothes anew:
python3 loosen.py <old barehands.py> <wardrobe.glb> . Points keep their number, order and weights."""
import sys, json, struct, pathlib, importlib.util; import numpy as np
H = pathlib.Path(__file__).resolve().parent; K = pathlib.Path.home() / "mindtide-work/models/kit"; sys.path[:0] = [str(K / "lib")]
def of(p): q = importlib.util.spec_from_file_location("h", p); m = importlib.util.module_from_spec(q); q.loader.exec_module(m); return m.hands(K / "data", K / "out/posed.npy")
old, new = of(sys.argv[1]), of(H / "barehands.py"); F = pathlib.Path(sys.argv[2]); d = bytearray(F.read_bytes()); n = struct.unpack("<I", d[12:16])[0]; g = json.loads(d[20:20 + n]); base = 28 + n
def view(i): a = g["accessors"][i]; v = g["bufferViews"][a["bufferView"]]; return np.ndarray((a["count"], 3), "<f4", d, base + v.get("byteOffset", 0) + a.get("byteOffset", 0), (v.get("byteStride", 12), 4)), a
game = lambda p: np.c_[p[:, 0], p[:, 2], -p[:, 1]]
def near(p, T):
    """Nearest spot on a triangle, as shares of its corners (each triangle against one point)."""
    a, b, c = T[:, 0], T[:, 1], T[:, 2]; e, f, d = b - a, c - a, p - a; ee, ef, ff, de, df = [(x * y).sum(1) for x, y in ((e, e), (e, f), (f, f), (d, e), (d, f))]; m = np.maximum(ee * ff - ef * ef, 1e-18); v, w = (ff * de - ef * df) / m, (ee * df - ef * de) / m
    best = np.full(len(T), 9.); out = np.zeros((len(T), 3))
    def take(v, w, ok): q = a + e * v[:, None] + f * w[:, None]; r = ((q - p) ** 2).sum(1); r = np.where(ok, r, 9.); g = r < best; best[g] = r[g]; out[g] = np.c_[1 - v - w, v, w][g]
    o = np.zeros(len(T)); t = np.ones(len(T), bool); take(v, w, (v >= 0) & (w >= 0) & (v + w <= 1)); take(np.clip(de / np.maximum(ee, 1e-18), 0, 1), o, t); take(o, np.clip(df / np.maximum(ff, 1e-18), 0, 1), t)
    h = c - b; k = np.clip(((p - b) * h).sum(1) / np.maximum((h * h).sum(1), 1e-18), 0, 1); take(1 - k, k, t); return best, out
def normals(P, T):   # points that lie on each other share one
    _, one = np.unique(P.round(6), axis=0, return_inverse=True); one = one.ravel(); m = np.zeros((one.max() + 1, 3)); f = np.cross(P[T[:, 1]] - P[T[:, 0]], P[T[:, 2]] - P[T[:, 0]]); [np.add.at(m, one[T[:, k]], f) for k in range(3)]; m = m[one]; return m / np.maximum(np.linalg.norm(m, axis=1, keepdims=True), 1e-12)
for (k, a, q, _), (_, b, _, _) in zip(old, new):
    node = next(x for x in g["nodes"] if x["name"] == ("Hand_Bare_L" if k < 0 else "Hand_Bare_R")); pr = g["meshes"][node["mesh"]]["primitives"][0]; p, acc = view(pr["attributes"]["POSITION"]); nn, _ = view(pr["attributes"]["NORMAL"]); a, b = game(a), game(b)
    x = g["accessors"][pr["indices"]]; v = g["bufferViews"][x["bufferView"]]; T = np.frombuffer(d, {5121: "u1", 5123: "<u2", 5125: "<u4"}[x["componentType"]], x["count"], base + v.get("byteOffset", 0) + x.get("byteOffset", 0)).reshape(-1, 3).astype(int)
    tri = np.concatenate([q[:, [0, 1, 2]], q[:, [0, 2, 3]]]); go, far = np.zeros_like(p), []; m0 = normals(p, T)
    for i, x in enumerate(p.copy()): r, s_ = near(x, a[tri]); t = r.argmin(); far.append(r[t] ** .5); go[i] = s_[t] @ (b - a)[tri[t]]
    print(node["name"], "farthest from the hand as built %.4f m, moved up to %.3f m" % (max(far), np.linalg.norm(go, axis=1).max())); assert max(far) < .006, "not the hands this file was made from"
    p += go; m = normals(p, T); n_ = nn + (m - m0); nn[:] = n_ / np.maximum(np.linalg.norm(n_, axis=1, keepdims=True), 1e-9); acc["min"], acc["max"] = [float(x) for x in p.min(0)], [float(x) for x in p.max(0)]
s = json.dumps(g, separators=(",", ":")).encode(); assert len(s) <= n + 200; s += b" " * (-len(s) % 4); rest = bytes(d[20 + n:]); out = bytes(d[:8]) + struct.pack("<I", 20 + len(s) + len(rest)) + struct.pack("<I", len(s)) + b"JSON" + s + rest; F.write_bytes(out)
