"""What stands in the hall inside the camp's tent (note 132), `things/tent_hall.glb`. Plain Python, needs no Blender:

    python3 blender/tent_hall.py [the island's scene.glb]

Bed, chest, side table, armchair, bookcase, wood box, wool basket, book and mug are the house's own (blender/furnish.py), set up once more. All else is
made here, painted corner by corner. Metres of the hall: x aside from its middle, y up, d from its front to the back.
Whoever moves a thing moves it in `FURNITURE` in src/world/big_tent.rs too: there it is solid, and darkens the floor."""
import json, math, pathlib, struct, sys
import numpy as np

HERE = pathlib.Path(__file__).resolve().parent.parent
SCENE = pathlib.Path(sys.argv[1] if len(sys.argv) > 1 else HERE / "assets/areas/island_cove/scene.glb")
DOOR, BAY, HALF, EAVES, RIDGE = 1.18, 3.0, 5.0, 2.2, 3.4
rng = np.random.default_rng(132)
OPEN = 0.72


def corner(x, z):
    M = 0xFFFFFFFF
    h = ((x & M) * 0x9E3779B1 & M) ^ ((z & M) * 0x85EBCA77 & M)
    h = (h ^ (h >> 15)) * 0x2C1B3C6D & M
    h = (h ^ (h >> 12)) * 0x297A2D39 & M
    return ((h ^ (h >> 15)) >> 8) / 16777216.0


def some(x, y):
    i, k = math.floor(x), math.floor(y)
    f, g = x - i, y - k
    f, g = f * f * (3 - 2 * f), g * g * (3 - 2 * g)
    a = corner(i, k) * (1 - f) + corner(i + 1, k) * f
    b = corner(i, k + 1) * (1 - f) + corner(i + 1, k + 1) * f
    return a * (1 - g) + b * g


noisy = np.vectorize(some)


def roof(x, d):
    """How high the canvas hangs there: `cloth` in big_tent.rs."""
    v = abs(x) / HALF
    between, held = abs(math.sin(math.pi * d / BAY)), max(math.sin(math.pi * v), 0)
    down = 0.17 * between**1.5 * held + 0.05 * held * some(d * 0.9 + 20 * math.copysign(1, x) + 40, v * 3) * between + 0.012 * math.sin(d * 9 + 3 * v) * between * held
    return RIDGE - (RIDGE - EAVES) * v - down


# ---- what is made here: lists of (points, normals, colours, faces) by paint ----
MADE = {}


def add(node, paint, P, N, C, F):
    MADE.setdefault(node, {}).setdefault(paint, []).append((np.asarray(P, "f4"), np.asarray(N, "f4"), np.asarray(C, "f4"), np.asarray(F, "u4")))


def grid(P, C, around=False, flip=False):
    """Rows and columns of points into a skin, with its slopes; `around` closes the columns."""
    n, m = P.shape[:2]
    if around:
        du = np.roll(P, -1, 1) - np.roll(P, 1, 1)
    else:
        du = np.gradient(P, axis=1)
    dv = np.gradient(P, axis=0)
    N = np.cross(du, dv)
    long = np.linalg.norm(N, axis=-1, keepdims=True)
    N = np.where(long > 1e-12, N / np.maximum(long, 1e-12), [0, 1, 0])
    k = np.arange(m if around else m - 1)
    a = (np.arange(n - 1)[:, None] * m + k).ravel()
    b = (np.arange(n - 1)[:, None] * m + (k + 1) % m).ravel()
    F = np.concatenate([np.stack([a, b, b + m], -1), np.stack([a, b + m, a + m], -1)])
    if flip:
        N, F = -N, F[:, ::-1]
    C = np.broadcast_to(C, (n, m, C.shape[-1])) if np.ndim(C) else C
    if C.shape[-1] == 3:
        C = np.concatenate([C, np.full((n, m, 1), OPEN)], -1)
    return P.reshape(-1, 3), N.reshape(-1, 3), C.reshape(-1, 4), F


def place(P, N, x, y, d, turn=0.0):
    c, s = math.cos(turn), math.sin(turn)
    T = lambda q: np.stack([q[:, 0] * c + q[:, 2] * s, q[:, 1], -q[:, 0] * s + q[:, 2] * c], -1)
    return T(P) + [x, y, DOOR - d], T(N)


def put(node, paint, shape, x, y, d, turn=0.0):
    P, N, C, F = shape
    P, N = place(np.asarray(P, float), np.asarray(N, float), x, y, d, turn)
    add(node, paint, P, N, C, F)


def lathe(line, colour, sides=32, wobble=0.0):
    """Turned about its middle: (how wide, how high), from below to above; seen from outside."""
    line = np.array(line, float)
    a = np.arange(sides) / sides * 2 * np.pi
    r = line[:, :1] * (1 + wobble * np.sin(3 * a + line[:, 1:] * 9))
    P = np.stack([r * np.cos(a), np.repeat(line[:, 1:], sides, 1), r * np.sin(a)], -1)
    P_, N, C, F = grid(P, np.asarray(colour, float), around=True)
    # Outwards, whichever way it was wound.
    out = np.sign((N * np.stack([np.cos(a), 0 * a, np.sin(a)], -1)[None].repeat(len(line), 0).reshape(-1, 3)).sum())
    return (P_, N, C, F) if out > 0 else (P_, -N, C, F[:, ::-1])


