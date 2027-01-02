"""The portal cannon's holster (the owner's notes 171 and 185): a saddle of thick leather that lies on the thigh, a deep cradle on it that
fills the gap to the barrel, and a strap with a stud over that. Made in the cannon's own axes, as it hangs: -z is down the leg, +y away from
it, -x ahead. No Blender: `python3 models/holster.py` from the folder of the game writes assets/things/holster.glb."""
import json
import struct

import numpy as np

PARTS = []
# One paint for all leather and thread: the points' colours say which. Linear, as a share of the thread's.
THREAD = np.array([0.42, 0.30, 0.17])
LEATHER = np.array([0.150, 0.066, 0.028]) / THREAD
INSIDE = np.array([0.062, 0.033, 0.018]) / THREAD
BURNT = np.array([0.050, 0.024, 0.012]) / THREAD
WORN = np.array([0.215, 0.105, 0.048]) / THREAD
BARREL = np.array([0.0, 0.078])  # where it lies, x and y
THICK = 0.0042


def unit(v):
    return v / (np.linalg.norm(v, axis=-1, keepdims=True) + 1e-12)


def grid(pos, nor, tint, name, paint="Holster_Leather"):
    n, m = pos.shape[:2]
    i, j = np.meshgrid(np.arange(n - 1), np.arange(m - 1), indexing="ij")
    a = (i * m + j).ravel()
    tri = np.stack([a, a + 1, a + m, a + 1, a + m + 1, a + m], 1).reshape(-1, 3)
    p, q = pos.reshape(-1, 3), unit(nor).reshape(-1, 3)
    f = np.cross(p[tri[:, 1]] - p[tri[:, 0]], p[tri[:, 2]] - p[tri[:, 0]])
    turned = (f * q[tri].mean(1)).sum(1) < 0
    tri[turned] = tri[turned][:, ::-1]
    tri = tri[np.linalg.norm(f, axis=1) > 1e-12]
    along = lambda x, k: np.cumsum(np.concatenate([np.zeros_like(x.take([0], k)[..., :1]), np.linalg.norm(np.diff(x, axis=k), axis=2, keepdims=True)], k), k)
    uv = np.concatenate([along(pos, 0), along(pos, 1)], 2).reshape(-1, 2) * 8
    PARTS.append((name, paint, p, q, uv, np.broadcast_to(tint, pos.shape).reshape(-1, 3), tri))


def sheet(mid, out, name, thick=THICK, outer=LEATHER, inner=INSIDE):
    """A piece of leather along a surface: two faces, a round edge, burnished dark towards it and worn light just before."""
    du, dv = np.gradient(mid, axis=0), np.gradient(mid, axis=1)
    nor = unit(np.cross(du, dv))
    nor *= np.sign((nor * out).sum(2).mean())
    n, m = mid.shape[:2]
    far = np.full((n, m), 1e9)
    edge = np.concatenate([mid[0], mid[-1], mid[:, 0], mid[:, -1]])
    for k in range(0, len(edge), 2):
        far = np.minimum(far, np.linalg.norm(mid - edge[k], axis=2))
    burnt, worn = np.exp(-far / 0.0035)[..., None], np.exp(-(((far - 0.009) / 0.006) ** 2))[..., None] * 0.35
    spots = (0.5 + 0.5 * np.sin(mid[..., 2] * 190 + 2 * np.sin(mid[..., 0] * 130)) * np.sin(mid[..., 1] * 150 + mid[..., 0] * 90))[..., None]
    tint = outer * (0.86 + 0.20 * spots) * (1 - worn) + WORN * worn
    tint = tint * (1 - burnt) + BURNT * burnt
    grid(mid + nor * thick / 2, nor, tint, name)
    grid(mid - nor * thick / 2, -nor, inner * (0.85 + 0.2 * spots), name)
    # Once round the edge, as a half round.
    ring = np.concatenate([mid[0, :-1], mid[:-1, -1], mid[-1, :0:-1], mid[:0:-1, 0]])
    up = np.concatenate([nor[0, :-1], nor[:-1, -1], nor[-1, :0:-1], nor[:0:-1, 0]])
    ring, up = np.concatenate([ring, ring[:1]]), np.concatenate([up, up[:1]])
    ahead = np.roll(ring[:-1], -1, 0) - np.roll(ring[:-1], 1, 0)
    ahead = unit(np.concatenate([ahead, ahead[:1]]))
    away = unit(np.cross(ahead, up))
    away *= np.sign((away * (ring - mid.reshape(-1, 3).mean(0))).sum(1).mean())
    a = np.linspace(-np.pi / 2, np.pi / 2, 7)[None, :, None]
    nn = away[:, None] * np.cos(a) + up[:, None] * np.sin(a)
    grid(ring[:, None] + nn * thick / 2, nn, BURNT, name)
    return nor


