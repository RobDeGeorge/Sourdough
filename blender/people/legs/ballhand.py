"""A third right hand, closed round a ball of 36 mm (the hop glass, note 156): Hand_Ball_R, as the last shape of wardrobe.glb. The points of
Hand_Bare_R, its ties and colours, only moved. python3 ballhand.py in.glb out.glb; if it is in there already, it is bent anew in its place.
Where the ball lies and how far each finger closes was sought by trying: on the palm, every finger's skin within half a millimetre of it."""
import json, struct, sys, pathlib; import numpy as np
H = pathlib.Path(__file__).resolve().parent; K = pathlib.Path.home() / "mindtide-work/models/kit"; sys.path[:0] = [str(H), str(K / "lib")]
import barehands
src = (H / "loosen.py").read_text(); exec(src[src.index("game = lambda"):src.index("for (k, a, q, _)")])   # near() and normals()
F, OUT = sys.argv[1:3]; d = open(F, "rb").read(); n = struct.unpack("<I", d[12:16])[0]; g = json.loads(d[20:20 + n]); o = 28 + n; body = bytearray(d[o:o + g["buffers"][0]["byteLength"]]); names = [m["name"] for m in g["meshes"]];
def view(i, w):
    a = g["accessors"][i]; v = g["bufferViews"][a["bufferView"]]; t = np.dtype({5126: "<f4", 5123: "<u2", 5125: "<u4"}[a["componentType"]]); return np.ndarray((a["count"], w), t, d, o + v.get("byteOffset", 0) + a.get("byteOffset", 0), (v.get("byteStride", w * t.itemsize), t.itemsize)).astype(float)
def add(x):
    body.extend(b"\0" * (-len(body) % 4)); x = x.astype("<f4"); g["bufferViews"].append(dict(buffer=0, byteLength=x.nbytes, byteOffset=len(body), target=34962)); body.extend(x.tobytes()); g["accessors"].append(dict(bufferView=len(g["bufferViews"]) - 1, componentType=5126, count=len(x), type="VEC3", min=x.min(0).tolist(), max=x.max(0).tolist())); return len(g["accessors"]) - 1
barehands.GRIP = {1: (0.04, 0.36, 0.44), 2: (0.75, 0.632, 0.356), 3: (0.63, 0.504, 0.284), 4: (0.62, 0.496, 0.279), 5: (0.589, 0.496, 0.279)}; barehands.THUMB = (0.45, 0.6, 0.9)
# The ball's middle, where the fingers point and on which side the thumb is, as posed.npy has it: whole.rs knows them too, as the file has them.
BALL, FINGERS, THUMB = (0.3964, 0.0068, 0.7945), (0.3410, 0.1317, -0.9308), (-0.0300, 0.9912, 0.1293)
for (k, a, q, _), (_, b, _, _) in zip(barehands.hands(K / "data", K / "out/posed.npy"), barehands.hands(K / "data", K / "out/posed.npy", grip=True)):
    side = "L" if k < 0 else "R"
    if side == "L": continue
    pr = g["meshes"][names.index("Hand_Bare_" + side)]["primitives"][0]; p = view(pr["attributes"]["POSITION"], 3); T = view(pr["indices"], 1).astype(int).reshape(-1, 3); a, b = game(a), game(b); tri = np.concatenate([q[:, [0, 1, 2]], q[:, [0, 2, 3]]]); new, far = p.copy(), []
    for i, x in enumerate(p): r, s_ = near(x, a[tri]); t = r.argmin(); far.append(r[t] ** .5); new[i] = x + s_[t] @ (b - a)[tri[t]]
    assert max(far) < .006, "not the hands this file was made from"
    if "Hand_Ball_" + side in names:
        at = g["meshes"][names.index("Hand_Ball_" + side)]["primitives"][0]["attributes"]
        for x, key in ((new, "POSITION"), (normals(new, T), "NORMAL")):
            a_ = g["accessors"][at[key]]; v = g["bufferViews"][a_["bufferView"]]; assert v["byteLength"] == x.size * 4 and at[key] != pr["attributes"][key]; f = v.get("byteOffset", 0); body[f:f + x.size * 4] = x.astype("<f4").tobytes(); a_["min"], a_["max"] = x.astype("<f4").min(0).tolist(), x.astype("<f4").max(0).tolist()
        print("Hand_Ball_" + side, "bent anew", new.min(0).round(3), new.max(0).round(3)); continue
    g["meshes"].append(dict(name="Hand_Ball_" + side, primitives=[dict(pr, attributes=dict(pr["attributes"], POSITION=add(new), NORMAL=add(normals(new, T))))])); old = next(i for i, x in enumerate(g["nodes"]) if x["name"] == "Hand_Bare_" + side); g["nodes"].append(dict(g["nodes"][old], name="Hand_Ball_" + side, mesh=len(g["meshes"]) - 1))
    for x in [*g["nodes"], *g["scenes"]]:
        l = x.get("children", x.get("nodes", []))
        if old in l: l.append(len(g["nodes"]) - 1)
    print("Hand_Ball_" + side, "moved up to %.3f m" % np.linalg.norm(new - p, axis=1).max(), new.min(0).round(3), new.max(0).round(3))
for what, v in (("ball", BALL), ("fingers", FINGERS), ("thumb", THUMB)): print(what, game(np.array([v])).round(4).tolist()[0])
r = np.linalg.norm(new - game(np.array([BALL])), axis=1) - .036; print("nearest to the glass %.1f mm, points in it %d" % (r.min() * 1000, (r < -.001).sum()))
g["buffers"][0]["byteLength"] = len(body); js = json.dumps(g, separators=(",", ":")).encode(); js += b" " * (-len(js) % 4); body.extend(b"\0" * (-len(body) % 4))
open(OUT, "wb").write(struct.pack("<4sII", b"glTF", 2, 28 + len(js) + len(body)) + struct.pack("<I4s", len(js), b"JSON") + js + struct.pack("<I4s", len(body), b"BIN\0") + bytes(body))
