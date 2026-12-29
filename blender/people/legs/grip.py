"""A second pair of bare hands, closed round a handle, for oars, ladder and stick: Hand_Grip_L and Hand_Grip_R, as the last shapes
of wardrobe.glb. The points of Hand_Bare_*, their ties and colours, only moved. python3 grip.py in.glb out.glb; if they are in there already, they are bent anew in their place"""
import json, struct, sys, pathlib; import numpy as np
H = pathlib.Path(__file__).resolve().parent; K = pathlib.Path.home() / "mindtide-work/models/kit"; sys.path[:0] = [str(H), str(K / "lib")]
import barehands
src = (H / "loosen.py").read_text(); exec(src[src.index("game = lambda"):src.index("for (k, a, q, _)")])   # near() and normals()
F, OUT = sys.argv[1:3]; d = open(F, "rb").read(); n = struct.unpack("<I", d[12:16])[0]; g = json.loads(d[20:20 + n]); o = 28 + n; body = bytearray(d[o:o + g["buffers"][0]["byteLength"]]); names = [m["name"] for m in g["meshes"]];
def view(i, w):
    a = g["accessors"][i]; v = g["bufferViews"][a["bufferView"]]; t = np.dtype({5126: "<f4", 5123: "<u2", 5125: "<u4"}[a["componentType"]]); return np.ndarray((a["count"], w), t, d, o + v.get("byteOffset", 0) + a.get("byteOffset", 0), (v.get("byteStride", w * t.itemsize), t.itemsize)).astype(float)
def add(x):
    body.extend(b"\0" * (-len(body) % 4)); x = x.astype("<f4"); g["bufferViews"].append(dict(buffer=0, byteLength=x.nbytes, byteOffset=len(body), target=34962)); body.extend(x.tobytes()); g["accessors"].append(dict(bufferView=len(g["bufferViews"]) - 1, componentType=5126, count=len(x), type="VEC3", min=x.min(0).tolist(), max=x.max(0).tolist())); return len(g["accessors"]) - 1
for (k, a, q, _), (_, b, _, _) in zip(barehands.hands(K / "data", K / "out/posed.npy"), barehands.hands(K / "data", K / "out/posed.npy", grip=True)):
    side = "L" if k < 0 else "R"; pr = g["meshes"][names.index("Hand_Bare_" + side)]["primitives"][0]; p = view(pr["attributes"]["POSITION"], 3); T = view(pr["indices"], 1).astype(int).reshape(-1, 3); a, b = game(a), game(b); tri = np.concatenate([q[:, [0, 1, 2]], q[:, [0, 2, 3]]]); new, far = p.copy(), []
    for i, x in enumerate(p): r, s_ = near(x, a[tri]); t = r.argmin(); far.append(r[t] ** .5); new[i] = x + s_[t] @ (b - a)[tri[t]]
    assert max(far) < .006, "not the hands this file was made from"
    if "Hand_Grip_" + side in names:
        at = g["meshes"][names.index("Hand_Grip_" + side)]["primitives"][0]["attributes"]
        for x, key in ((new, "POSITION"), (normals(new, T), "NORMAL")):
            a_ = g["accessors"][at[key]]; v = g["bufferViews"][a_["bufferView"]]; assert v["byteLength"] == x.size * 4 and at[key] != pr["attributes"][key]; f = v.get("byteOffset", 0); body[f:f + x.size * 4] = x.astype("<f4").tobytes(); a_["min"], a_["max"] = x.astype("<f4").min(0).tolist(), x.astype("<f4").max(0).tolist()
        print("Hand_Grip_" + side, "bent anew", new.min(0).round(3), new.max(0).round(3)); continue
    g["meshes"].append(dict(name="Hand_Grip_" + side, primitives=[dict(pr, attributes=dict(pr["attributes"], POSITION=add(new), NORMAL=add(normals(new, T))))])); old = next(i for i, x in enumerate(g["nodes"]) if x["name"] == "Hand_Bare_" + side); g["nodes"].append(dict(g["nodes"][old], name="Hand_Grip_" + side, mesh=len(g["meshes"]) - 1))
    for x in [*g["nodes"], *g["scenes"]]:
        l = x.get("children", x.get("nodes", []))
        if old in l: l.append(len(g["nodes"]) - 1)
    print("Hand_Grip_" + side, "moved up to %.3f m" % np.linalg.norm(new - p, axis=1).max(), new.min(0).round(3), new.max(0).round(3))
g["buffers"][0]["byteLength"] = len(body); js = json.dumps(g, separators=(",", ":")).encode(); js += b" " * (-len(js) % 4); body.extend(b"\0" * (-len(body) % 4))
open(OUT, "wb").write(struct.pack("<4sII", b"glTF", 2, 28 + len(js) + len(body)) + struct.pack("<I4s", len(js), b"JSON") + js + struct.pack("<I4s", len(body), b"BIN\0") + bytes(body))
