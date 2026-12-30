"""The white room of TEST 3, made of boxes: `python3 films/06-test-three/room.py` writes assets/things/test_room/test_room.glb.
Six metres wide (x -3 to 3), four deep (z -4 to 0), 3.4 high, open to the camera at z = 0. Floor and ceiling are thick:
whoever falls through them is hidden there."""
import json, struct, sys
from pathlib import Path
import numpy as np

H = 3.4
NARROW = "narrow" in sys.argv[1:]        # assets/things/test_cell/test_cell.glb instead, for the phone
PAINTS = {  # base colour (linear), roughness, glow
    "Test_Tile": ((0.62, 0.64, 0.66), 0.42, None), "Test_Floor": ((0.34, 0.36, 0.385), 0.38, None), "Test_Seam": ((0.02, 0.022, 0.025), 0.8, None),
    "Test_Light": ((1, 1, 1), 0.5, (3.2, 3.4, 3.6)), "Test_Steel": ((0.20, 0.21, 0.23), 0.35, None), "Test_Red": ((0.5, 0.02, 0.015), 0.4, None), "Test_Pane": ((0.012, 0.02, 0.026), 0.08, None)}
shapes = {k: [[], [], []] for k in PAINTS}


def box(paint, lo, hi, r=0.0):
    """A box with its edges cut off by r, every face with its own normals."""
    P, N, I = shapes[paint]
    lo, hi = np.array(lo, float), np.array(hi, float)
    c, h = (lo + hi) / 2, (hi - lo) / 2
    r = min(r, *(h * 0.9)) if r else 0

    def face(ps, n):
        ps = [np.array(p) for p in ps]
        n = np.array(n, float) / np.linalg.norm(n)
        if np.dot(np.cross(ps[1] - ps[0], ps[2] - ps[0]), n) < 0:
            ps = ps[::-1]
        b = len(P)
        P.extend(c + p for p in ps); N.extend([n] * len(ps))
        for i in range(1, len(ps) - 1):
            I.extend((b, b + i, b + i + 1))
    for a in range(3):
        u, v = (a + 1) % 3, (a + 2) % 3
        for s in (-1, 1):
            q = []
            for i, j in ((-1, -1), (1, -1), (1, 1), (-1, 1)):
                p = np.zeros(3); p[a] = s * h[a]; p[u] = i * (h[u] - r); p[v] = j * (h[v] - r); q.append(p)
            n = np.zeros(3); n[a] = s
            face(q, n)
            if r:
                for s2 in (-1, 1):      # the edge between this side and the next
                    q = []
                    for (da, du) in ((h[a], h[u] - r), (h[a] - r, h[u])):
                        for j in (-1, 1):
                            p = np.zeros(3); p[a] = s * da; p[u] = s2 * du; p[v] = j * (h[v] - r); q.append(p)
                    n = np.zeros(3); n[a] = s; n[u] = s2
                    face([q[0], q[1], q[3], q[2]], n)


def tiles(paint, a, at, us, vs, out, size=(1.0, 1.0), skip=()):
    """Tiles on a wall across axis a, whose face stands at `at` and looks to `out` (+1, -1)."""
    u, v = [i for i in range(3) if i != a]
    nu, nv = round((us[1] - us[0]) / size[0]), round((vs[1] - vs[0]) / size[1])
    for i in range(nu):
        for j in range(nv):
            if (i, j) in skip:
                continue
            lo, hi = [0] * 3, [0] * 3
            lo[a], hi[a] = sorted((at, at - out * 0.05))
            lo[u], hi[u] = us[0] + (us[1] - us[0]) * i / nu + 0.007, us[0] + (us[1] - us[0]) * (i + 1) / nu - 0.007
            lo[v], hi[v] = vs[0] + (vs[1] - vs[0]) * j / nv + 0.007, vs[0] + (vs[1] - vs[0]) * (j + 1) / nv - 0.007
            box(paint, lo, hi, 0.012)