def tube(line, thick, colour, sides=10):
    line = np.array(line, float)
    thick = np.broadcast_to(thick, len(line))
    along = np.gradient(line, axis=0)
    along /= np.linalg.norm(along, axis=1, keepdims=True)
    side = np.cross(along, [0.31, 0.2, 0.93])
    side /= np.linalg.norm(side, axis=1, keepdims=True)
    up = np.cross(along, side)
    a = np.arange(sides) / sides * 2 * np.pi
    P = line[:, None] + thick[:, None, None] * (side[:, None] * np.cos(a)[None, :, None] + up[:, None] * np.sin(a)[None, :, None])
    P_, N, C, F = grid(P, np.asarray(colour, float), around=True)
    out = ((P - line[:, None]).reshape(-1, 3) * N).sum()
    return (P_, N, C, F) if out > 0 else (P_, -N, C, F[:, ::-1])


def box(size, colour, soft=0.006, spread=0.0):
    """A block with broken edges, its middle at the origin."""
    h = np.array(size) / 2
    P, N, C, F = [], [], [], []
    for axis in range(3):
        for sign in (-1, 1):
            u, v = [k for k in range(3) if k != axis]
            q = np.zeros((4, 4, 3))
            e = lambda k: np.array([-h[k], -h[k] + soft, h[k] - soft, h[k]])
            q[..., u], q[..., v] = np.meshgrid(e(u), e(v), indexing="ij")
            rim = np.zeros((4, 4), bool)
            rim[[0, 3], :] = rim[:, [0, 3]] = True
            q[..., axis] = sign * (h[axis] - np.where(rim, soft * 0.6, 0))
            n = np.zeros((4, 4, 3))
            n[..., axis] = sign
            n[..., u] = np.sign(q[..., u]) * (np.abs(q[..., u]) > h[u] - soft / 2) * 0.8
            n[..., v] = np.sign(q[..., v]) * (np.abs(q[..., v]) > h[v] - soft / 2) * 0.8
            n /= np.linalg.norm(n, axis=-1, keepdims=True)
            k = len(P) * 16
            quads = np.array([[i * 4 + j, i * 4 + j + 1, i * 4 + j + 5, i * 4 + j + 4] for i in range(3) for j in range(3)])
            f = np.concatenate([quads[:, [0, 1, 2]], quads[:, [0, 2, 3]]])
            t = np.cross(q.reshape(-1, 3)[f[0, 1]] - q.reshape(-1, 3)[f[0, 0]], q.reshape(-1, 3)[f[0, 2]] - q.reshape(-1, 3)[f[0, 0]])
            if t[axis] * sign < 0:
                f = f[:, ::-1]
            P.append(q.reshape(-1, 3)), N.append(n.reshape(-1, 3)), F.append(f + k)
            tone = np.array(colour) * (1 + spread * rng.uniform(-1, 1))
            C.append(np.concatenate([np.repeat(tone[None], 16, 0), np.full((16, 1), OPEN)], 1))
    return tuple(np.concatenate(k) for k in (P, N, C, F))


def slab(size, colour):
    """The same with sharp edges, for what there is much of."""
    P, N, F = [], [], []
    for axis in range(3):
        for sign in (-1, 1):
            u, v = (axis + 1) % 3, (axis + 2) % 3
            q = np.zeros((4, 3))
            q[:, u], q[:, v], q[:, axis] = [-1, 1, 1, -1], [-1, -1, 1, 1], sign
            k = len(P) * 4
            P.append(q * np.array(size) / 2), N.append(np.tile(np.eye(3)[axis] * sign, (4, 1)))
            F.append(np.array([[0, 1, 2], [0, 2, 3]])[:, ::sign] + k)
    return np.concatenate(P), np.concatenate(N), np.tile(np.append(colour, OPEN), (24, 1)), np.concatenate(F)


# ---- the stove, on a slab, its pipe through the canvas ----
SX, SD = 3.35, 7.45
IRON = np.array([0.030, 0.029, 0.030])
stone = [(0.0, 0.055), (0.40, 0.055), (0.53, 0.050), (0.56, 0.035), (0.57, 0.0)]
put("Hall_Stove_Slab", "Hall_Stone", lathe(stone[::-1], [0.150, 0.142, 0.130], 14, 0.035), SX, 0.0, SD, 0.3)
belly = [(0.0, 0.17), (0.17, 0.17), (0.205, 0.18), (0.21, 0.21), (0.175, 0.225), (0.18, 0.26), (0.225, 0.34), (0.245, 0.44), (0.235, 0.54), (0.195, 0.63), (0.165, 0.68), (0.165, 0.70), (0.225, 0.715), (0.23, 0.735), (0.215, 0.745), (0.10, 0.75), (0.095, 0.765), (0.0, 0.768)]
rust = np.array([IRON * (1 + 0.5 * some(k * 0.7, 3)) + np.array([0.016, 0.006, 0.0]) * some(k * 0.9, 7) for k in range(len(belly))])
put("Hall_Stove", "Hall_Iron", lathe(belly, rust[:, None], 40), SX, 0.055, SD)
for y, r in ((0.30, 0.215), (0.60, 0.222)):
    put("Hall_Stove", "Hall_Iron", tube([(r * math.cos(a), y, r * math.sin(a)) for a in np.linspace(0, 2 * np.pi, 41)], 0.009, IRON * 1.3, 8), SX, 0.055, SD)
for k in range(3):
    a = k * 2 * math.pi / 3 + 0.5
    c, s = math.cos(a), math.sin(a)
    put("Hall_Stove", "Hall_Iron", tube([(0.15 * c, 0.19, 0.15 * s), (0.215 * c, 0.13, 0.215 * s), (0.205 * c, 0.05, 0.205 * s), (0.245 * c, 0.0, 0.245 * s)], [0.022, 0.020, 0.015, 0.022], IRON * 1.2), SX, 0.055, SD)