def tube(line, r, name, tint, paint="Holster_Leather", sides=6):
    line = np.asarray(line, float)
    r = np.broadcast_to(r, len(line))
    ahead = unit(np.gradient(line, axis=0))
    side = unit(np.cross(ahead, np.where(np.abs(ahead[:, 1:2]) > 0.9, [[1.0, 0, 0]], [[0, 1.0, 0]])))
    up = np.cross(side, ahead)
    a = np.linspace(0, 2 * np.pi, sides + 1)
    nor = side[:, None] * np.cos(a)[None, :, None] + up[:, None] * np.sin(a)[None, :, None]
    grid(line[:, None] + nor * r[:, None, None], nor, tint, name, paint)


def stitches(line, nor, name, step=0.0068):
    """Thread in and out of the leather along a line."""
    line, nor = np.asarray(line), np.asarray(nor)
    gone = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(line, axis=0), axis=1))])
    at = lambda s, x: np.stack([np.interp(s, gone, x[:, i]) for i in range(3)], 1)
    for s in np.arange(step * 0.7, gone[-1] - step * 0.7, step):
        k = np.linspace(-0.5, 0.5, 5)
        high = THICK / 2 + 0.0005 - 0.0016 * (2 * np.abs(k)) ** 4
        tube(at(s + k * step * 0.68, line) + unit(at(s + k * step * 0.68, nor)) * high[:, None], 0.00085, name, [1.0, 1.0, 1.0], sides=5)


def stud(at, way, name, r=0.0068):
    way = unit(np.asarray(way, float))
    side = unit(np.cross(way, [0, 0, 1.0]))
    up = np.cross(side, way)
    t, u = np.meshgrid(np.linspace(0, np.pi / 2, 7), np.linspace(0, 2 * np.pi, 19), indexing="ij")
    ball = side * (np.sin(t) * np.cos(u))[..., None] + up * (np.sin(t) * np.sin(u))[..., None] + way * np.cos(t)[..., None]
    grid(np.asarray(at) + side * (ball @ side)[..., None] * r + up * (ball @ up)[..., None] * r + way * (ball @ way)[..., None] * r * 0.55, ball, [1.0, 1.0, 1.0], name, "Holster_Brass")


def smooth(points, many):
    """A soft line through points, each as far from the last."""
    p = np.asarray(points, float)
    k = np.linspace(0, len(p) - 1, 400)
    q = np.stack([np.interp(k, np.arange(len(p)), p[:, i]) for i in range(p.shape[1])], 1)
    w = np.hanning(91)
    w /= w.sum()
    q = np.stack([np.convolve(np.concatenate([2 * c[0] - c[45:0:-1], c, 2 * c[-1] - c[-2:-47:-1]]), w, "valid") for c in q.T], 1)
    g = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(q, axis=0), axis=1))])
    return np.stack([np.interp(np.linspace(0, g[-1], many), g, c) for c in q.T], 1)


NAME = "Holster"
# How high the trousers stand out on the right thigh, along x, and a little over it.
LEG = np.array([[-0.13, -0.100], [-0.10, -0.086], [-0.06, -0.080], [-0.02, -0.087], [0.0, -0.096], [0.02, -0.110], [0.04, -0.134], [0.05, -0.150]])
leg = lambda x: np.interp(x, LEG[:, 0], LEG[:, 1])