if NARROW:
    # Three tiles wide for an upright picture (x -1.8 to 1.8); as high and as deep as the other.
    X = 1.8
    box("Test_Seam", (-X - 1.2, -2.6, -4.6), (X + 1.2, -0.03, 0.0)); box("Test_Seam", (-X - 1.2, H + 0.03, -4.6), (X + 1.2, H + 2.9, 0.0))
    box("Test_Steel", (-X - 1.2, -2.6, 0.0), (X + 1.2, 0.0, 0.10), 0.02); box("Test_Steel", (-X - 1.2, H, 0.0), (X + 1.2, H + 2.9, 0.10), 0.02)
    t = (1.2, 1.0)
    tiles("Test_Floor", 1, 0.0, (-X, X), (-4, 0), 1, size=t)
    lights = {(0, 1), (0, 2), (2, 1), (2, 2)}
    tiles("Test_Tile", 1, H, (-X, X), (-4, 0), -1, size=t, skip=lights)
    for i, j in lights:
        a = -X + 1.2 * i
        box("Test_Light", (a + 0.12, H - 0.004, -4 + j + (0.09 if j == 1 else 0.0)), (a + 1.08, H + 0.02, -4 + j + (1.0 if j == 1 else 0.91)))
        box("Test_Steel", (a + 0.02, H + 0.005, -4 + j), (a + 1.18, H + 0.04, -4 + j + 1))
    for q in (-1, 1):
        box("Test_Seam", (min(q * (X + 0.03), q * (X + 1.2)), -0.1, -4.6), (max(q * (X + 0.03), q * (X + 1.2)), H + 0.1, 0.0))
        box("Test_Steel", (min(q * X, q * (X + 1.2)), 0, 0.0), (max(q * X, q * (X + 1.2)), H, 0.10), 0.02)
        tiles("Test_Tile", 0, q * X, (0, H), (-4, 0), -q, size=(H / 3, 1.0))
        box("Test_Steel", (min(q * X, q * (X - 0.04)), 0, -4), (max(q * X, q * (X - 0.04)), 0.09, 0), 0.01)
    box("Test_Seam", (-X - 1.2, -0.1, -4.6), (X + 1.2, H + 0.1, -4.03))
    tiles("Test_Tile", 2, -4.0, (-X, X), (0, H), 1, size=(1.2, H / 3), skip={(2, 1)})
    box("Test_Steel", (0.62, H / 3 + 0.02, -4.05), (1.78, 2 * H / 3 - 0.02, -3.97), 0.02)
    box("Test_Pane", (0.71, H / 3 + 0.11, -4.0), (1.69, 2 * H / 3 - 0.11, -3.955))
    box("Test_Steel", (1.06, 2.42, -4.0), (1.34, 2.56, -3.93), 0.015); box("Test_Red", (1.10, 2.44, -3.96), (1.30, 2.54, -3.90), 0.02)
    box("Test_Steel", (-X, 0, -4), (X, 0.09, -3.96), 0.01)