# Its door looks to the middle of the hall and towards the front: glowing slits.
LOOKS = math.atan2(0.55, -1.0)
width = lambda y: float(np.interp(y, [p[1] for p in belly[5:11]], [p[0] for p in belly[5:11]]))
u, v = np.meshgrid(np.linspace(-0.42, 0.42, 15), np.linspace(0.33, 0.55, 9))
r = np.vectorize(width)(v) + 0.014
P = np.stack([r * np.cos(u + LOOKS), v, r * np.sin(u + LOOKS)], -1)
p, n, c, f = grid(P, IRON * 1.5)
if (n * (p * [1, 0, 1])).sum() < 0:
    n, f = -n, f[:, ::-1]
put("Hall_Stove", "Hall_Iron", (p, n, c, f), SX, 0.055, SD)
for k in range(5):
    a = LOOKS + (k - 2) * 0.13
    y = np.linspace(0.375, 0.485, 5)
    u, v = np.meshgrid(np.linspace(a - 0.030, a + 0.030, 3), y)
    r = np.vectorize(width)(v) + 0.0165
    p, n, c, f = grid(np.stack([r * np.cos(u), v, r * np.sin(u)], -1), np.array([1.0, 1.0, 1.0]))
    if (n * (p * [1, 0, 1])).sum() < 0:
        n, f = -n, f[:, ::-1]
    put("Hall_Stove", "Hall_Embers", (p, n, c, f), SX, 0.055, SD)
h = LOOKS + 0.36
put("Hall_Stove", "Hall_Brass", lathe([(0.0, -0.012), (0.012, -0.008), (0.014, 0.0), (0.012, 0.008), (0.0, 0.012)], [0.55, 0.36, 0.13], 12), SX + 0.275 * math.cos(h), 0.50, SD - 0.275 * math.sin(h))
top = roof(SX, SD - 0.09)
pipe = [(0.062, 0.80), (0.062, 1.36), (0.070, 1.365), (0.070, 1.42), (0.062, 1.425), (0.062, 1.98), (0.070, 1.985), (0.070, 2.04), (0.062, 2.045), (0.062, top + 0.22)]
put("Hall_Stove", "Hall_Iron", lathe(pipe, np.array([IRON * (1.1 + 0.5 * some(k * 1.3, 1)) for k in range(len(pipe))])[:, None], 24), SX, 0.0, SD - 0.09)
collar = [(0.064, top - 0.10), (0.085, top - 0.085), (0.095, top - 0.045), (0.19, top - 0.030), (0.195, top + 0.05)]
put("Hall_Stove", "Hall_Iron", lathe(collar, np.array([0.115, 0.108, 0.100]), 28), SX, 0.0, SD - 0.09)
# A kettle's place stays free on it. Logs in the box beside it.
for k, (a, b, y, r) in enumerate([(-0.02, -0.06, 0.20, 0.060), (0.01, 0.07, 0.21, 0.055), (0.0, 0.00, 0.31, 0.058), (0.03, 0.09, 0.33, 0.045), (-0.03, -0.09, 0.32, 0.050), (0.02, 0.03, 0.42, 0.052)]):
    long = 0.40 + 0.05 * corner(k, 2)
    bark = np.array([0.095, 0.066, 0.045]) * (0.8 + 0.5 * corner(k, 1))
    put("Hall_Logs", "Hall_Wood", tube([(b, y, -long + a), (b + 0.006, y + 0.004, 0.0), (b, y, long + a)], [r, r * 1.04, r * 0.95], bark, 12), 4.42, 0.0, 7.35)
    for end in (-1, 1):
        ring = lathe([(r * q, 0.0) for q in (0.999, 0.75, 0.5, 0.25, 0.0)], np.array([[0.30, 0.20, 0.11], [0.36, 0.25, 0.14], [0.31, 0.21, 0.115], [0.35, 0.24, 0.135], [0.27, 0.17, 0.09]])[:, None], 12)
        p, _, c, f = ring
        p = np.stack([p[:, 0] + b, p[:, 2] + y, np.full(len(p), end * long + a + end * 0.001)], -1)
        t = np.cross(p[f[0, 1]] - p[f[0, 0]], p[f[0, 2]] - p[f[0, 0]])
        put("Hall_Logs", "Hall_Wood", (p, np.tile([0, 0, end], (len(p), 1)), c, f if t[2] * end > 0 else f[:, ::-1]), 4.42, 0.0, 7.35)

# ---- the low table on the right rug, with a bowl of fruit ----
TX, TD, TT = 2.75, 3.60, -0.16
OAK = np.array([0.150, 0.088, 0.046])
for k in range(4):
    put("Hall_Table", "Hall_Wood", box((1.16, 0.032, 0.158), OAK * (0.86 + 0.32 * corner(k, 5)), 0.005, 0.03), TX + 0.161 * (k - 1.5) * math.sin(TT), 0.355, TD - 0.161 * (k - 1.5) * math.cos(TT), TT)
at = lambda a, b: (TX + a * math.cos(TT) + b * math.sin(TT), TD + a * math.sin(TT) - b * math.cos(TT))
for a, b, size in [(0, 0.26, (0.98, 0.07, 0.024)), (0, -0.26, (0.98, 0.07, 0.024)), (0.50, 0, (0.024, 0.07, 0.50)), (-0.50, 0, (0.024, 0.07, 0.50))]:
    x, d = at(a, b)
    put("Hall_Table", "Hall_Wood", box(size, OAK * 0.8, 0.004, 0.05), x, 0.302, d, TT)
