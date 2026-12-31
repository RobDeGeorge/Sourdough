"""The throwing glass (the owner's note 127), plain for now: a dark ball, two brass rings and a cap, and a light that winds inside.
No Blender: `python3 models/hop_glass.py` from the folder of the game writes assets/things/hop-glass.glb."""
import json
import struct

import numpy as np

R = 0.036
PARTS = []


def tube(line, r, name, paint, sides=10, closed=True):
    """A round tube along a line of points; r may differ from point to point."""
    line = np.asarray(line, float)
    n = len(line)
    r = np.broadcast_to(r, n)
    ahead = np.roll(line, -1, 0) - np.roll(line, 1, 0) if closed else np.gradient(line, axis=0)
    ahead /= np.linalg.norm(ahead, axis=1, keepdims=True)
    side = np.cross(ahead, np.where(np.abs(ahead[:, 1:2]) > 0.9, [[1.0, 0, 0]], [[0, 1.0, 0]]))
    side /= np.linalg.norm(side, axis=1, keepdims=True)
    up = np.cross(side, ahead)
    a = np.linspace(0, 2 * np.pi, sides + 1)
    nor = side[:, None] * np.cos(a)[None, :, None] + up[:, None] * np.sin(a)[None, :, None]
    grid(line[:, None] + nor * r[:, None, None], nor, name, paint, closed)


def grid(pos, nor, name, paint, closed=False):
    n, m = pos.shape[:2]
    if closed:
        pos, nor = np.concatenate([pos, pos[:1]]), np.concatenate([nor, nor[:1]])
        n += 1
    i, j = np.meshgrid(np.arange(n - 1), np.arange(m - 1), indexing="ij")
    a = (i * m + j).ravel()
    tri = np.stack([a, a + 1, a + m, a + 1, a + m + 1, a + m], 1).reshape(-1, 3)
    p, q = pos.reshape(-1, 3), nor.reshape(-1, 3)
    # All triangles look the way of their normals.
    f = np.cross(p[tri[:, 1]] - p[tri[:, 0]], p[tri[:, 2]] - p[tri[:, 0]])
    turned = (f * q[tri].mean(1)).sum(1) < 0
    tri[turned] = tri[turned][:, ::-1]
    uv = np.stack(np.meshgrid(np.linspace(0, 1, n), np.linspace(0, 1, m), indexing="ij"), -1).reshape(-1, 2)
    PARTS.append((name, paint, p, q, uv, tri))


t, u = np.meshgrid(np.linspace(0, np.pi, 25), np.linspace(0, 2 * np.pi, 41), indexing="ij")
ball = np.stack([np.sin(t) * np.cos(u), np.cos(t), np.sin(t) * np.sin(u)], -1)
grid(ball * R, ball, "Hop_Glass", "Hop_Ball")
a = np.linspace(0, 2 * np.pi, 48, endpoint=False)
ring = np.stack([np.cos(a), 0 * a, np.sin(a)], 1)
tube(ring * (R + 0.0012), 0.0026, "Hop_Glass", "Hop_Brass")
tube(ring[:, [1, 0, 2]] * (R + 0.0008), 0.0018, "Hop_Glass", "Hop_Brass")
for s in (1, -1):
    k = np.linspace(0, np.pi / 2, 7)
    turn, high = np.meshgrid(np.linspace(0, 2 * np.pi, 21), k, indexing="ij")
    cap = np.stack([np.cos(turn) * np.sin(high), np.cos(high) * s, np.sin(turn) * np.sin(high)], -1)
    grid(cap * [0.010, 0.006, 0.010] + [0, s * (R - 0.001), 0], cap, "Hop_Glass", "Hop_Brass")
# The light lies on the ball like a band that winds from cap to cap, for one cannot look into it yet.
w = np.linspace(0.45, np.pi - 0.45, 60)
wind = np.stack([np.sin(w) * np.cos(w * 3.2), np.cos(w), np.sin(w) * np.sin(w * 3.2)], 1) * (R - 0.0006)
tube(wind, 0.0022 * np.sin((w - 0.45) / (np.pi - 0.9) * np.pi) ** 0.5 + 1e-5, "Hop_Glass_Swirl", "Hop_Glow", 8, False)
tube(wind * [-1, 1, -1], 0.0022 * np.sin((w - 0.45) / (np.pi - 0.9) * np.pi) ** 0.5 + 1e-5, "Hop_Glass_Swirl", "Hop_Glow", 8, False)

PAINTS = {
    "Hop_Ball": dict(pbrMetallicRoughness=dict(baseColorFactor=[0.012, 0.045, 0.13, 1], metallicFactor=0, roughnessFactor=0.08)),
    "Hop_Brass": dict(pbrMetallicRoughness=dict(baseColorFactor=[0.62, 0.40, 0.14, 1], metallicFactor=0.85, roughnessFactor=0.28)),
    "Hop_Glow": dict(pbrMetallicRoughness=dict(baseColorFactor=[0.02, 0.08, 0.10, 1], metallicFactor=0, roughnessFactor=0.5), emissiveFactor=[0.18, 0.75, 1.0]),
}
blob, views, accs, meshes, nodes = b"", [], [], [], []


def keep(x, kind, target):
    global blob
    b = x.tobytes()
    views.append(dict(buffer=0, byteOffset=len(blob), byteLength=len(b), target=target))
    a = dict(bufferView=len(views) - 1, componentType=5126 if x.dtype == np.float32 else 5123, count=len(x) if kind != "SCALAR" else x.size, type=kind)
    if kind == "VEC3":
        a |= dict(min=x.min(0).tolist(), max=x.max(0).tolist())
    accs.append(a)
    blob += b + b"\0" * (-len(b) % 4)
    return len(accs) - 1


for node in dict.fromkeys(p[0] for p in PARTS):
    prims = []
    for paint in PAINTS:
        got = [p for p in PARTS if p[0] == node and p[1] == paint]
        if not got:
            continue
        off = np.cumsum([0] + [len(p[2]) for p in got])
        P, N, U = (np.concatenate([p[i] for p in got]).astype(np.float32) for i in (2, 3, 4))
        T = np.concatenate([p[5] + o for p, o in zip(got, off)]).astype(np.uint16)
        prims.append(dict(attributes=dict(POSITION=keep(P, "VEC3", 34962), NORMAL=keep(N, "VEC3", 34962), TEXCOORD_0=keep(U, "VEC2", 34962), COLOR_0=keep(np.ones((len(P), 4), np.float32), "VEC4", 34962)), indices=keep(T.ravel(), "SCALAR", 34963), material=list(PAINTS).index(paint)))
    meshes.append(dict(name=node, primitives=prims))
    nodes.append(dict(name=node, mesh=len(meshes) - 1))
said = dict(asset=dict(version="2.0", generator="hop_glass.py"), scene=0, scenes=[dict(nodes=list(range(len(nodes))))], nodes=nodes, meshes=meshes, materials=[dict(name=k, doubleSided=False) | v for k, v in PAINTS.items()], accessors=accs, bufferViews=views, buffers=[dict(byteLength=len(blob))])
text = json.dumps(said, separators=(",", ":")).encode()
text += b" " * (-len(text) % 4)
with open("assets/things/hop-glass.glb", "wb") as f:
    f.write(struct.pack("<4sII", b"glTF", 2, 28 + len(text) + len(blob)) + struct.pack("<I4s", len(text), b"JSON") + text + struct.pack("<I4s", len(blob), b"BIN\0") + blob)
print("triangles", sum(len(p[5]) for p in PARTS), "bytes", len(text) + len(blob))