def leather_on_leg(x, z, over):
    y = sum(leg(x + d) for d in np.linspace(-0.014, 0.014, 7)) / 7
    return np.stack([x, y + over, z], -1)


# The saddle: a shield on the thigh, and a tongue of it that goes up under the hem to the belt.
v = np.linspace(0, 1, 47)
low, high = -0.198, 0.040
z = low + (high - low) * v
ahead = np.interp(z, [-0.198, -0.190, -0.170, -0.13, -0.05, -0.025, -0.005, 0.02, 0.040], [-0.050, -0.072, -0.092, -0.102, -0.102, -0.096, -0.076, -0.066, -0.064])
behind = np.interp(z, [-0.198, -0.190, -0.170, -0.13, -0.05, -0.025, -0.005, 0.02, 0.040], [-0.002, 0.018, 0.032, 0.038, 0.036, 0.020, -0.018, -0.028, -0.028])
s = np.linspace(0, 1, 31)
X = ahead[:, None] + (behind - ahead)[:, None] * s[None]
Z = np.broadcast_to(z[:, None], X.shape)
mid = leather_on_leg(X, Z, 0.002 + 0.006 * np.clip((Z + 0.045) / 0.03, 0, 1) - 0.012 * np.clip((Z + 0.010) / 0.04, 0, 1))
nor = sheet(mid, np.array([0, 1.0, 0]), NAME)
for k in (2, -3):
    stitches(mid[2:33, k], nor[2:33, k], NAME)
stitches(mid[2, 2:-2], nor[2, 2:-2], NAME)

# The cradle: from the lip ahead of the barrel down to the thigh and up again behind it. Its foot lies a little in the saddle.
WALL = smooth([[-0.0605, 0.066], [-0.0625, 0.040], [-0.0630, 0.005], [-0.0610, -0.035], [-0.0550, -0.066], [-0.036, -0.0850], [-0.008, -0.0945], [0.016, -0.100], [0.034, -0.088], [0.048, -0.055], [0.0595, -0.010], [0.0630, 0.035], [0.0605, 0.066]], 61)
k = np.linspace(0, 1, len(WALL))
# Lower at the lips below, and cut out above for the hand that takes hold.
bottom = -0.166 + 0.030 * np.clip(np.abs(k - 0.5) * 2 - 0.55, 0, 1) ** 1.4 / 0.45**1.4 * 0.6
top = -0.040 - 0.040 * np.clip(np.abs(k - 0.5) * 2 - 0.45, 0, 1) ** 1.2 / 0.55**1.2 * 0.5
rows = np.linspace(0, 1, 25)[:, None]
Z = bottom[None] * (1 - rows) + top[None] * rows
taper = 1 - 0.05 * (1 - rows) + 0.020 * np.sin(rows * np.pi)
mid = np.stack([WALL[None, :, 0] * taper, np.broadcast_to(WALL[None, :, 1], Z.shape), Z], -1)
# Leather that has carried something heavy for years: two soft folds down the sides.
mid[..., 0] += np.sign(mid[..., 0]) * 0.0016 * np.sin(mid[..., 2] * 75 + mid[..., 1] * 28)
away = mid - np.array([0, 0.02, 0]) * [1, 1, 0]
away[..., 2] = 0
nor = sheet(mid, away, NAME, THICK, LEATHER * 1.04, INSIDE)
for row in (1, -2):
    stitches(mid[row, 2:-2], nor[row, 2:-2], NAME)
for c in (2, -3):
    stitches(mid[1:-1, c], nor[1:-1, c], NAME)

# The strap with its stud: over the barrel, or open and hanging down ahead, once the cannon is out.
MIDST, WIDE = -0.098, 0.022
across = np.linspace(-WIDE / 2, WIDE / 2, 7)