for a in (-0.50, 0.50):
    for b in (-0.26, 0.26):
        x, d = at(a, b)
        put("Hall_Table", "Hall_Wood", lathe([(0.018, 0.0), (0.024, 0.02), (0.019, 0.05), (0.030, 0.16), (0.026, 0.24), (0.034, 0.27), (0.034, 0.34)], OAK * 0.85, 14), x, 0.0, d)
bx, bd = at(0.36, 0.12)
clay = np.array([0.120, 0.165, 0.170])
bowl = [(0.0, 0.004), (0.055, 0.004), (0.060, 0.0), (0.066, 0.008), (0.105, 0.035), (0.138, 0.075), (0.142, 0.084), (0.136, 0.085), (0.098, 0.044), (0.055, 0.020), (0.0, 0.016)]
put("Hall_Fruit", "Hall_Glaze", lathe(bowl, clay, 36), bx, 0.372, bd)
for k, (a, b, y, r, hue) in enumerate([(-0.050, 0.030, 0.075, 0.040, (0.36, 0.035, 0.022)), (0.045, 0.045, 0.076, 0.038, (0.40, 0.060, 0.025)), (0.012, -0.058, 0.074, 0.040, (0.34, 0.27, 0.045)), (0.078, -0.022, 0.082, 0.035, (0.30, 0.25, 0.040)), (-0.066, -0.040, 0.080, 0.036, (0.42, 0.090, 0.030)), (0.004, 0.002, 0.128, 0.040, (0.38, 0.040, 0.024))]):
    t = np.linspace(-np.pi / 2, np.pi / 2, 12)
    apple = [(max(r * math.cos(q), 0) * (1.03 + 0.05 * math.sin(q)), r * 0.93 * math.sin(q) - 0.30 * r * math.exp(-((abs(q) - np.pi / 2) / 0.36) ** 2) * np.sign(q)) for q in t]
    shade = np.array([np.array(hue) * (0.85 + 0.3 * i / 11) + np.array([0.10, 0.10, 0.01]) * max(i / 11 - 0.8, 0) * 2 for i in range(12)])
    put("Hall_Fruit", "Hall_Glaze", lathe(apple, shade[:, None], 20), bx + a, 0.372 + y, bd - b)
    put("Hall_Fruit", "Hall_Wood", tube([(0, r * 0.55, 0), (0.003, r * 0.9, 0.002), (0.008, r * 1.15, 0.004)], [0.0022, 0.0016, 0.0022], [0.05, 0.03, 0.015], 5), bx + a, 0.372 + y, bd - b)


# ---- cushions round it ----
def cushion(size, high, colour, seed, stripe=None):
    k = 19
    u, v = np.meshgrid(np.linspace(-1, 1, k), np.linspace(-1, 1, k))
    fat = np.clip((1 - np.abs(u) ** 5) * (1 - np.abs(v) ** 5), 0, 1) ** 0.55
    dent = 1 - 0.22 * np.exp(-((u - 0.1) ** 2 + (v + 0.05) ** 2) / 0.14)
    lumps = 1 + 0.10 * (noisy(u * 2 + seed * 9, v * 2 + 31) - 0.5)
    # Drawn in along its sides, so the corners stand out.
    pull = 1 - 0.09 * (1 - np.abs(v) ** 2), 1 - 0.09 * (1 - np.abs(u) ** 2)
    out = []
    for side in (1, -1):
        y = high * 0.5 + side * high * 0.5 * fat * (dent * lumps if side > 0 else 0.92)
        P = np.stack([u * size / 2 * pull[0], y, v * size / 2 * pull[1]], -1)
        cloth = np.ones((k, k, 1)) * np.array(colour) * (0.88 + 0.24 * noisy(u * 9 + seed, v * 9))[..., None]
        if stripe is not None:
            band = (np.abs(np.abs(u) - 0.52) < 0.07) | (np.abs(np.abs(u) - 0.74) < 0.03)
            cloth = np.where(band[..., None], np.array(stripe), cloth)
        dark = np.full((k, k, 1), OPEN) * (0.55 + 0.45 * np.clip(fat * 1.6, 0, 1))[..., None] * (1 if side > 0 else 0.55)
        p, n, c, f = grid(P, np.concatenate([cloth, dark], -1))
        if n[:, 1].sum() * side < 0:
            n, f = -n, f[:, ::-1]
        out.append((p, n, c, f))
    return out


for k, (a, b, turn, hue, stripe) in enumerate([(-0.98, 0.05, 0.35, (0.24, 0.045, 0.030), (0.36, 0.22, 0.08)), (0.10, 0.74, -0.2, (0.33, 0.19, 0.055), None), (0.97, -0.10, 0.1, (0.040, 0.065, 0.115), (0.40, 0.33, 0.22)), (-0.15, -0.78, 0.5, (0.085, 0.100, 0.045), None)]):
    x, d = at(a, b)
    for part in cushion(0.56, 0.17, hue, k + 1, stripe):
        put("Hall_Cushions", "Hall_Cloth", part, x, 0.016, d, turn)
# One in the armchair's stead lies by the bed, one at its head.
for part in cushion(0.46, 0.15, (0.24, 0.045, 0.030), 7, (0.36, 0.22, 0.08)):
    P, N, C, F = part
    c, s = math.cos(-1.05), math.sin(-1.05)
    turn = lambda q: np.stack([q[:, 0], q[:, 1] * c - q[:, 2] * s, q[:, 1] * s + q[:, 2] * c], -1)
    put("Hall_Cushions", "Hall_Cloth", (turn(P), turn(N), C, F), -3.98, 0.74, 8.42)

