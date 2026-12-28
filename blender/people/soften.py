#!/usr/bin/env python3
"""Hair and beards for the character page, after split.py: in place, once.   blender/people/soften.py assets/things/people/page
1. A tuft is a few flat blades. Lit each for itself, half of them turn their backs to the lamp and take the cool one that
   shines through the head: blue specks. So they take the light as the skin under them would, and are drawn from both sides.
2. A beard ended on the cheek in the straight edge of the dark sheet under it. The sheet ends earlier now, unevenly, and
   some of the outermost tufts stand further out, shorter the further they go."""
import json, pathlib, struct, sys
import numpy as np

KINDS = {5121: "u1", 5123: "<u2", 5125: "<u4", 5126: "<f4"}
rng = np.random.default_rng(7)

def load(path):
    raw = bytearray(path.read_bytes()); n = struct.unpack("<I", raw[12:16])[0]
    return raw, json.loads(raw[20:20 + n]), 28 + n

def table(raw, j, start, i):
    a = j["accessors"][i]; v = j["bufferViews"][a["bufferView"]]; kind = np.dtype(KINDS[a["componentType"]])
    wide = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4}[a["type"]]
    return np.ndarray((a["count"], wide), kind, raw, start + v.get("byteOffset", 0) + a.get("byteOffset", 0), (v.get("byteStride") or wide * kind.itemsize, kind.itemsize))

def nearest(points, among):
    p, a = points.astype("f4"), among.astype("f4"); own = (a ** 2).sum(1)
    return np.concatenate([(own - 2 * p[k:k + 500] @ a.T).argmin(1) for k in range(0, len(p), 500)])

def pieces(count, tri):
    of = np.arange(count)
    while True:
        was = of.copy(); low = of[tri].min(1)
        for c in range(3): np.minimum.at(of, tri[:, c], low)
        of = of[of]
        if (of == was).all(): return of

def unit(v):
    return v / np.maximum(np.linalg.norm(v, axis=-1, keepdims=True), 1e-9)

def loops(tri, points):
    """The open edges of a sheet as rings of its points; points at the same place count as one."""
    _, same = np.unique(points.round(5), axis=0, return_inverse=True); same = same.ravel(); t = same[tri]
    e = np.sort(np.concatenate([t[:, [0, 1]], t[:, [1, 2]], t[:, [2, 0]]]), axis=1); e, much = np.unique(e, axis=0, return_counts=True); e = e[much == 1]
    ring = pieces(same.max() + 1, np.c_[e, e[:, :1]]); on = np.unique(e)
    return [np.array([np.flatnonzero(same == q)[0] for q in on[ring[on] == r]]) for r in np.unique(ring[on])]

def beard(points, tri, of, skin, skin_normal):
    names, much = np.unique(of, return_counts=True); sheet = of == names[much.argmax()]
    rings = sorted(loops(tri[sheet[tri[:, 0]]], points), key=lambda r: -np.ptp(points[r], 0).sum())
    outer, inner = points[rings[0]], np.concatenate([points[r] for r in rings[1:]]) if rings[1:] else np.zeros((0, 3))
    far = lambda p, ring: np.sqrt(((p[:, None] - ring[None]) ** 2).sum(2)).min(1) if len(ring) else np.full(len(p), 9.0)
    ids = np.flatnonzero(sheet); keep = np.ones(len(points), bool)
    keep[ids] = far(points[ids], outer) > rng.uniform(0.004, 0.012, len(ids))
    tri = tri[keep[tri].all(1)]
    inside = points[ids]; moved = 0; bare = np.zeros(len(points), bool)
    for name in names[names != names[much.argmax()]]:
        own = np.flatnonzero(of == name); p = points[own]; on = skin[nearest(p, skin)]
        root = p[((p - on) ** 2).sum(1).argmin()]
        # None on the lobe of the ear, and none that would get there.
        under = nearest(root[None], skin)[0]
        if abs(root[0]) > 0.068 and skin_normal[under][1] < -0.45 and root[1] > 1.53: bare[own] = True; continue
        d = np.sqrt(((outer - root) ** 2).sum(1)); edge = outer[d.argmin()]
        if d.min() > 0.013 or far(root[None], inner)[0] < 0.012 or rng.random() < 0.40: continue
        near = inside[((inside - edge) ** 2).sum(1) < 0.022 ** 2]; way = unit(edge - near.mean(0)); out = 0.011 * rng.random() ** 1.6
        there = nearest((root + way * out)[None], skin)[0]
        if skin_normal[there] @ skin_normal[under] < 0.75: continue
        to = root + skin[there] - skin[under]
        points[own] = to + (p - root) * (1 - 0.55 * out / 0.011); moved += 1
    return tri[~bare[tri].any(1)], moved, int(bare.sum())