else:
    # floor and ceiling, thick
    box("Test_Seam", (-3.6, -2.6, -4.6), (3.6, -0.03, 0.0))
    box("Test_Seam", (-3.6, H + 0.03, -4.6), (3.6, H + 2.9, 0.0))
    box("Test_Steel", (-3.62, -2.6, 0.0), (3.62, 0.0, 0.10), 0.02)
    box("Test_Steel", (-3.62, H, 0.0), (3.62, H + 2.9, 0.10), 0.02)
    tiles("Test_Floor", 1, 0.0, (-3, 3), (-4, 0), 1)
    lights = {(1, 1), (1, 2), (4, 1), (4, 2)}
    tiles("Test_Tile", 1, H, (-3, 3), (-4, 0), -1, skip=lights)
    for i, j in lights:
        box("Test_Light", (-3 + i + 0.09, H - 0.004, -4 + j + (0.09 if j == 1 else 0.0)), (-3 + i + 0.91, H + 0.02, -4 + j + (1.0 if j == 1 else 0.91)))
        box("Test_Steel", (-3 + i + 0.02, H + 0.005, -4 + j), (-3 + i + 0.98, H + 0.04, -4 + j + 1))
    # walls
    box("Test_Seam", (-3.6, -0.1, -4.6), (-3.03, H + 0.1, 0.0)); box("Test_Seam", (3.03, -0.1, -4.6), (3.6, H + 0.1, 0.0)); box("Test_Seam", (-3.6, -0.1, -4.6), (3.6, H + 0.1, -4.03))
    box("Test_Steel", (-3.62, 0, 0.0), (-3.0, H, 0.10), 0.02); box("Test_Steel", (3.0, 0, 0.0), (3.62, H, 0.10), 0.02)
    s = (1.0, H / 3)
    tiles("Test_Tile", 0, -3.0, (0, H), (-4, 0), 1, size=(H / 3, 1.0)); tiles("Test_Tile", 0, 3.0, (0, H), (-4, 0), -1, size=(H / 3, 1.0))
    tiles("Test_Tile", 2, -4.0, (-3, 3), (0, H), 1, size=s, skip={(4, 1), (5, 1)})
    # a window through which somebody may be watching
    box("Test_Steel", (1.02, H / 3 + 0.02, -4.05), (2.98, 2 * H / 3 - 0.02, -3.97), 0.02)
    box("Test_Pane", (1.12, H / 3 + 0.12, -4.0), (2.88, 2 * H / 3 - 0.12, -3.955))
    # a red lamp over it
    box("Test_Steel", (1.86, 2.42, -4.0), (2.14, 2.56, -3.93), 0.015); box("Test_Red", (1.90, 2.44, -3.96), (2.10, 2.54, -3.90), 0.02)
    # a skirting along the walls
    for lo, hi in (((-3, 0, -4), (3, 0.09, -3.96)), ((-3, 0, -4), (-2.96, 0.09, 0)), ((2.96, 0, -4), (3, 0.09, 0))):
        box("Test_Steel", lo, hi, 0.01)

data, views, access, mats, prims = b"", [], [], [], []


def put(a, kind, target):
    global data
    a = np.asarray(a)
    data += b"\0" * (-len(data) % 4)
    views.append(dict(buffer=0, byteOffset=len(data), byteLength=a.nbytes, target=target))
    x = dict(bufferView=len(views) - 1, componentType=5126 if a.dtype == np.float32 else 5125, count=len(a), type=kind)
    if kind == "VEC3":
        x.update(min=a.min(0).tolist(), max=a.max(0).tolist())
    access.append(x)
    data += a.tobytes()
    return len(access) - 1


for name, (colour, rough, glow) in PAINTS.items():
    P, N, I = shapes[name]
    m = dict(name=name, pbrMetallicRoughness=dict(baseColorFactor=[*colour, 1], metallicFactor=0.0, roughnessFactor=rough))
    if glow:
        top = max(glow)
        m.update(emissiveFactor=[g / top for g in glow], extensions=dict(KHR_materials_emissive_strength=dict(emissiveStrength=top)))
    mats.append(m)
    uv = np.zeros((len(P), 2), np.float32)
    white = np.ones((len(P), 4), np.float32)
    prims.append(dict(material=len(mats) - 1, indices=put(np.array(I, np.uint32), "SCALAR", 34963),
                      attributes=dict(POSITION=put(np.array(P, np.float32), "VEC3", 34962), NORMAL=put(np.array(N, np.float32), "VEC3", 34962), TEXCOORD_0=put(uv, "VEC2", 34962), COLOR_0=put(white, "VEC4", 34962))))
head = json.dumps(dict(asset=dict(version="2.0"), extensionsUsed=["KHR_materials_emissive_strength"], scene=0, scenes=[dict(nodes=[0])], nodes=[dict(name="Test_Room", mesh=0)], meshes=[dict(name="Test_Room", primitives=prims)],
                       materials=mats, accessors=access, bufferViews=views, buffers=[dict(byteLength=len(data) + (-len(data) % 4))])).encode()
head += b" " * (-len(head) % 4)
data += b"\0" * (-len(data) % 4)
out = Path(__file__).resolve().parents[2] / ("assets/things/test_cell/test_cell.glb" if NARROW else "assets/things/test_room/test_room.glb")
out.parent.mkdir(parents=True, exist_ok=True)
out.write_bytes(struct.pack("<III", 0x46546C67, 2, 28 + len(head) + len(data)) + struct.pack("<II", len(head), 0x4E4F534A) + head + struct.pack("<II", len(data), 0x004E4942) + data)
print(out, sum(len(s[2]) // 3 for s in shapes.values()), "triangles")