# ---- a fleece beside the bed ----
FX, FD = -2.42, 7.30
hide = lambda a: 0.40 + 0.05 * math.sin(4 * a + 0.6) + 0.035 * math.sin(7 * a)
curl = lambda x, z: 0.55 * noisy(x * 34 + 50, z * 34 + 50) + 0.45 * noisy(x * 75 + 9, z * 75 + 30)
wool = np.array([0.50, 0.43, 0.33])
a, q = np.meshgrid(np.arange(96) / 96 * 2 * np.pi, np.linspace(0, 1, 40) ** 0.8)
r = np.vectorize(hide)(a) * q * (1 + 0.03 * q**4 * (noisy(np.cos(a) * 14 + 40, np.sin(a) * 14 + 40) - 0.5))
x, z = r * np.cos(a), r * np.sin(a) * 1.55
c = curl(x, z)
skin = np.stack([x, (0.010 + 0.012 * c) * np.clip((1 - q) * 9, 0, 1) ** 0.5 + 0.001, z], -1)
shade = np.concatenate([wool * (0.62 + 0.62 * c)[..., None], OPEN * (0.70 + 0.30 * c)[..., None]], -1)
p, n, c, f = grid(skin, shade, around=True)
if n[:, 1].sum() < 0:
    n, f = -n, f[:, ::-1]
put("Hall_Fleece", "Hall_Cloth", (p, n, c, f), FX, 0.017, FD, 0.25)
P, N, C, F = [], [], [], []
for k in range(9000):  # fine locks that lie down, more upright nowhere
    a, q = rng.uniform(0, 2 * np.pi), math.sqrt(rng.uniform())
    r = hide(a) * q
    x, z = r * math.cos(a), r * math.sin(a) * 1.55
    lean = 6.0 * some(x * 9 + 20, z * 9 + 20) + rng.uniform(-0.7, 0.7)
    way, across = np.array([math.cos(lean), 0, math.sin(lean)]), np.array([-math.sin(lean), 0, math.cos(lean)])
    c = 0.55 * some(x * 34 + 50, z * 34 + 50) + 0.45 * some(x * 75 + 9, z * 75 + 30)
    foot = np.array([x, (0.008 + 0.012 * c) * min((1 - q) * 9, 1) ** 0.5, z])
    b = len(P)
    P += [foot - across * 0.0028, foot + across * 0.0028, foot + way * 0.017 + [0, 0.006, 0]]
    N += [[0, 1, 0]] * 3
    tone = wool * (0.72 + 0.55 * c + 0.12 * rng.uniform())
    C += [np.append(tone * 0.9, OPEN * 0.85)] * 2 + [np.append(tone * 1.1, OPEN)]
    F += [(b, b + 1, b + 2)]
put("Hall_Fleece", "Hall_Cloth", (np.array(P), np.array(N, float), np.array(C), np.array(F)), FX, 0.017, FD, 0.25)

# ---- the coat stand, a coat and a hat ----
CX, CD = -4.05, 1.75
put("Hall_Stand", "Hall_Wood", lathe([(0.022, 0.05), (0.026, 0.3), (0.021, 0.9), (0.019, 1.62), (0.026, 1.66), (0.030, 1.70), (0.020, 1.74), (0.0, 1.75)], OAK * 0.8, 14), CX, 0.0, CD)
for k in range(3):
    a = k * 2 * math.pi / 3 + 0.3
    c, s = math.cos(a), math.sin(a)
    put("Hall_Stand", "Hall_Wood", tube([(0.0, 0.17, 0.0), (0.10 * c, 0.15, 0.10 * s), (0.21 * c, 0.06, 0.21 * s), (0.27 * c, 0.014, 0.27 * s)], [0.017, 0.018, 0.016, 0.014], OAK * 0.8), CX, 0.0, CD)
for k in range(4):
    a = k * math.pi / 2 + 0.25
    c, s = math.cos(a), math.sin(a)
    put("Hall_Stand", "Hall_Wood", tube([(0.0, 1.58, 0.0), (0.07 * c, 1.57, 0.07 * s), (0.125 * c, 1.61, 0.125 * s), (0.135 * c, 1.665, 0.135 * s)], [0.012, 0.011, 0.010, 0.012], OAK * 0.75, 8), CX, 0.0, CD)
WOOL = np.array([0.050, 0.062, 0.068])
y = np.linspace(1.60, 0.62, 40)
a = np.arange(56) / 56 * 2 * np.pi
q = (1.60 - y) / 0.98
wide = np.interp(q, [0, 0.03, 0.10, 0.20, 0.5, 1.0], [0.035, 0.07, 0.17, 0.195, 0.19, 0.235])
deep = np.interp(q, [0, 0.03, 0.10, 0.20, 0.5, 1.0], [0.030, 0.05, 0.085, 0.10, 0.115, 0.150])
fold = 1 + (0.13 * np.sin(5 * a + 0.8) + 0.08 * np.sin(8 * a + 2.0 + 1.5 * q[:, None])) * np.clip(q[:, None] * 1.5 - 0.15, 0, 1)
P = np.stack([wide[:, None] * np.cos(a) * fold, np.repeat(y[:, None], 56, 1) - 0.012 * np.sin(3 * a) * q[:, None], deep[:, None] * np.sin(a) * fold], -1)
hem = np.exp(-(((q[:, None] - 0.985) / 0.012) ** 2)) * np.ones(56)
front = np.exp(-(((a - np.pi / 2) / 0.035) ** 2))[None] * np.ones((40, 1))
cloth = WOOL * (0.85 + 0.3 * noisy(np.cos(a)[None] * 6 + 9, y[:, None] * 14 + np.sin(a)[None] * 5))[..., None] * (1 - 0.45 * np.maximum(hem, front))[..., None]
dark = OPEN * np.clip(0.55 + 0.45 * (fold - 0.80) / 0.25, 0.45, 1)[..., None]
p, n, c, f = grid(P, np.concatenate([cloth, dark], -1), around=True)
if (n * (p * [1, 0, 1])).sum() < 0:
    n, f = -n, f[:, ::-1]