def strap(line, name):
    line = np.asarray(line)
    mid = np.stack([np.broadcast_to(line[:, :1], (len(line), 7)), np.broadcast_to(line[:, 1:], (len(line), 7)), MIDST + np.broadcast_to(across, (len(line), 7)) * np.sqrt(np.clip(np.linspace(0.0, 1, len(line)) * 26 + 0.25, 0, 1) * np.clip(np.linspace(1, 0.0, len(line)) * 26 + 0.25, 0, 1))[:, None]], -1)
    middle = np.array([line[:, 0].mean(), 0.03, 0])
    nor = sheet(mid, (mid - middle) * [1, 1, 0], name, 0.0032)
    return mid[:, 3], nor[:, 3]


a = np.linspace(np.radians(188), np.radians(-8), 31)
R = 0.0610
over = np.stack([R * 1.07 * np.cos(a), BARREL[1] + 0.002 + R * np.sin(a)], 1)
shut = np.concatenate([[[-0.0685, 0.022], [-0.0685, 0.040], [-0.0680, 0.058]], over, [[0.0680, 0.056], [0.0685, 0.040], [0.0685, 0.022]]])
line, nor = strap(smooth(shut, 57), "Holster_Shut")
stud(line[5] + nor[5] * 0.0016, nor[5], "Holster_Shut")
stud(line[-6] + nor[-6] * 0.0016, nor[-6], "Holster_Shut")
hang = [[-0.0690, 0.014], [-0.0690, 0.032], [-0.0695, 0.050], [-0.0725, 0.064], [-0.0775, 0.067], [-0.0815, 0.058], [-0.0815, 0.038], [-0.0790, 0.014], [-0.0765, -0.010], [-0.0745, -0.034], [-0.0740, -0.056], [-0.0770, -0.074]]
line, nor = strap(smooth(hang, 49), "Holster_Open")
stud(line[-8] + nor[-8] * 0.0016, nor[-8], "Holster_Open")
stud(np.array([0.0655, 0.030, MIDST]), [1.0, 0, 0], "Holster_Open", 0.0050)

PAINTS = {
    "Holster_Leather": dict(pbrMetallicRoughness=dict(baseColorFactor=[*THREAD, 1], metallicFactor=0, roughnessFactor=0.60)),
    "Holster_Brass": dict(pbrMetallicRoughness=dict(baseColorFactor=[0.62, 0.40, 0.14, 1], metallicFactor=0.85, roughnessFactor=0.34)),
}


def write(to):
    blob, views, accs, meshes, nodes = b"", [], [], [], []

    def keep(x, kind, target):
        nonlocal blob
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
            assert off[-1] < 65536
            P, N, U, C = (np.concatenate([p[i] for p in got]).astype(np.float32) for i in (2, 3, 4, 5))
            C = np.concatenate([np.clip(C, 0, 1), np.ones((len(C), 1), np.float32)], 1)
            T = np.concatenate([p[6] + o for p, o in zip(got, off)]).astype(np.uint16)
            prims.append(dict(attributes=dict(POSITION=keep(P, "VEC3", 34962), NORMAL=keep(N, "VEC3", 34962), TEXCOORD_0=keep(U, "VEC2", 34962), COLOR_0=keep(C, "VEC4", 34962)), indices=keep(T.ravel(), "SCALAR", 34963), material=list(PAINTS).index(paint)))
        meshes.append(dict(name=node, primitives=prims))
        nodes.append(dict(name=node, mesh=len(meshes) - 1))
    said = dict(asset=dict(version="2.0", generator="holster.py"), scene=0, scenes=[dict(nodes=list(range(len(nodes))))], nodes=nodes, meshes=meshes, materials=[dict(name=k, doubleSided=False) | v for k, v in PAINTS.items()], accessors=accs, bufferViews=views, buffers=[dict(byteLength=len(blob))])
    text = json.dumps(said, separators=(",", ":")).encode()
    text += b" " * (-len(text) % 4)
    with open(to, "wb") as f:
        f.write(struct.pack("<4sII", b"glTF", 2, 28 + len(text) + len(blob)) + struct.pack("<I4s", len(text), b"JSON") + text + struct.pack("<I4s", len(blob), b"BIN\0") + blob)
    print("triangles", sum(len(p[6]) for p in PARTS), "bytes", len(text) + len(blob))


if __name__ == "__main__":
    write("assets/things/holster.glb")
