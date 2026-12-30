"""The button of TEST 5 and what it stands on, turned like pots: `python3 films/09-test-five/button.py`
writes assets/things/test_button/stand.glb (its foot at 0) and cap.glb (at 0 the ring it sits in, for a film presses it by itself)."""
import json, struct
from pathlib import Path
import numpy as np

PAINTS = {"Test_Tile": ((0.62, 0.64, 0.66), 0.42, None), "Test_Steel": ((0.20, 0.21, 0.23), 0.35, None), "Test_Yellow": ((0.75, 0.42, 0.02), 0.45, None),
          "Test_Seam": ((0.02, 0.022, 0.025), 0.8, None), "Test_Red_Lit": ((0.75, 0.012, 0.008), 0.28, (0.55, 0.012, 0.006))}
ROUND = 48


def turned(rows, angles=(0, 2 * np.pi), n=ROUND):
    """A profile [(radius, height), ...] from below upwards, turned about y; every band has its own normals."""
    P, N, I = [], [], []
    a = np.linspace(*angles, n + 1)
    for (r0, y0), (r1, y1) in zip(rows, rows[1:]):
        out, up = y1 - y0, r0 - r1
        long = np.hypot(out, up) or 1
        b = len(P)
        for t in a:
            for r, y in ((r0, y0), (r1, y1)):
                P.append((r * np.cos(t), y, r * np.sin(t))); N.append((np.cos(t) * out / long, up / long, np.sin(t) * out / long))
        for i in range(n):
            q = b + 2 * i
            I += [q, q + 1, q + 2, q + 2, q + 1, q + 3]
    return P, N, I


def together(parts):
    """Several shapes of one paint as one."""
    P, N, I = [], [], []
    for p, n, i in parts:
        I += [k + len(P) for k in i]; P += p; N += n
    return P, N, I


def write(name, parts):
    # One piece to a paint: of two pieces with the same paint the game shows only one as it should be.
    parts = [(paint, together([p for q, p in parts if q == paint])) for paint in dict.fromkeys(q for q, _ in parts)]
    data, views, access, mats, prims = b"", [], [], [], []

    def put(a, kind, target):
        nonlocal data
        views.append(dict(buffer=0, byteOffset=len(data), byteLength=a.nbytes, target=target))
        x = dict(bufferView=len(views) - 1, componentType=5126 if a.dtype == np.float32 else 5125, count=len(a), type=kind)
        if kind == "VEC3":
            x.update(min=a.min(0).tolist(), max=a.max(0).tolist())
        access.append(x)
        data += a.tobytes()
        return len(access) - 1
    for paint, (P, N, I) in parts:
        colour, rough, glow = PAINTS[paint]
        m = dict(name=paint, pbrMetallicRoughness=dict(baseColorFactor=[*colour, 1], metallicFactor=0.0, roughnessFactor=rough))
        if glow:
            m["emissiveFactor"] = list(glow)
        mats.append(m)
        F = lambda a: np.array(a, np.float32)
        prims.append(dict(material=len(mats) - 1, indices=put(np.array(I, np.uint32), "SCALAR", 34963),
                          attributes=dict(POSITION=put(F(P), "VEC3", 34962), NORMAL=put(F(N), "VEC3", 34962), TEXCOORD_0=put(np.zeros((len(P), 2), np.float32), "VEC2", 34962), COLOR_0=put(np.ones((len(P), 4), np.float32), "VEC4", 34962))))
    head = json.dumps(dict(asset=dict(version="2.0"), scene=0, scenes=[dict(nodes=[0])], nodes=[dict(name=name, mesh=0)], meshes=[dict(name=name, primitives=prims)], materials=mats, accessors=access, bufferViews=views, buffers=[dict(byteLength=len(data))])).encode()
    head += b" " * (-len(head) % 4)
    out = Path(__file__).resolve().parents[2] / f"assets/things/test_button/{name}.glb"
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_bytes(struct.pack("<III", 0x46546C67, 2, 28 + len(head) + len(data)) + struct.pack("<II", len(head), 0x4E4F534A) + head + struct.pack("<II", len(data), 0x004E4942) + data)
    print(out, sum(len(p[1][2]) // 3 for p in parts), "triangles")


stripes = [(paint, together([turned([(0.176, 0.905), (0.190, 0.913), (0.190, 0.957), (0.176, 0.965)], (i * np.pi / 6, (i + 1) * np.pi / 6), 6) for i in range(k, 12, 2)])) for k, paint in enumerate(("Test_Seam", "Test_Yellow"))]
write("stand", [("Test_Steel", turned([(0.20, 0.0), (0.20, 0.035), (0.185, 0.05), (0.095, 0.06)])), ("Test_Tile", turned([(0.085, 0.05), (0.085, 0.80), (0.10, 0.84), (0.176, 0.90)])),
                *stripes, ("Test_Steel", turned([(0.176, 0.965), (0.165, 0.985), (0.142, 0.985), (0.138, 0.96)])), ("Test_Seam", turned([(0.138, 0.962), (0.0, 0.962)]))])
dome = [(0.130, -0.03), (0.130, 0.045)] + [(0.130 * np.cos(a) ** 0.6, 0.045 + 0.045 * np.sin(a)) for a in np.linspace(0.15, np.pi / 2 - 1e-3, 10)] + [(0.0, 0.09)]
write("cap", [("Test_Red_Lit", turned(dome))])