put("Hall_Coat", "Hall_Cloth", (p, n, c, f), CX + 0.10, 0.0, CD - 0.02, 1.1)
for side in (-1, 1):
    line = [(side * 0.12, 1.50, 0.0), (side * 0.185, 1.42, 0.005), (side * 0.222, 1.22, 0.012), (side * 0.235, 1.02, 0.03), (side * 0.232, 0.86, 0.045)]
    fine = np.array([[np.interp(t, np.linspace(0, 1, 5), [q_[k] for q_ in line]) for k in range(3)] for t in np.linspace(0, 1, 16)])
    put("Hall_Coat", "Hall_Cloth", tube(fine, np.interp(np.linspace(0, 1, 16), [0, 0.15, 0.5, 0.97, 1], [0.05, 0.062, 0.052, 0.048, 0.030]) * (1 + 0.05 * np.sin(np.arange(16) * 2.1)), WOOL * 0.95, 14), CX + 0.10, 0.0, CD - 0.02, 1.1)
for k in range(4):
    r = float(np.interp((1.60 - (1.30 - 0.13 * k)) / 0.98, [0.2, 0.5, 1], [0.10, 0.115, 0.15]))
    c, s = math.cos(1.1), math.sin(1.1)
    z = r + 0.012
    put("Hall_Coat", "Hall_Brass", lathe([(0.0, -0.010), (0.010, -0.006), (0.011, 0.0), (0.010, 0.006), (0.0, 0.010)], [0.50, 0.33, 0.12], 10), CX + 0.10 + (0.03 * c + z * s), 1.30 - 0.13 * k, CD - 0.02 + 0.03 * s - z * c)
felt = np.array([0.105, 0.070, 0.042])
hat = [(0.165, 0.004), (0.170, 0.010), (0.150, 0.016), (0.092, 0.014), (0.090, 0.040), (0.086, 0.090), (0.070, 0.112), (0.030, 0.106), (0.0, 0.098)]
put("Hall_Coat", "Hall_Cloth", lathe(hat, np.array([felt * s for s in (0.8, 1, 1, 0.45, 0.40, 1, 1.05, 0.9, 0.8)])[:, None], 36, 0.02), CX - 0.02, 1.70, CD + 0.01)

# ---- books in the bookcase ----
KX, KD = 4.60, 5.20


def books(shelves):
    hues = [(0.17, 0.030, 0.025), (0.035, 0.060, 0.045), (0.030, 0.045, 0.090), (0.20, 0.125, 0.045), (0.095, 0.055, 0.032), (0.060, 0.030, 0.050), (0.28, 0.22, 0.13)]
    for row, y in enumerate(shelves):
        z = -0.49
        k = 0
        while z < 0.46:
            t, h_, deep_ = 0.018 + 0.030 * corner(k, row + 9), 0.17 + 0.075 * corner(k, row + 19), 0.13 + 0.03 * corner(k, row + 29)
            if corner(k, row + 39) > 0.10 and z + t < 0.49:
                hue = np.array(hues[int(corner(k, row + 49) * 6.99)]) * (0.8 + 0.4 * corner(k, row + 59))
                put("Hall_Books", "Hall_Cloth", slab((deep_, h_, t - 0.0015), hue), KX + 0.02, y + h_ / 2, KD - (z + t / 2))
                if corner(k, row + 69) > 0.45:
                    for q in (0.22, 0.80):
                        put("Hall_Books", "Hall_Brass", slab((0.002, 0.004, t - 0.004), (0.50, 0.34, 0.12)), KX + 0.02 - deep_ / 2 - 0.0005, y + h_ * q, KD - (z + t / 2))
            else:
                t = 0.05
            z += t
            k += 1


# ---- the house's own, and everything into one file ----
raw = SCENE.read_bytes()
n = struct.unpack("<I", raw[12:16])[0]
house = json.loads(raw[20 : 20 + n])
stores = [raw[28 + n :] if not b.get("uri") else (SCENE.parent / b["uri"]).read_bytes() for b in house["buffers"]]
KIND = {5121: "u1", 5123: "<u2", 5125: "<u4", 5126: "<f4"}
WIDTH = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4}


def read(k):
    a = house["accessors"][k]
    v = house["bufferViews"][a["bufferView"]]
    t, w = np.dtype(KIND[a["componentType"]]), WIDTH[a["type"]]
    at, step = v.get("byteOffset", 0) + a.get("byteOffset", 0), v.get("byteStride", t.itemsize * w)
    rows = np.frombuffer(stores[v["buffer"]], "u1", step * (a["count"] - 1) + t.itemsize * w, at)
    return np.stack([rows[i * step : i * step + t.itemsize * w] for i in range(a["count"])]).copy().view(t).reshape(-1, w)


node = {o.get("name"): o for o in house["nodes"]}


def shape_of(name):
    return [(house["materials"][p["material"]], {q: read(k) for q, k in p["attributes"].items()}, read(p["indices"]).ravel()) for p in house["meshes"][node[name]["mesh"]]["primitives"]]