here = pathlib.Path(sys.argv[1])
for who in ("mara", "fisher", "sailor"):
    raw, j, start = load(here / f"{who}.glb"); at = next(m for m in j["meshes"] if "head" in m["name"].lower())["primitives"][0]["attributes"]
    skin, skin_normal = table(raw, j, start, at["POSITION"]).astype(float), table(raw, j, start, at["NORMAL"]).astype(float)
    for path in sorted(here.glob(f"{who}-*.glb")):
        raw, j, start = load(path)
        if j["asset"].get("extras", {}).get("soft"): sys.exit(f"{path.name} has been through here already: begin with split.py")
        p = j["meshes"][0]["primitives"][0]; tri = table(raw, j, start, p["indices"]).reshape(-1, 3).astype(np.int64)
        place, normal = table(raw, j, start, p["attributes"]["POSITION"]), table(raw, j, start, p["attributes"]["NORMAL"])
        points, said = place.astype(float), ""
        if path.stem.endswith(("-short", "-full")):
            tri, moved, bare = beard(points, tri, pieces(len(points), tri), skin, skin_normal); said = f", {moved} tufts further out, {bare} points off the ear"
            place[:] = points
            a = j["accessors"][p["attributes"]["POSITION"]]; a["min"], a["max"] = place.min(0).tolist(), place.max(0).tolist()
        own = unit(normal.astype(float))
        # What hangs far from the skin takes the light by where it is round the head.
        k = nearest(points, skin); off = np.linalg.norm(points - skin[k], axis=1)[:, None]
        round_it = unit((points - [0, 1.60, 0.01]) * [1, 0.45, 1]); out = unit(skin_normal[k] + (round_it - skin_normal[k]) * np.clip(off / 0.04, 0, 1))
        own *= np.where((own * out).sum(1, keepdims=True) < 0, -1, 1)
        normal[:] = unit(0.72 * out + 0.28 * own)
        both = np.concatenate([tri, tri[:, ::-1]]).astype("<u4").tobytes()
        blob, views = bytearray(), []
        for i, data in [(i, table(raw, j, start, i).tobytes()) for i in p["attributes"].values()] + [(p["indices"], both)]:
            j["accessors"][i].update(bufferView=len(views)); j["accessors"][i].pop("byteOffset", 0)
            views.append({"buffer": 0, "byteOffset": len(blob), "byteLength": len(data)}); blob += data + bytes(-len(data) % 4)
        a = j["accessors"][p["indices"]]; a.update(count=len(both) // 4, componentType=5125); a.pop("min", 0); a.pop("max", 0)
        assert len(views) == len(j["accessors"]) and not j.get("images")
        j["bufferViews"] = views; j["buffers"] = [{"byteLength": len(blob)}]; j["asset"]["extras"] = {"soft": True}
        for m in j["materials"]: m.pop("doubleSided", None)
        text = json.dumps(j, separators=(",", ":")).encode(); text += b" " * (-len(text) % 4)
        path.write_bytes(struct.pack("<4sII", b"glTF", 2, 28 + len(text) + len(blob)) + struct.pack("<I4s", len(text), b"JSON") + text + struct.pack("<I4s", len(blob), b"BIN\0") + bytes(blob))
        print(f"{path.name}: {len(tri)} triangles, both sides{said}, {path.stat().st_size // 1000} KB")