case = np.concatenate([a["POSITION"] for _, a, _ in shape_of("House_bookcase")])
flat = [y for y, many in zip(*np.unique(np.round(case[np.abs(case[:, 0]) < 0.545][:, 1], 2), return_counts=True)) if many >= 4]
print("levels in the bookcase", flat)
def back(name, high):
    """Where along z its upper part lies: a chair's back."""
    q = np.concatenate([a["POSITION"] for _, a, _ in shape_of(name)])
    return float(q[q[:, 1] > high][:, 2].mean())


print("the armchair's back is at z", round(back("House_mara_chair", 0.8), 2))
tops = [y for y in flat if 0.05 < y < 1.5]
shelves = [y for k, y in enumerate(tops) if k + 1 == len(tops) or tops[k + 1] - y > 0.06]
books([y for y in shelves if y < 1.45][:5])

# A wool blanket over the foot of the bed.
bed = np.concatenate([a["POSITION"] for m, a, _ in shape_of("House_mara_bed") if m["name"] == "Indoor_Cloth"])
high = lambda d: float(bed[np.abs(bed[:, 2] - (d - 7.72)) < 0.16][:, 1].max())
u, v = np.meshgrid(np.linspace(-1, 1, 61), np.linspace(0, 1, 26))
along = 6.86 + 0.80 * v + 0.012 * np.sin(u * 9)
far = 0.93 * u
flat, r = 0.675, 0.045
arc = np.clip(np.abs(far) - flat, 0, r * math.pi / 2)
down = np.clip(np.abs(far) - flat - r * math.pi / 2, 0, None)
x = np.sign(far) * (np.minimum(np.abs(far), flat) + r * np.sin(arc / r) + 0.012 * np.sin(along * 26 + 2) * np.clip(down * 8, 0, 1))
y = np.vectorize(high)(along) + 0.014 + 0.010 * (noisy(u * 5 + 30, v * 4 + 30) - 0.3) - r * (1 - np.cos(arc / r)) - down
band = np.abs((v * 0.80 / 0.16) % 1 - 0.5)
cloth = np.where((band < 0.10)[..., None], [0.40, 0.31, 0.19], np.where((band < 0.17)[..., None], [0.045, 0.070, 0.115], [0.20, 0.040, 0.030]))
cloth = cloth * (0.80 + 0.40 * noisy(u * 60 + 70, v * 52 + 70))[..., None]
p, n, c, f = grid(np.stack([x, y, -along], -1), np.concatenate([cloth, np.full(u.shape + (1,), OPEN)], -1))
if n[:, 1].sum() < 0:
    n, f = -n, f[:, ::-1]
put("Hall_Blanket", "Hall_Cloth", (p, n, c, f), -3.75, 0.0, 0.0)


def opened(P, N, solid, rays=40, reach=0.7):
    """How open each corner is to the hall, 0 to 1: rays all round its slope, into what stands there and the floor."""
    k = np.arange(rays) + 0.5
    lift, turn = np.sqrt(1 - k / rays), k * 2.399963
    local = np.stack([np.sqrt(k / rays) * np.cos(turn), np.sqrt(k / rays) * np.sin(turn), lift], -1)
    a, b, c = solid[:, 0], solid[:, 1] - solid[:, 0], solid[:, 2] - solid[:, 0]
    out = np.ones(len(P))
    for i in range(len(P)):
        n = N[i] / max(np.linalg.norm(N[i]), 1e-9)
        s_ = np.cross(n, [0, 1, 0] if abs(n[1]) < 0.9 else [1, 0, 0])
        s_ /= np.linalg.norm(s_)
        ways = local @ np.stack([s_, np.cross(n, s_), n])
        o = P[i] + n * 0.004
        near = np.linalg.norm(a - o, axis=1) < reach + 1.3
        A, B, C_ = a[near], b[near], c[near]
        T = o - A
        Q = np.cross(T, B)
        h = np.cross(ways[:, None], C_[None])
        det = (B[None] * h).sum(-1)
        with np.errstate(divide="ignore", invalid="ignore"):
            f = 1 / det
            u_ = f * (T[None] * h).sum(-1)
            v_ = f * (ways @ Q.T)
            t = f * (C_ * Q).sum(-1)[None]
            hit = (np.abs(det) > 1e-10) & (u_ >= 0) & (v_ >= 0) & (u_ + v_ <= 1) & (t > 1e-4) & (t < reach)
        t = np.where(hit, t, reach).min(1) if len(A) else np.full(rays, reach)
        floor = np.where(ways[:, 1] < -1e-3, o[1] / np.maximum(-ways[:, 1], 1e-3), reach)
        # What the floor hides it gives back in part.
        got = np.where(t < np.minimum(floor, reach), (t / reach) ** 0.6 * 0.6, np.where(floor < reach, 0.45 + 0.55 * floor / reach, 1.0))
        out[i] = got.mean()
    return out


nodes, meshes, looks, views, accessors, data = [], [], [], [], [], bytearray()


def store(a, kind, bounds=False, normal=False, index=False):
    while len(data) % 4:
        data.append(0)
    views.append({"buffer": 0, "byteOffset": len(data), "byteLength": a.nbytes, "target": 34963 if index else 34962})
    data.extend(a.tobytes())
    code = {"f": 5126, "u2": 5123, "u4": 5125}["f" if a.dtype.kind == "f" else "u%d" % a.dtype.itemsize]
    out = {"bufferView": len(views) - 1, "componentType": code, "count": len(a), "type": kind}
    if bounds:
        out |= {"min": [float(q) for q in a.min(0)], "max": [float(q) for q in a.max(0)]}
    if normal:
        out["normalized"] = True
    accessors.append(out)
    return len(accessors) - 1


def look(paint):
    for k, q in enumerate(looks):
        if q["name"] == paint["name"]:
            return k
    looks.append(paint)
    return len(looks) - 1


mine = {"Hall_Cloth": (0.95, 0.0), "Hall_Wood": (0.72, 0.0), "Hall_Stone": (0.88, 0.0), "Hall_Iron": (0.55, 0.55), "Hall_Glaze": (0.26, 0.0), "Hall_Brass": (0.36, 0.95), "Hall_Embers": (0.9, 0.0)}


def write(name, parts):
    P = []
    for paint, attributes, faces in parts:
        P.append({"attributes": {q: store(a, "VEC%d" % a.shape[1], q == "POSITION", q == "COLOR_0" and a.dtype.kind == "u") for q, a in attributes.items()}, "indices": store(faces.astype("<u4") if len(attributes["POSITION"]) > 65535 else faces.astype("<u2"), "SCALAR", index=True), "material": look(paint)})
    meshes.append({"name": name, "primitives": P})
    nodes.append({"name": name, "mesh": len(meshes) - 1})


ALL = []
for name, x, y, d, turn in [
    ("House_mara_bed", -3.75, 0.0, 7.72, math.pi), ("House_mara_bed_head", -3.75, 0.0, 7.72, math.pi), ("House_mara_trunk", -3.75, 0.0, 6.35, 0.04),
    ("House_side_table", -2.72, 0.0, 8.48, 0.1), ("House_book_settle", -2.76, 0.565, 8.50, 0.5), ("House_mug_mara", -2.62, 0.562, 8.38, 2.2),
    ("House_mara_chair", 1.75, 0.0, 7.55, None), ("House_wool_basket", 1.20, 0.0, 8.05, 0.4), ("House_bookcase", KX, 0.0, KD, math.pi / 2), ("House_woodbox", 4.42, 0.0, 7.35, math.pi / 2),
]:
    if turn is None:  # Its back away from the stove and a little towards the wall.
        turn = math.atan2(-1.0, 0.25) if back(name, 0.8) > 0 else math.atan2(1.0, -0.25)
    parts = []
    for paint, a, f in shape_of(name):
        p, q = place(a["POSITION"].astype(float), a["NORMAL"].astype(float), x, y, d, turn)
        parts.append((paint, a | {"POSITION": p.astype("<f4"), "NORMAL": q.astype("<f4")}, f))
    ALL.append((name.replace("House_", "Hall_House_"), parts))
for name, paints in MADE.items():
    parts = []
    for paint, pieces in paints.items():
        first = np.cumsum([0] + [len(p[0]) for p in pieces[:-1]])
        P, N, C = (np.concatenate([p[k] for p in pieces]) for k in range(3))
        rough, metal = mine[paint]
        its = {"name": paint, "doubleSided": True, "pbrMetallicRoughness": {"roughnessFactor": rough, "metallicFactor": metal}}
        if paint == "Hall_Embers":
            its["emissiveFactor"] = [1.0, 0.30, 0.05]
        parts.append((its, {"POSITION": P.astype("<f4"), "NORMAL": N.astype("<f4"), "COLOR_0": np.round(np.clip(C, 0, 1) * 65535).astype("<u2")}, np.concatenate([p[3] + k for p, k in zip(pieces, first)]).ravel()))
    ALL.append((name, parts))
# The shade the house had baked into them was that of their old places. What stands together shades each other.
for group in [("Hall_House_mara_bed", "Hall_House_mara_bed_head", "Hall_Blanket"), ("Hall_House_mara_trunk",), ("Hall_House_side_table", "Hall_House_book_settle", "Hall_House_mug_mara"), ("Hall_House_mara_chair",), ("Hall_House_wool_basket",), ("Hall_House_bookcase", "Hall_Books"), ("Hall_House_woodbox", "Hall_Logs")]:
    its = [q for name, parts in ALL if name in group for q in parts]
    solid = np.concatenate([a["POSITION"][f.reshape(-1, 3).astype(int)] for _, a, f in its]).astype(float)
    for _, a, _ in its:
        c = a["COLOR_0"].astype(float) / (1 if a["COLOR_0"].dtype.kind == "f" else np.iinfo(a["COLOR_0"].dtype).max)
        c[:, 3] = OPEN * (0.32 + 0.68 * np.clip(opened(a["POSITION"].astype(float), a["NORMAL"].astype(float), solid) * 1.12, 0, 1))
        a["COLOR_0"] = np.round(np.clip(c, 0, 1) * 65535).astype("<u2")
for name, parts in ALL:
    write(name, parts)
while len(data) % 4:
    data.append(0)
text = json.dumps({"asset": {"version": "2.0", "generator": "blender/tent_hall.py"}, "scene": 0, "scenes": [{"nodes": list(range(len(nodes)))}], "nodes": nodes, "meshes": meshes, "materials": looks, "accessors": accessors, "bufferViews": views, "buffers": [{"byteLength": len(data)}]}).encode()
text += b" " * (-len(text) % 4)
(HERE / "assets/things/tent_hall.glb").write_bytes(struct.pack("<4sII", b"glTF", 2, 28 + len(text) + len(data)) + struct.pack("<I4s", len(text), b"JSON") + text + struct.pack("<I4s", len(data), b"BIN\0") + bytes(data))
print("tent_hall.glb", (28 + len(text) + len(data)) // 1024, "KB", len(nodes), "things", sum(accessors[p["indices"]]["count"] for m in meshes for p in m["primitives"]) // 3, "triangles")
