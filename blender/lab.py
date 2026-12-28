"""Note 68: the laboratory under the hill, beside the redwoods. The owner's yes: dashboard 49, docs/plans/lab-1.jpg.

    scripts/rhea-blender blender/lab.py --name "Laboratory" --to <folder> --with blender/lib --with blender/lab --with assets/things/robot.glb --no-pictures --as NAME -- [quick]

Origin: the middle of the hall on its floor. +x runs out of the door (u in docs/plans/lab_ground.py), +y to the left of who comes
out (v), z up. The land makes the pit and the flanks (lab_ground.py); this is all the rest, with the turf on the roof.
How it is lit: no lamp of the game's 24. The glowing surfaces light the rooms here, once, by rays; the light that falls on every
corner is kept in the vertex colours (rgb), how much sky it sees in alpha. painted.wesl shows colour times that light."""
import math, pathlib, sys
import bpy, bmesh
import numpy as np
from mathutils import Matrix, Vector, noise

HERE = pathlib.Path(__file__).resolve().parent
sys.path[:0] = [str(HERE / "lib"), str(pathlib.Path.cwd() / "lib")]
import shade as shading
from slim import slim

words = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else ["out"]
OUT, QUICK, DRY = pathlib.Path(words[0]).resolve(), "quick" in words, "dry" in words
OUT.mkdir(parents=True, exist_ok=True)
bpy.ops.wm.read_factory_settings(use_empty=True)
scene = bpy.context.scene
GRID = 0.30 if QUICK else 0.18  # how close the points lie that hold the light
rng = np.random.default_rng(68)
smooth = lambda a, b, x: (lambda t: t * t * (3 - 2 * t))(np.clip((np.asarray(x, float) - a) / (b - a), 0, 1))


# ---- pictures ----
def fbm(n, cells, octaves=6, seed=0, fall=0.5):
    """A square of soft noise that repeats, about -1 to 1."""
    r, out, tall = np.random.default_rng(seed), np.zeros((n, n)), 1.0
    for _ in range(octaves):
        if cells >= n:
            break
        g = r.uniform(-1, 1, (cells, cells))
        t = np.arange(n) / n * cells
        i = t.astype(int); f = t - i; f = f * f * (3 - 2 * f)
        a, b = i % cells, (i + 1) % cells
        out += tall * ((g[a][:, a] * (1 - f) + g[a][:, b] * f) * (1 - f[:, None]) + (g[b][:, a] * (1 - f) + g[b][:, b] * f) * f[:, None])
        cells, tall = cells * 2, tall * fall
    return out


def picture(name, rgb, data=False):
    h, w = rgb.shape[:2]
    im = bpy.data.images.new(name, w, h, alpha=False)
    if data:
        im.colorspace_settings.name = "Non-Color"
    else:
        rgb = np.where(rgb <= 0.0031308, rgb * 12.92, 1.055 * np.clip(rgb, 0, 1) ** (1 / 2.4) - 0.055)
    im.pixels.foreach_set(np.concatenate([np.clip(rgb, 0, 1), np.ones((h, w, 1))], -1).astype(np.float32).ravel())
    im.filepath_raw, im.file_format = str(OUT / f"{name}.png"), "PNG"
    im.save()
    return im


def bumps(high, metres):
    n = high.shape[0]
    gx = (np.roll(high, -1, 1) - np.roll(high, 1, 1)) / (2 * metres / n)
    gy = (np.roll(high, -1, 0) - np.roll(high, 1, 0)) / (2 * metres / n)
    v = np.stack([-gx, -gy, np.ones_like(gx)], -1)
    return v / np.linalg.norm(v, axis=-1, keepdims=True) * 0.5 + 0.5


def paint(name, colour=(1, 1, 1), rough=0.8, metal=0.0, image=None, normal=None, glow=0.0, alpha=1.0):
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    n, l = m.node_tree.nodes, m.node_tree.links
    b = next(k for k in n if k.type == "BSDF_PRINCIPLED")
    b.inputs["Base Color"].default_value = (*colour, 1)
    b.inputs["Roughness"].default_value, b.inputs["Metallic"].default_value, b.inputs["Alpha"].default_value = rough, metal, alpha
    if image:
        t = n.new("ShaderNodeTexImage"); t.image = image
        l.new(t.outputs[0], b.inputs["Base Color"])
    if normal:
        t, k = n.new("ShaderNodeTexImage"), n.new("ShaderNodeNormalMap"); t.image = normal
        l.new(t.outputs[0], k.inputs["Color"]); l.new(k.outputs[0], b.inputs["Normal"])
    if glow and image:
        l.new(t.outputs[0], b.inputs["Emission Color"])
        b.inputs["Emission Strength"].default_value = glow
    elif glow:
        b.inputs["Emission Color"].default_value, b.inputs["Emission Strength"].default_value = (*colour, 1), glow
    return m


print("STEP 1 of 7: pictures", flush=True)
PX = 512 if QUICK else 1024
X, Y = np.meshgrid((np.arange(PX) + 0.5) / PX, (np.arange(PX) + 0.5) / PX)
line = lambda t, at, w: np.exp(-((np.abs(np.mod(t - at + 0.5, 1) - 0.5) / w) ** 2))
# Concrete, 2.4 m to the picture: cast against boards 15 cm wide lying across, in sheets 2.4 by 1.2, with four holes where the ties were.
board = np.floor(Y * 16)
own = np.random.default_rng(1).uniform(-1, 1, 16)[board.astype(int) % 16]
veins = fbm(PX, 4, 8, 2)
grain = np.stack([np.interp(np.arange(PX), np.linspace(0, PX, 65), np.append(k, k[0])) for k in np.random.default_rng(3).uniform(-1, 1, (PX, 64))])
stain, pores = fbm(PX, 3, 7, 4, 0.55), fbm(PX, 90, 3, 5)
gap = np.clip(line(Y * 16, 0, 0.045), 0, 1)
joint = np.maximum(line(Y * 2, 0, 0.006), line(X, 0, 0.003))
holes = np.zeros((PX, PX))
for hx in (0.2, 0.8):
    for hy in (0.125, 0.375, 0.625, 0.875):
        holes = np.maximum(holes, 1 - smooth(0.0045, 0.0065, np.hypot(X - hx, Y - hy)))
tears = np.clip(fbm(PX, 40, 2, 6) * smooth(0.1, 0.6, fbm(PX, 5, 3, 7)), 0, 1)
tone = 0.27 * (1 + 0.10 * own + 0.17 * stain + 0.05 * grain + 0.06 * pores - 0.20 * gap - 0.45 * joint - 0.75 * holes) - 0.05 * smooth(0.55, 0.95, pores)
warm = smooth(-0.6, 0.9, veins)[..., None]
CONCRETE = picture("lab_concrete", tone[..., None] * (np.array([1.02, 0.99, 0.94]) * (1 - warm) + np.array([0.97, 0.98, 0.98]) * warm))
CONCRETE_N = picture("lab_concrete_bumps", bumps(0.0013 * own - 0.0016 * gap - 0.006 * joint - 0.016 * holes + 0.0007 * grain + 0.0012 * stain - 0.0018 * smooth(0.55, 0.95, pores), 2.4), True)
# The floor, 3 m to the picture: poured resin, grey, polished by feet, faint clouds and scuffs.
cloud, dust = fbm(PX, 3, 7, 8), fbm(PX, 120, 2, 9)
scuff = np.zeros((PX, PX))
r = np.random.default_rng(10)
for _ in range(60):
    a, cx, cy, L = r.uniform(0, 3.14), r.random(), r.random(), r.uniform(0.01, 0.05)
    dx, dy = np.mod(X - cx + 0.5, 1) - 0.5, np.mod(Y - cy + 0.5, 1) - 0.5
    s, t = dx * math.cos(a) + dy * math.sin(a), -dx * math.sin(a) + dy * math.cos(a) + (dx**2) * 2
    scuff = np.maximum(scuff, r.uniform(0.2, 0.8) * np.exp(-((t / 0.0013) ** 2)) * (1 - smooth(L * 0.6, L, np.abs(s))))
FLOOR_ = picture("lab_floor", (0.105 * (1 + 0.16 * cloud + 0.05 * dust + 0.35 * scuff))[..., None] * np.array([0.96, 1.0, 1.04]))
# White tiles of the portal room, one to the picture: 87 cm, enamelled, an edge and a dark seam.
edge = np.minimum(np.minimum(X, 1 - X), np.minimum(Y, 1 - Y)) * 0.87
seam, rim = 1 - smooth(0.004, 0.0065, edge), smooth(0.006, 0.016, edge)
TILE = picture("lab_tile", ((0.76 * (1 + 0.018 * fbm(PX, 3, 5, 11) - 0.05 * (1 - rim))) * (1 - seam) + 0.035 * seam)[..., None] * np.array([0.985, 1.0, 1.01]))
TILE_N = picture("lab_tile_bumps", bumps(0.003 * rim - 0.004 * seam + 0.00025 * fbm(PX, 6, 3, 12), 0.87), True)

SCREENS = bpy.data.images.load(str(pathlib.Path(__file__).resolve().parent / "lab" / "screens.png"))  # from lab/screens.py
SCREENS.pack()

M = {
    "Lab_Concrete": paint("Lab_Concrete", rough=0.86, image=CONCRETE, normal=CONCRETE_N), "Lab_Floor": paint("Lab_Floor", rough=0.34, image=FLOOR_),
    "Lab_Portal_Wall": paint("Lab_Portal_Wall", rough=0.38, image=TILE, normal=TILE_N), "Lab_White": paint("Lab_White", (0.70, 0.71, 0.72), 0.36),
    "Lab_Dark": paint("Lab_Dark", (0.030, 0.034, 0.038), 0.42), "Lab_Steel": paint("Lab_Steel", (0.40, 0.41, 0.43), 0.34, 0.9),
    "Lab_Glow_Cyan": paint("Lab_Glow_Cyan", (0.16, 0.78, 1.0), glow=9), "Lab_Glow_Warm": paint("Lab_Glow_Warm", (1.0, 0.72, 0.42), glow=7),
    "Lab_Glow_Soft": paint("Lab_Glow_Soft", (1.0, 0.91, 0.78), glow=5.0), "Lab_Glow_Work": paint("Lab_Glow_Work", (1.0, 0.93, 0.82), glow=11.0), "Lab_Glow_Amber": paint("Lab_Glow_Amber", (1.0, 0.38, 0.06), glow=9),
    "Lab_Screen": paint("Lab_Screen", rough=0.25, image=SCREENS, glow=5.0), "Lab_Pane": paint("Lab_Pane", (0.55, 0.70, 0.70), 0.03, alpha=0.16),
    "Lab_Turf": paint("Lab_Turf", (0.06, 0.09, 0.03), 1.0), "Lab_Board": paint("Lab_Board", (0.13, 0.15, 0.16), 0.6), "Lab_Cloth": paint("Lab_Cloth", (0.62, 0.62, 0.58), 0.9), "Lab_Orange": paint("Lab_Orange", (0.62, 0.17, 0.03), 0.5), "Leaf_Ivy": paint("Leaf_Ivy", (0.045, 0.085, 0.030), 0.6), "Lab_Stem": paint("Lab_Stem", (0.10, 0.065, 0.04), 0.9),
}


# ---- shapes ----
class Part:
    """One object. Every face has points of its own at sharp edges, so that light and shade do not run round a corner."""

    rounds = 2 if QUICK else 3  # flat strips to a rounded edge

    def __init__(self, name):
        self.name, self.p, self.f, self.uv, self.m, self.sm, self.slots, self.n = name, [], [], [], [], [], [], 0

    def add(self, points, faces, kind, uv=None, soft=False):
        points = np.asarray(points, float).reshape(-1, 3)
        if kind not in self.slots:
            self.slots.append(kind)
        self.p.append(points)
        faces = [tuple(int(i) + self.n for i in f) for f in faces]
        self.f += faces
        self.m += [self.slots.index(kind)] * len(faces)
        self.sm += [soft] * len(faces)
        self.uv.append(np.zeros((len(points), 2)) if uv is None else np.asarray(uv, float).reshape(-1, 2))
        self.n += len(points)

    def sheet(self, at, eu, ev, kind, scale=2.4, off=(0, 0), grid=None, hole=None, tiles=None):
        """A flat piece from `at` along `eu` and `ev`, seen from the side of their cross product. `hole(p)`: which faces are left out."""
        at, eu, ev = (np.array(k, float) for k in (at, eu, ev))
        lu, lv, g = np.linalg.norm(eu), np.linalg.norm(ev), grid or GRID
        nu, nv = max(1, math.ceil(lu / g)), max(1, math.ceil(lv / g))
        s, t = np.meshgrid(np.linspace(0, 1, nu + 1), np.linspace(0, 1, nv + 1), indexing="ij")
        p = at + s[..., None] * eu + t[..., None] * ev
        uv = np.stack([s * tiles[0], t * tiles[1]], -1) if tiles else np.stack([s * lu / scale + off[0], t * lv / scale + off[1]], -1)
        k = np.arange((nu + 1) * (nv + 1)).reshape(nu + 1, nv + 1)
        f = np.stack([k[:-1, :-1], k[1:, :-1], k[1:, 1:], k[:-1, 1:]], -1).reshape(-1, 4)
        if hole is not None:
            f = f[~hole(p.reshape(-1, 3)[f].mean(1))]
        self.add(p, f, kind, uv)

    def box(self, lo, hi, kind, scale=2.4, grid=None, skip="", edge=0.0):
        """`skip`: sides nobody sees, of x X y Y z Z (small is the lower)."""
        (a, b, c), (d, e, f) = lo, hi
        if edge:
            return self.round_box(lo, hi, kind, edge)
        L = {"x": ((a, e, c), (0, b - e, 0), (0, 0, f - c)), "X": ((d, b, c), (0, e - b, 0), (0, 0, f - c)), "y": ((a, b, c), (d - a, 0, 0), (0, 0, f - c)), "Y": ((d, e, c), (a - d, 0, 0), (0, 0, f - c)),
             "z": ((a, e, c), (d - a, 0, 0), (0, b - e, 0)), "Z": ((a, b, f), (d - a, 0, 0), (0, e - b, 0))}
        for k, (at, eu, ev) in L.items():
            if k not in skip:
                self.sheet(at, eu, ev, kind, scale, (at[0] * 0.37 + at[1] / scale, at[2] / scale), grid)

    def round_box(self, lo, hi, kind, edge, turn=None, at=(0, 0, 0)):
        b = bmesh.new()
        bmesh.ops.create_cube(b, size=1)
        lo, hi = np.array(lo, float), np.array(hi, float)
        for v in b.verts:
            v.co = Vector((lo + hi) / 2 + np.array(v.co) * (hi - lo))
        bmesh.ops.bevel(b, geom=b.edges[:], offset=edge, segments=self.rounds, affect="EDGES", profile=0.5)
        b.verts.index_update()
        p = np.array([v.co for v in b.verts]); f = [[v.index for v in q.verts] for q in b.faces]
        b.free()
        if turn is not None:
            p = p @ np.array(turn.to_3x3()).T
        self.add(p + np.array(at), f, kind, soft=True)

    def spun(self, profile, kind, n=64, at=(0, 0, 0), arc=(0, 2 * math.pi), turn=None, soft=True, uv=None):
        a = np.linspace(*arc, n + 1)
        prof = np.array(profile, float)
        p = np.stack([np.outer(prof[:, 0], np.cos(a)), np.outer(prof[:, 0], np.sin(a)), np.outer(prof[:, 1], np.ones(n + 1))], -1).reshape(-1, 3)
        if turn is not None:
            p = p @ np.array(turn.to_3x3()).T
        k = np.arange(len(prof) * (n + 1)).reshape(len(prof), n + 1)
        far = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(prof, axis=0), axis=1))])
        U = np.stack([np.outer(np.ones(len(prof)), a * max(prof[:, 0].max(), 0.01)), np.outer(far, np.ones(n + 1))], -1).reshape(-1, 2) / 2.4
        self.add(p + np.array(at), np.stack([k[:-1, :-1], k[:-1, 1:], k[1:, 1:], k[1:, :-1]], -1).reshape(-1, 4), kind, U, soft)

    def rod(self, a, b, r, kind, r2=None, n=14, soft=True):
        a, b = Vector(a), Vector(b)
        r2 = r if r2 is None else r2
        L = (b - a).length
        self.spun([(0.0005, 0), (r * 0.9, 0), (r, r * 0.12), (r2, L - r2 * 0.12), (r2 * 0.9, L), (0.0005, L)], kind, n, a, turn=(b - a).to_track_quat("Z", "Y").to_matrix(), soft=soft)

    def done(self):
        me = bpy.data.meshes.new(self.name)
        me.from_pydata(np.concatenate(self.p).tolist(), [], self.f)
        for s in self.slots:
            me.materials.append(M[s])
        me.polygons.foreach_set("material_index", self.m)
        me.polygons.foreach_set("use_smooth", self.sm)
        at = np.zeros(len(me.loops), np.int32)
        me.loops.foreach_get("vertex_index", at)
        me.uv_layers.new(name="UVMap").data.foreach_set("uv", np.concatenate(self.uv)[at].astype(np.float32).ravel())
        me.color_attributes.new("Color", "FLOAT_COLOR", "POINT").data.foreach_set("color", np.ones(len(me.vertices) * 4, np.float32))
        me.color_attributes.active_color = me.color_attributes[0]
        o = bpy.data.objects.new(self.name, me)
        scene.collection.objects.link(o)
        return o


HALL, WHITE_HIGH = 2.70, 2.65  # heights of the ceilings
X0, X1, Y1 = -6.0, 5.9, 9.0  # the hall inside; its walls are 70 cm thick
A, C, B, D = -5.70, 3.00, 3.60, 8.70  # the white room: x from A to C, y from B to D, open towards the hall at B
EYES = ((-1.5, 0.0, 1.5), (-1.0, 5.75, 1.0), (-1.0, -5.2, 1.0))
R, Z0 = 1.75, 1.35  # the round door
inside_eye = lambda p: np.any([np.hypot(p[:, 0] - a, p[:, 1] - b) < r for a, b, r in EYES], axis=0)
SEG = 48 if QUICK else 96


def roof(x, y):
    """The turf over it all: level with the flanks' top at the edges, a low hill in the middle, straight at the front."""
    q = ((np.abs(np.asarray(x) + 1.2) / 6.6) ** 2.6 + (np.abs(np.asarray(y)) / 10.4) ** 2.6) ** (1 / 2.6)
    return 2.83 + 0.98 * smooth(1.0, 0.30, q) + 0.26 * smooth(4.2, 6.3, x) * (1 - smooth(9.0, 9.9, np.abs(y)))


print("STEP 2 of 7: hall and front", flush=True)
hall = Part("Lab_Hall")
hall.sheet((X0, -Y1, 0), (X1 + 0.75 - X0, 0, 0), (0, 2 * Y1, 0), "Lab_Floor", 3.0, hole=lambda p: ((p[:, 0] > A) & (p[:, 0] < C) & (p[:, 1] > B + 0.05) & (p[:, 1] < D)) | ((p[:, 0] > X1) & (np.abs(p[:, 1]) > 1.9)))


def pierced(part, z, y0, y1, x0, x1, kind, scale, tiles=None, cut=None):
    """A ceiling with its round eyes cut clean: a fan of faces between each circle and a square round it, sheets for the rest."""
    here = [(a, b, r) for a, b, r in EYES if x0 < a < x1 and y0 < b < y1]
    box_ = [(a - r - 0.25, a + r + 0.25, b - r - 0.25, b + r + 0.25) for a, b, r in here]
    all__ = box_ + ([cut] if cut else [])
    xs = sorted({x0, x1, *(v for q in all__ for v in q[:2])}); ys = sorted({y0, y1, *(v for q in all__ for v in q[2:])})
    uv = lambda p: (np.stack([(p[:, 0] - x0) / (x1 - x0) * tiles[0], (p[:, 1] - y0) / (y1 - y0) * tiles[1]], -1) if tiles else p[:, :2] / scale)
    for a, c in zip(xs, xs[1:]):
        for b, d in zip(ys, ys[1:]):
            m = ((a + c) / 2, (b + d) / 2)
            if any(q[0] < m[0] < q[1] and q[2] < m[1] < q[3] for q in box_ + ([cut] if cut else [])):
                continue
            nx, ny = max(1, math.ceil((c - a) / GRID)), max(1, math.ceil((d - b) / GRID))
            s, t = np.meshgrid(np.linspace(a, c, nx + 1), np.linspace(b, d, ny + 1), indexing="ij")
            k = np.arange(s.size).reshape(s.shape)
            p = np.stack([s, t, np.full(s.shape, z)], -1).reshape(-1, 3)
            part.add(p, np.stack([k[:-1, :-1], k[:-1, 1:], k[1:, 1:], k[1:, :-1]], -1).reshape(-1, 4), kind, uv(p))
    for (a, b, r), (qx0, qx1, qy0, qy1) in zip(here, box_):
        w = np.linspace(0, 2 * np.pi, SEG + 1)
        cs, sn = np.cos(w), np.sin(w)
        far = (r + 0.25) / np.maximum(np.abs(cs), np.abs(sn))
        rows = [np.stack([a + cs * (r + (far - r) * t), b + sn * (r + (far - r) * t), np.full(SEG + 1, z)], -1) for t in (0, 0.5, 1)]
        p = np.concatenate(rows); k = np.arange(3 * (SEG + 1)).reshape(3, -1)
        part.add(p, np.stack([k[:-1, :-1], k[:-1, 1:], k[1:, 1:], k[1:, :-1]], -1).reshape(-1, 4), kind, uv(p))


# Behind the round door, which is higher than the hall, the ceiling steps up.
LOBBY, UP = (4.75, X1, -2.2, 2.2), 3.32
pierced(hall, HALL, -Y1, B, X0, X1, "Lab_Concrete", 2.4, cut=LOBBY)
hall.sheet((LOBBY[0], 2.2, UP), (X1 - LOBBY[0], 0, 0), (0, -4.4, 0), "Lab_Concrete")
hall.sheet((LOBBY[0], -2.2, HALL), (0, 4.4, 0), (0, 0, UP - HALL), "Lab_Concrete")
hall.sheet((LOBBY[0], 2.2, HALL), (X1 - LOBBY[0], 0, 0), (0, 0, UP - HALL), "Lab_Concrete")
hall.sheet((X1, -2.2, HALL), (LOBBY[0] - X1, 0, 0), (0, 0, UP - HALL), "Lab_Concrete")
hall.sheet((C + 0.10, Y1, HALL), (X1 - C - 0.10, 0, 0), (0, B - Y1, 0), "Lab_Concrete")
hall.sheet((X0, -Y1, 0), (0, B + Y1, 0), (0, 0, HALL), "Lab_Concrete", off=(0.1, 0))  # the back
hall.sheet((X1, -Y1, 0), (X0 - X1, 0, 0), (0, 0, HALL), "Lab_Concrete", off=(0.3, 0))
hall.sheet((C + 0.10, Y1, 0), (X1 - C - 0.10, 0, 0), (0, 0, HALL), "Lab_Concrete", off=(0.6, 0))
# The front from within: under and over the slits, and round the door.
F0, F1 = X1, X1 + 0.70
for s in (-1, 1):
    a, b = (3.0, Y1) if s > 0 else (-Y1, -3.0)
    hall.sheet((F0, b, 0), (0, a - b, 0), (0, 0, 1.75), "Lab_Concrete")
    hall.sheet((F0, b, 2.35), (0, a - b, 0), (0, 0, HALL - 2.35), "Lab_Concrete", off=(0, 0.98))
front = Part("Lab_Front")


def round_wall(part, x, high, facing):
    """A wall 6 m wide with the round door in it."""
    w = np.linspace(math.asin(-Z0 / R), math.pi - math.asin(-Z0 / R), SEG + 1)
    cy, cz = R * np.cos(w), Z0 + R * np.sin(w)
    outer = []
    for t in w:
        c, s = math.cos(t), math.sin(t)
        k = min(3.0 / max(abs(c), 1e-6), (high - Z0) / max(s, 1e-6) if s > 0 else 1e9, Z0 / max(-s, 1e-6) if s < 0 else 1e9)
        outer.append((k * c, Z0 + k * s))
    outer = np.array(outer)
    rows = [np.stack([np.full(SEG + 1, x), cy + (outer[:, 0] - cy) * t, cz + (outer[:, 1] - cz) * t], -1) for t in np.linspace(0, 1, 6)]
    p = np.concatenate(rows); k = np.arange(len(p)).reshape(6, -1)
    f = np.stack([k[:-1, :-1], k[1:, :-1], k[1:, 1:], k[:-1, 1:]], -1).reshape(-1, 4)
    part.add(p, f if facing > 0 else f[:, ::-1], "Lab_Concrete", p[:, 1:] / 2.4 + (0.5, 0))
    # The corners the rays from the middle leave open.
    for y in (-3.0, 3.0):
        for z in (0.0, high):
            near = outer[np.argsort(np.hypot(outer[:, 0] - y, outer[:, 1] - z))[:2]]
            t = np.array([(x, y, z), (x, *near[0]), (x, *near[1])])
            n = np.cross(t[1] - t[0], t[2] - t[0])[0]
            if abs(n) > 1e-6:
                part.add(t if n * facing > 0 else t[::-1], [(0, 1, 2)], "Lab_Concrete", (t if n * facing > 0 else t[::-1])[:, 1:] / 2.4 + (0.5, 0))
    return w, cy, cz


round_wall(hall, F0, UP, -1)
w, cy, cz = round_wall(front, F1, 3.95, 1)
k = np.arange(5 * (SEG + 1)).reshape(5, -1)
reveal = np.concatenate([np.stack([np.full(SEG + 1, x), cy, cz], -1) for x in np.linspace(F0, F1, 5)])
front.add(reveal, np.stack([k[:-1, :-1], k[1:, :-1], k[1:, 1:], k[:-1, 1:]], -1).reshape(-1, 4), "Lab_Dark", np.stack([np.tile(w * R, 5), reveal[:, 0]], -1) / 2.4, True)
tubes = lambda part, x, rad, t, kind, lo=None: part.add(
    np.concatenate([np.stack([x + t * np.cos(b) * np.ones(SEG + 1), (rad + t * math.sin(b)) * np.cos(w), Z0 + (rad + t * math.sin(b)) * np.sin(w)], -1) for b in np.linspace(0, 2 * np.pi, 11)]),
    (lambda k: np.stack([k[:-1, :-1], k[1:, :-1], k[1:, 1:], k[:-1, 1:]], -1).reshape(-1, 4))(np.arange(11 * (SEG + 1)).reshape(11, -1)), kind, None, True)
tubes(front, F1 + 0.02, R - 0.035, 0.052, "Lab_Glow_Cyan")
tubes(front, F1 + 0.00, R + 0.065, 0.040, "Lab_Steel")
front.box((F1 - 0.05, -1.12, 0.0), (F1 + 0.05, 1.12, 0.022), "Lab_Glow_Cyan", grid=0.5)
front.box((LOBBY[0] - 0.12, -3.0, HALL + 0.05), (F1, 3.0, 3.95), "Lab_Concrete", skip="Xz")  # the raised middle: top, back and cheeks
for s in (-1, 1):
    a, b = (3.0, 9.7) if s > 0 else (-9.7, -3.0)
    end = "y" if s > 0 else "Y"
    front.box((F0, a, 0.9), (F1, b, 1.75), "Lab_Concrete", skip="xz" + end)
    front.box((F0, a, 2.35), (F1, b, 3.05), "Lab_Concrete", skip="x" + end)
    front.box((F0 + 0.30, a, 1.75), (F0 + 0.32, b, 2.35), "Lab_Pane", grid=9, skip="yYzZ")
    for q in range(1, 5):
        y = s * (3.0 + q * 1.26)
        front.round_box((F0 + 0.22, y - 0.04, 1.75), (F0 + 0.40, y + 0.04, 2.35), "Lab_Dark", 0.01)
    # The house's ends, seen where the flank runs out beside the front.
    y = s * 9.7
    front.box((F0, min(y, y - s * 0.12), 1.75), (F1, max(y, y - s * 0.12), 2.35), "Lab_Concrete", skip="xzZ")
    front.box((F0 - 4.5, min(y, y - s * 0.12), 0.9), (F0, max(y, y - s * 0.12), 3.05), "Lab_Concrete", skip="Xz")
    # The walls of the way down: 70 cm, their tops falling towards the meadow, the ends worn round.
    lo, hi = sorted((s * 2.05, s * 2.75))
    n = 24
    x = np.linspace(F1, 12.5, n)
    top = 2.25 - 0.42 * smooth(F1, 12.5, x)
    for y_, sign in ((lo, -1), (hi, 1)):
        rows = np.stack([np.stack([x, np.full(n, y_), z * np.ones(n) if z < 0 else (-0.3 + (top + 0.3) * z)], -1) for z in np.linspace(0, 1, 12)])
        k = np.arange(12 * n).reshape(12, n)
        f = np.stack([k[:-1, :-1], k[:-1, 1:], k[1:, 1:], k[1:, :-1]], -1).reshape(-1, 4)
        front.add(rows, f if sign < 0 else f[:, ::-1], "Lab_Concrete", rows[..., (0, 2)].reshape(-1, 2) / 2.4)
    k = np.arange(2 * n).reshape(2, n)
    front.add(np.concatenate([np.stack([x, np.full(n, y_), top], -1) for y_ in (lo, hi)]), np.stack([k[:-1, :-1], k[:-1, 1:], k[1:, 1:], k[1:, :-1]], -1).reshape(-1, 4), "Lab_Concrete", np.concatenate([np.stack([x, np.full(n, y_)], -1) for y_ in (lo, hi)]) / 2.4)
    front.sheet((12.5, lo, -0.3), (0, hi - lo, 0), (0, 0, top[-1] + 0.3), "Lab_Concrete")
    for q in range(6):  # lights low in the walls, stepping up with the way
        x_ = 7.15 + q * 0.90
        z_ = 0.36 + (x_ - 6.4) / 6.0 * 1.40
        a_, b_ = sorted((s * 2.045, s * 2.10))
        front.box((x_, a_, z_), (x_ + 0.42, b_, z_ + 0.055), "Lab_Glow_Warm", grid=1, skip="Y" if s > 0 else "y")
# The way down: ribs across, so that wet feet hold; and a drain before the door.
n = 60 if QUICK else 150
x = np.linspace(F1 + 0.05, 12.6, n)
z = np.interp(x, [6.65, 6.9, 12.4, 12.6], [0.0, 0.02, 1.40, 1.41]) + 0.006 * np.sign(np.sin(x * 2 * np.pi / 0.30))
ys = np.linspace(-2.06, 2.06, 16)
rows = np.stack([np.stack([x, np.full(n, y), z], -1) for y in ys]); k = np.arange(16 * n).reshape(16, n)
front.add(rows, np.stack([k[:-1, :-1], k[:-1, 1:], k[1:, 1:], k[1:, :-1]], -1).reshape(-1, 4), "Lab_Concrete", rows[..., :2].reshape(-1, 2) / 2.4)
front.round_box((12.55, -2.75, 0.85), (13.05, 2.75, 1.412), "Lab_Concrete", 0.02)  # its sill in the meadow
front.box((F1 + 0.02, -1.9, -0.02), (F1 + 0.16, 1.9, 0.012), "Lab_Dark", grid=0.6)

print("STEP 3 of 7: the white room and the eyes", flush=True)
white = Part("Lab_White_Room")
TX, TY, TZ = 10, 6, 3  # whole tiles along, across and up
P_ = "Lab_Portal_Wall"
white.sheet((A, B, 0.004), (C - A, 0, 0), (0, D - B, 0), P_, tiles=(TX, TY))
pierced(white, WHITE_HIGH, B, D, A, C, P_, 0.87, tiles=(TX, TY))
white.sheet((A, B, 0), (0, D - B, 0), (0, 0, WHITE_HIGH), P_, tiles=(TY, TZ))   # blue looks along +x
white.sheet((C, D, 0), (0, B - D, 0), (0, 0, WHITE_HIGH), P_, tiles=(TY, TZ))   # orange looks along -x
white.sheet((A, D, 0), (C - A, 0, 0), (0, 0, WHITE_HIGH), P_, tiles=(TX, TZ))
white.box((C, B, 0), (C + 0.10, Y1, HALL), "Lab_White", skip="xzZY", grid=0.4)  # the cheek between it and the corner by the window
white.box((A - 0.30, B, 0), (A, B + 0.05, HALL), "Lab_White", skip="zZxX")
white.box((A, B, WHITE_HIGH), (C + 0.10, B + 0.08, HALL + 0.001), "Lab_White", skip="xXZ", grid=0.4)
for x_ in (A + 0.02, C - 0.06):  # its edge towards the hall is a line of light
    white.box((x_, B - 0.012, 0.004), (x_ + 0.04, B + 0.004, WHITE_HIGH), "Lab_Glow_Soft", skip="zZ", grid=0.6)
white.box((A + 0.02, B - 0.012, WHITE_HIGH - 0.02), (C - 0.02, B + 0.004, WHITE_HIGH + 0.02), "Lab_Glow_Soft", grid=0.6)
eyes = Part("Lab_Eyes")
for a, b, r_ in EYES:
    low, top = (WHITE_HIGH if b > B else HALL), float(roof(a, b))
    eyes.spun([(r_, low), (r_, (low + top) / 2), (r_, top + 0.17)][::-1], "Lab_White", SEG, (a, b, 0))
    eyes.spun([(r_ - 0.004, low + 0.10), (r_ - 0.03, low + 0.115), (r_ - 0.03, low + 0.165), (r_ - 0.004, low + 0.18)][::-1], "Lab_Glow_Soft", SEG, (a, b, 0))
    eyes.spun([(r_, top + 0.17), (r_ + 0.05, top + 0.19), (r_ + 0.20, top + 0.19), (r_ + 0.24, top + 0.15), (r_ + 0.24, top - 0.4)][::-1], "Lab_Concrete", SEG, (a, b, 0))
    t = np.linspace(0, np.pi / 2 - 0.01, 6 if QUICK else 12)
    eyes.spun(np.stack([(r_ + 0.03) * np.cos(t), top + 0.185 + r_ * 0.34 * np.sin(t)], -1), "Lab_Pane", SEG, (a, b, 0))
    eyes.spun([(r_ + 0.06, top + 0.18), (r_ + 0.06, top + 0.215), (r_ - 0.01, top + 0.225), (r_ - 0.01, top + 0.19)], "Lab_Steel", SEG, (a, b, 0))

print("STEP 4 of 7: what stands in it", flush=True)
gear = Part("Lab_Gear")
GAP, BX = 1.15, -5.40
for i in range(6):  # the bays' cheeks
    y = -4.4 + (i - 2.5) * GAP
    gear.round_box((-5.995, y - 0.045, 0), (BX + 0.28, y + 0.045, 2.25), "Lab_White", 0.018)
    gear.round_box((BX + 0.279, y - 0.012, 0.12), (BX + 0.284, y + 0.012, 2.13), "Lab_Glow_Cyan", 0.002)
gear.round_box((-5.995, -4.4 - 2.5 * GAP - 0.045, 2.25), (BX + 0.28, -4.4 + 2.5 * GAP + 0.045, 2.34), "Lab_White", 0.018)
for i in range(5):
    y = -4.4 + (i - 2) * GAP
    gear.box((-5.95, y - GAP / 2 + 0.045, 0), (-5.90, y + GAP / 2 - 0.045, 2.25), "Lab_Dark", grid=0.25, skip="xyYzZ")
    for s in (-1, 1):  # ribs, and cables that come down behind the shoulders
        gear.round_box((-5.90, y + s * 0.36 - 0.03, 0.10), (-5.87, y + s * 0.36 + 0.03, 2.10), "Lab_Steel", 0.008)
        cable = [(-5.86 + 0.05 * math.sin(t * 3.1), y + s * (0.20 + 0.05 * math.sin(t * 6.2)), 2.20 - t * 0.75) for t in np.linspace(0, 1, 10)]
        for p, q in zip(cable, cable[1:]):
            gear.rod(p, q, 0.011, "Lab_Dark", n=7)
    gear.round_box((-5.90, y - 0.13, 1.28), (-5.84, y + 0.13, 1.56), "Lab_Steel", 0.02)
    gear.round_box((-5.842, y - 0.05, 1.40), (-5.836, y + 0.05, 1.42), "Lab_Glow_Amber", 0.002)
    gear.round_box((-5.90, y - 0.30, 2.06), (-5.885, y + 0.30, 2.10), "Lab_Glow_Cyan", 0.004)
    gear.spun([(0.375, 0.001), (0.375, 0.022), (0.405, 0.022), (0.405, 0.001)][::-1], "Lab_Glow_Cyan", 56, (BX, y, 0))
    gear.spun([(0.36, 0.001), (0.36, 0.030), (0.375, 0.030), (0.375, 0.001)][::-1], "Lab_Steel", 56, (BX, y, 0))
    gear.spun([(0.0005, 0.012), (0.36, 0.012)][::-1], "Lab_Dark", 56, (BX, y, 0), soft=False)
for (x_, y_), kind in (((1.2, -0.3), "Lab_Glow_Amber"), ((1.2, -3.2), "Lab_Glow_Cyan")):
    prof = np.array([(0.31, 0.0), (0.31, 0.02), (0.27, 0.06), (0.225, 0.20), (0.20, 0.45), (0.215, 0.68), (0.26, 0.86), (0.295, 0.915), (0.300, 0.93), (0.295, 0.945), (0.285, 0.95)])
    gear.spun(prof, "Lab_White", 56, (x_, y_, 0))
    gear.spun([(0.285, 0.95), (0.285, 0.962), (0.250, 0.962), (0.250, 0.95)], kind, 56, (x_, y_, 0))
    gear.spun([(0.250, 0.952), (0.0005, 0.940)], "Lab_Dark", 56, (x_, y_, 0))
    gear.spun([(0.312, 0.012), (0.330, 0.012), (0.330, 0.001)][::-1], kind, 56, (x_, y_, 0))
    for q in range(3):  # three short claws that hold what floats there
        a = q * 2.0944 + 0.5
        p = np.array([(math.cos(a) * r_, math.sin(a) * r_, z_) for r_, z_ in ((0.21, 0.95), (0.235, 1.00), (0.205, 1.045))]) + (x_, y_, 0)
        gear.rod(p[0], p[1], 0.010, "Lab_Steel", 0.008); gear.rod(p[1], p[2], 0.008, "Lab_Steel", 0.004)
# The bench along the south end: screens, a lamp arm, tools, a stool.
gear.round_box((1.35, -7.80, 0.86), (4.65, -7.02, 0.91), "Lab_White", 0.014)
for x_ in (1.55, 4.45):
    gear.round_box((x_ - 0.03, -7.72, 0), (x_ + 0.03, -7.10, 0.86), "Lab_Dark", 0.012)
gear.round_box((1.58, -7.74, 0.45), (4.42, -7.71, 0.80), "Lab_Steel", 0.008)
for i, (x_, w_, h_, t) in enumerate(((3.80, 0.66, 0.40, -0.22), (2.88, 0.84, 0.48, 0.0), (2.05, 0.66, 0.40, 0.18))):
    q = Matrix.Rotation(t, 4, "Z")
    gear.round_box((-w_ / 2, -0.014, 0), (w_ / 2, 0.014, h_), "Lab_Dark", 0.008, q, (x_, -7.60, 1.03))
    face = np.array([(sx * (w_ / 2 - 0.014), 0.0150, z_) for sx, z_ in ((1, 0.014), (-1, 0.014), (-1, h_ - 0.014), (1, h_ - 0.014))])
    gear.add([q @ Vector(k_) + Vector((x_, -7.60, 1.03)) for k_ in face], [(0, 1, 2, 3)], "Lab_Screen", np.array([(i, 0), (i + 1, 0), (i + 1, 1), (i, 1)]) / (3, 1))
    gear.rod((x_, -7.62, 0.91), (x_, -7.62, 1.12), 0.016, "Lab_Steel"); gear.round_box((x_ - 0.11, -7.70, 0.91), (x_ + 0.11, -7.54, 0.918), "Lab_Steel", 0.003)
gear.round_box((2.62, -7.36, 0.91), (3.10, -7.20, 0.925), "Lab_Dark", 0.005)
for i in range(14):
    x_, y_ = rng.uniform(3.3, 4.5), rng.uniform(-7.35, -7.10)
    t = rng.uniform(0, 3.14); L = rng.uniform(0.04, 0.10)
    gear.rod((x_ - math.cos(t) * L, y_ - math.sin(t) * L * 0.6, 0.918), (x_ + math.cos(t) * L, y_ + math.sin(t) * L * 0.6, 0.918), rng.uniform(0.004, 0.009), ("Lab_Steel", "Lab_Dark", "Lab_White")[i % 3], n=8)
gear.spun([(0.0005, 0.60), (0.17, 0.60), (0.185, 0.585), (0.18, 0.56), (0.05, 0.54), (0.026, 0.52), (0.026, 0.05), (0.21, 0.02), (0.22, 0.0)][::-1], "Lab_Dark", 36, (2.9, -6.55, 0))
# A long lamp over it, on two thin rods: its light lies on the bench.
gear.round_box((1.60, -7.46, 1.93), (4.40, -7.34, 1.975), "Lab_Dark", 0.010)
gear.box((1.63, -7.435, 1.924), (4.37, -7.365, 1.931), "Lab_Glow_Soft", skip="Z", grid=0.5)
for x_ in (2.0, 4.0):
    gear.rod((x_, -7.40, 1.97), (x_, -7.40, HALL), 0.006, "Lab_Steel", n=8)
# Light along the ceiling: three long lines and one across, sunk into the concrete.
for x_ in (-4.1, 1.0, 3.6):
    gear.box((x_ - 0.05, -8.4, HALL - 0.012), (x_ + 0.05, 2.9, HALL + 0.002), "Lab_Glow_Soft", skip="Z", grid=0.6)
for y_, x0, x1 in ((4.25, A + 0.6, C - 0.6), (8.25, A + 0.6, C - 0.6)):  # and over the white room, off the free patch
    gear.box((x0, y_ - 0.04, WHITE_HIGH - 0.010), (x1, y_ + 0.04, WHITE_HIGH + 0.002), "Lab_Glow_Soft", skip="Z", grid=0.6)

gear.rounds = 1
# What tells of work: lockers beside the bays, a tray of cables under the ceiling, and a robot half taken apart.
def tube(points, r, kind, n=5):
    p = np.array(points, float)
    along = np.gradient(p, axis=0); along /= np.linalg.norm(along, axis=1)[:, None]
    side = np.cross(along, (0.31, 0.17, 0.93)); side /= np.linalg.norm(side, axis=1)[:, None]
    up = np.cross(along, side); a = np.arange(n + 1) * 2 * np.pi / n
    rings = p[:, None] + r * (np.cos(a)[None, :, None] * side[:, None] + np.sin(a)[None, :, None] * up[:, None])
    k = np.arange(len(p) * (n + 1)).reshape(len(p), n + 1)
    gear.add(rings, np.stack([k[:-1, :-1], k[:-1, 1:], k[1:, 1:], k[1:, :-1]], -1).reshape(-1, 4), kind, soft=True)


LOCK, WIDE, DEEP = 0.78, 0.44, -5.52  # where the row begins, one locker, its front
for i in range(6):
    y = LOCK + i * WIDE
    gear.round_box((-5.995, y - 0.012, 0.09), (DEEP, y + 0.012, 1.98), "Lab_White", 0.004)
gear.round_box((-5.995, LOCK - 0.012, 1.98), (DEEP + 0.025, LOCK + 5 * WIDE + 0.012, 2.01), "Lab_White", 0.006)
gear.round_box((-5.995, LOCK, 0.0), (DEEP - 0.03, LOCK + 5 * WIDE, 0.10), "Lab_Dark", 0.006)
def flat(lo, hi, kind, q, at):
    """The front and the edges of something small on a door."""
    (a, b, c), (d, e, f) = lo, hi
    p = np.array([(d, b, c), (d, e, c), (d, e, f), (d, b, f), (a, b, c), (a, e, c), (a, e, f), (a, b, f)]) @ np.array(q.to_3x3()).T + at
    for f_ in ((0, 1, 2, 3), (4, 0, 3, 7), (1, 5, 6, 2), (3, 2, 6, 7), (4, 5, 1, 0)):
        gear.add(p[list(f_)], [(0, 1, 2, 3)], kind)


for i in range(5):
    y, open_ = LOCK + i * WIDE, i == 3
    # Hinged at its left edge, seen from the hall; one stands open.
    q, hinge = Matrix.Rotation(1.25 if open_ else 0.0, 4, "Z"), (DEEP + 0.002, y + WIDE - 0.014, 0)
    gear.round_box((0, -WIDE + 0.026, 0.105), (0.020, 0, 1.972), "Lab_White", 0.005, q, hinge)
    for z in (1.70, 1.735, 1.77, 1.805):
        flat((0.0195, -WIDE + 0.12, z), (0.0225, -0.10, z + 0.013), "Lab_Dark", q, hinge)
    flat((0.020, -WIDE + 0.050, 0.98), (0.046, -WIDE + 0.068, 1.16), "Lab_Steel", q, hinge)
    flat((0.0195, -WIDE + 0.055, 1.22), (0.0230, -WIDE + 0.063, 1.24), "Lab_Glow_Amber" if open_ else "Lab_Glow_Cyan", q, hinge)
    if open_:
        gear.box((-5.985, y + 0.012, 0.10), (-5.975, y + WIDE - 0.012, 1.98), "Lab_Dark", grid=0.2, skip="xyYzZ")
        gear.box((-5.985, y + 0.012, 0.09), (DEEP - 0.01, y + WIDE - 0.012, 0.115), "Lab_White", grid=0.2, skip="xyYz")
        gear.round_box((-5.98, y + 0.013, 1.70), (DEEP - 0.02, y + WIDE - 0.013, 1.715), "Lab_White", 0.003)
        gear.rod((-5.76, y + 0.012, 1.62), (-5.76, y + WIDE - 0.012, 1.62), 0.008, "Lab_Steel", n=8)
        # A coat on its hook: folds that open downwards.
        t, a = np.linspace(0, 1, 11), np.linspace(0, 2 * np.pi, 36)
        wide_ = np.interp(t, (0, 0.05, 0.14, 0.5, 1), (0.025, 0.09, 0.165, 0.150, 0.175)); thick_ = np.interp(t, (0, 0.14, 1), (0.02, 0.065, 0.095))
        fold = 1 + (0.02 + 0.13 * t[:, None]) * np.sin(a * 7 + 0.8 * np.sin(t[:, None] * 5))
        fold[:, -1] = fold[:, 0]
        coat = np.stack([-5.76 + thick_[:, None] * np.cos(a) * fold, y + WIDE / 2 + wide_[:, None] * np.sin(a) * fold, np.broadcast_to((1.58 - 0.98 * t)[:, None], fold.shape)], -1)
        k = np.arange(coat.size // 3).reshape(coat.shape[:2])
        gear.add(coat, np.stack([k[1:, :-1], k[1:, 1:], k[:-1, 1:], k[:-1, :-1]], -1).reshape(-1, 4), "Lab_Cloth", soft=True)
        for s in (0, 1):  # boots under it
            gear.round_box((-5.86, y + 0.09 + s * 0.14, 0.115), (-5.60, y + 0.19 + s * 0.14, 0.20), "Lab_Dark", 0.03)
            gear.round_box((-5.87, y + 0.09 + s * 0.14, 0.13), (-5.74, y + 0.19 + s * 0.14, 0.36), "Lab_Dark", 0.03)
gear.round_box((-5.90, LOCK + 0.30, 2.01), (-5.58, LOCK + 0.86, 2.22), "Lab_Steel", 0.02)  # a case left on top
gear.round_box((-5.585, LOCK + 0.50, 2.10), (-5.555, LOCK + 0.66, 2.12), "Lab_Dark", 0.006)

# The tray runs along the back and the south end.
for a, b in (((-5.985, -8.985), (-5.965, 3.50)), ((-5.765, -8.765), (-5.745, 3.50)), ((-5.985, -8.985), (5.80, -8.965)), ((-5.765, -8.765), (5.80, -8.745))):
    gear.box((*a, 2.43), (*b, 2.50), "Lab_Steel", grid=0.5)
for q in np.arange(-8.6, 3.5, 0.40):
    gear.box((-5.97, q, 2.435), (-5.75, q + 0.025, 2.45), "Lab_Steel", grid=9, skip="xXZ")
for q in np.arange(-5.5, 5.8, 0.40):
    gear.box((q, -8.97, 2.435), (q + 0.025, -8.75, 2.45), "Lab_Steel", grid=9, skip="yYZ")
for i, (r_, kind) in enumerate(((0.022, "Lab_Dark"), (0.014, "Lab_White"), (0.017, "Lab_Dark"), (0.011, "Lab_Orange"))):
    o_ = 0.055 + 0.042 * i
    way = [(-6 + o_, y_) for y_ in np.linspace(3.45, -8.6, 22)] + [(-6 + o_ + 0.06, -9 + o_ + 0.06)] + [(x_, -9 + o_) for x_ in np.linspace(-5.6, 5.75, 21)]
    tube([(x_ + 0.007 * math.sin(j * 1.7 + i), y_ + 0.007 * math.sin(j * 2.3 + i), 2.452 + r_ + 0.005 * math.sin(j + 2 * i)) for j, (x_, y_) in enumerate(way)], r_, kind)
for i in range(3):  # and three come down to the workbench
    x_ = -1.62 + 0.045 * i
    tube([(x_, -8.86, 2.49), (x_, -8.74, 2.52), (x_, -8.715, 2.44), (x_, -8.80, 2.30), (x_, -8.95, 2.10)] + [(x_ + 0.012 * math.sin(z * 4 + i), -8.965, z) for z in np.linspace(1.9, 1.02, 6)], 0.010, ("Lab_Dark", "Lab_Orange", "Lab_White")[i])
gear.round_box((-1.68, -8.995, 0.98), (-1.47, -8.93, 1.16), "Lab_Steel", 0.01)
gear.round_box((-1.60, -8.932, 1.10), (-1.55, -8.928, 1.115), "Lab_Glow_Cyan", 0.001)

# The workbench, a board over it for what waits, and a long lamp.
W0, W1, TOP = -4.95, -1.85, 0.90
gear.round_box((W0, -8.98, TOP - 0.05), (W1, -8.18, TOP), "Lab_White", 0.012)
for x_ in (W0 + 0.22, W1 - 0.22):
    gear.round_box((x_ - 0.03, -8.90, 0), (x_ + 0.03, -8.28, TOP - 0.05), "Lab_Dark", 0.012)
gear.round_box((W0 + 0.25, -8.88, 0.22), (W1 - 0.25, -8.34, 0.25), "Lab_Steel", 0.006)
for x_, w_, h_ in ((-4.35, 0.50, 0.26), (-3.72, 0.42, 0.20), (-2.62, 0.62, 0.30)):  # cases on the shelf below
    gear.round_box((x_ - w_ / 2, -8.80, 0.25), (x_ + w_ / 2, -8.42, 0.25 + h_), "Lab_Dark", 0.02)
    gear.round_box((x_ - 0.07, -8.42, 0.25 + h_ * 0.6), (x_ + 0.07, -8.40, 0.27 + h_ * 0.6), "Lab_Steel", 0.004)
gear.round_box((W0 + 0.15, -8.995, 1.16), (W1 - 0.10, -8.965, 2.30), "Lab_Board", 0.008)
gear.round_box((W0 + 0.35, -8.36, 2.300), (W1 - 0.35, -8.26, 2.340), "Lab_Dark", 0.010)
gear.box((W0 + 0.38, -8.345, 2.294), (W1 - 0.38, -8.275, 2.301), "Lab_Glow_Work", skip="Z", grid=0.5)
for x_ in (W0 + 0.7, W1 - 0.7):
    gear.rod((x_, -8.31, 2.33), (x_, -8.31, HALL), 0.006, "Lab_Steel", n=8)
# The robot is the game's own; its parts as they come from its file: z up, +y where it looks.
had = set(bpy.data.objects)
bpy.ops.import_scene.gltf(filepath=str(next(q for q in (HERE / "robot.glb", pathlib.Path.cwd() / "robot.glb", HERE.parent / "assets/things/robot.glb") if q.exists())))
loose = {o.name: o for o in bpy.data.objects if o not in had}
# Its colours are kept in the vertices, where the laboratory keeps its light. So a page holds them all: brighter to the right, rustier upwards.
v_, u_ = np.meshgrid(np.linspace(0, 1, 128), np.linspace(0, 1, 128), indexing="ij")
PAGE = picture("lab_robot", 0.80 * np.maximum(u_, 0.12)[..., None] ** 2 * np.stack([np.ones_like(v_), 1 - 0.70 * v_, 1 - v_], -1))
M["Lab_Robot"] = paint("Lab_Robot", rough=0.46, metal=0.45, image=PAGE)


def lay(name, at, turn=Matrix.Identity(3), coals="Lab_Dark"):
    """Every point as it is there: they are double at hard edges, so thinning would tear it."""
    me = loose["Robot_" + name].data
    P = np.array([v.co for v in me.vertices]) @ np.array(turn).T + at
    c, of = np.empty(len(me.loops) * 4, np.float32), np.empty(len(me.loops), np.int32)
    me.color_attributes[0].data.foreach_get("color", c); me.loops.foreach_get("vertex_index", of)
    own = np.zeros((len(P), 3)); np.add.at(own, of, c.reshape(-1, 4)[:, :3]); own /= np.maximum(np.bincount(of, minlength=len(P)), 1)[:, None]
    most = np.maximum(own.max(1), 1e-3)
    U = np.clip(np.stack([np.sqrt(most), (own[:, 0] - own[:, 2]) / most], -1), 0.02, 0.98)
    # Pieces that hang together, and are inside out there (the head is), are turned: only light from the right side falls on them.
    _, one = np.unique(np.round(P, 4), axis=0, return_inverse=True); one = one.ravel()
    chief = list(range(one.max() + 1))
    def top(k):
        while chief[k] != k:
            chief[k] = chief[chief[k]]; k = chief[k]
        return k
    for f in me.polygons:
        for k in f.vertices[1:]:
            chief[top(one[k])] = top(one[f.vertices[0]])
    full, mid = {}, P.mean(0)
    for f in me.polygons:
        k, w = top(one[f.vertices[0]]), P[list(f.vertices)] - mid
        full[k] = full.get(k, 0) + sum(np.dot(w[0], np.cross(w[h], w[h + 1])) for h in range(1, len(w) - 1))
    way = lambda f: tuple(f.vertices) if full[top(one[f.vertices[0]])] >= 0 else tuple(f.vertices)[::-1]
    print(name, "turned:", sum(v < 0 for v in full.values()), "of", len(full), flush=True)
    for i, q in enumerate(me.materials):
        faces = [way(f) for f in me.polygons if f.material_index == i]
        if faces:
            used, new = np.unique(np.concatenate(faces), return_inverse=True)
            gear.add(P[used], np.split(new, np.cumsum([len(f) for f in faces])[:-1]), coals if q.name.startswith("Robot_Ember") else "Lab_Robot", U[used], True)


bpy.context.view_layer.update()
back = Matrix(((0, 0, 1), (1, 0, 0), (0, 1, 0)))  # on its back, head towards the door
yaw = lambda a: Matrix.Rotation(a, 3, "Z")
lay("Chest", (-3.62, -8.55, TOP + 0.185), back)
lay("Plate_L", (-2.78, -8.36, TOP + 0.004), yaw(0.5)); lay("Plate_R", (-2.70, -8.74, TOP + 0.004), yaw(2.3))
lay("Furnace", (-2.42, -8.62, TOP + 0.175), yaw(-0.5)); lay("Door", (-2.52, -8.28, TOP + 0.035), yaw(0.4) @ Matrix.Rotation(1.35, 3, "X"))
lay("Head", (-2.02, -8.60, TOP + 0.045), yaw(-0.35), "Lab_Glow_Amber")
limb = back  # the arm lies as it would hang, beside the chest and still in one row
for n_, x_, z_ in (("UpperArm_R", -3.80, 0.125), ("Forearm_R", -4.17, 0.090), ("Hand_L", -4.55, 0.060)):
    lay(n_, (x_, -8.60, TOP + z_), limb)
for n_, z_, y_ in (("Thigh_L", 2.14, -8.80), ("Shin_L", 1.76, -8.70), ("Foot_L", 1.36, -8.80)):  # a leg on the board
    lay(n_, (-4.40, y_, z_))
lay("Forearm_L", (-3.55, -8.80, 2.05)); lay("Claw_R", (-3.10, -8.80, 2.02)); lay("Pipe_L", (-2.70, -8.85, 1.62)); lay("Pipe_R", (-2.45, -8.85, 1.62))
for x_, z_ in ((-4.40, 2.21), (-3.55, 2.12), (-3.10, 2.10), (-2.70, 2.05), (-2.45, 2.05)):  # their hooks
    gear.rod((x_, -8.97, z_), (x_, -8.74, z_ + 0.02), 0.007, "Lab_Steel", n=8)
for o in loose.values():
    bpy.data.objects.remove(o)
for i in range(16):  # screws and small parts
    x_, y_ = rng.uniform(-3.6, -2.2), rng.uniform(-8.30, -8.22)
    t, L = rng.uniform(0, 3.14), rng.uniform(0.008, 0.03)
    gear.rod((x_ - math.cos(t) * L, y_ - math.sin(t) * L, TOP + 0.008), (x_ + math.cos(t) * L, y_ + math.sin(t) * L, TOP + 0.008), 0.006, ("Lab_Steel", "Lab_Dark")[i % 2], n=6)
gear.rod((-4.75, -8.28, TOP + 0.014), (-4.52, -8.33, TOP + 0.014), 0.013, "Lab_Orange", n=10); gear.rod((-4.52, -8.33, TOP + 0.014), (-4.36, -8.365, TOP + 0.012), 0.005, "Lab_Steel", n=8)  # a screwdriver

print("STEP 5 of 7: turf and ivy", flush=True)
turf = Part("Lab_Turf")
g = 0.30
gx, gy = np.meshgrid(np.arange(-7.4, F1 - 0.11, g), np.arange(-10.35, 10.36, g), indexing="ij")
gx = np.where(gx > F1 - 0.45, F1 - 0.12, gx)
gy = np.where((np.abs(gy) > 9.6) & (np.abs(gy) < 9.9) & (gx > F0 - 4.6), np.sign(gy) * 9.62, gy)  # behind the end walls it stops
for a, b, r_ in EYES:  # round each eye it is pushed back under the ring, or its corners stand in the shaft
    d_ = np.hypot(gx - a, gy - b)
    out_ = np.where(d_ < r_ + 0.12, (r_ + 0.12) / np.maximum(d_, 1e-6), 1)
    gx, gy = a + (gx - a) * out_, b + (gy - b) * out_
gz = roof(gx, gy) + np.array([[0.035 * noise.noise(Vector((a * 0.9, b * 0.9, 3))) for a, b in zip(r1, r2)] for r1, r2 in zip(gx, gy)])
gz -= 0.55 * smooth(9.75, 10.3, np.abs(gy)) + 0.55 * smooth(-6.8, -7.35, gx)  # its rim dives under the flanks
k = np.arange(gx.size).reshape(gx.shape)
f = np.stack([k[:-1, :-1], k[1:, :-1], k[1:, 1:], k[:-1, 1:]], -1).reshape(-1, 4)
p = np.stack([gx, gy, gz], -1).reshape(-1, 3)
m = p[f].mean(1)
gone = np.any([np.hypot(m[:, 0] - a, m[:, 1] - b) < r_ + 0.03 for a, b, r_ in EYES], axis=0) | ((m[:, 0] > LOBBY[0] - 0.08) & (np.abs(m[:, 1]) < 2.95)) | ((m[:, 0] > F0 - 4.6) & (np.abs(m[:, 1]) > 9.63))
turf.add(p, f[~gone], "Lab_Turf", np.tile((6.0, 1.0), (len(p), 1)), True)  # six metres inside the turf: grass.rs asks
# Along the walls outside the land's own surface has a gap (its points are half a metre apart): turf over it, as high as the land.
sys.path.insert(0, str(next(q for q in (HERE / "lab", pathlib.Path.cwd() / "lab", HERE, pathlib.Path.cwd()) if (q / "ground.npz").exists())))
from lab_ground import FLOOR as SEA, MIDDLE as M_, U as U_, V as V_, cut, flank
G_ = np.load(pathlib.Path(sys.path[0]) / "ground.npz")


def land_at(x, y):
    wx, wz = M_[0] + x * U_[0] + y * V_[0], M_[1] + x * U_[1] + y * V_[1]
    i, j = (wx - G_["X"][0]) * 2, (wz - G_["Z"][0]) * 2
    a_, b_ = i.astype(int), j.astype(int)
    s_, t_ = i - a_, j - b_
    H_ = G_["H"]
    h_ = (H_[a_, b_] * (1 - s_) + H_[a_ + 1, b_] * s_) * (1 - t_) + (H_[a_, b_ + 1] * (1 - s_) + H_[a_ + 1, b_ + 1] * s_) * t_
    return flank(wx, wz, h_) - SEA


def far_out(x, y):
    pit, way = cut(x, y)
    return np.minimum(pit, way)


g = 0.25
ax, ay = np.meshgrid(np.arange(-8.5, 14.6, g), np.arange(-11.5, 11.51, g), indexing="ij")
out = far_out(ax, ay)
az = land_at(ax, ay) + 0.075 + 0.02 * np.array([[noise.noise(Vector((a * 1.3, b * 1.3, 7))) for a, b in zip(r1, r2)] for r1, r2 in zip(ax, ay)])
az -= 0.45 * smooth(1.60, 2.00, out)
k = np.arange(ax.size).reshape(ax.shape)
f = np.stack([k[:-1, :-1], k[1:, :-1], k[1:, 1:], k[:-1, 1:]], -1).reshape(-1, 4)
p = np.stack([ax, ay, az], -1).reshape(-1, 3)
low, high = out.reshape(-1)[f].min(1), out.reshape(-1)[f].max(1)
m = p[f].mean(1)
# From within the walls outwards; not where the way comes up into the meadow.
keep = (high > 0.36) & (low < 2.00) & ~((m[:, 0] > 12.2) & (np.abs(m[:, 1]) < 2.75)) & ~((m[:, 0] > F0 - 0.1) & (m[:, 0] < F1 + 0.02) & (np.abs(m[:, 1]) < 9.6))
p, f = p.copy(), f[keep]
turf.add(p, f, "Lab_Turf", np.tile((6.0, 1.0), (len(p), 1)), True)
print("turf along the walls:", len(f), "faces, from", p[f].reshape(-1, 3)[:, 2].min().round(2), "to", p[f].reshape(-1, 3)[:, 2].max().round(2))
ivy, stems = Part("Lab_Ivy"), []
# An ivy leaf of four triangles: base, right lobe, notch, tip, notch, left lobe; it is folded along base and tip.
OUTLINE = np.array([(0, -0.06), (0.62, 0.04), (0.27, 0.42), (0, 1.0), (-0.27, 0.42), (-0.62, 0.04)]) - (0, 0.38)
FRONTS = (-9.9, -5.0, 0.0, 5.0, 9.9)  # the leaves in four stretches along the front: what is behind one's back is not drawn
bunches = [([], [], []) for _ in FRONTS[1:]]
for q in range(110 if QUICK else 170):
    y = rng.uniform(-9.5, 9.5)
    if abs(y) < 1.3 and rng.random() < 0.75:
        continue
    top, front_x = (3.06, F1) if abs(y) > 3.0 else (3.96, F1)
    L = min(rng.gamma(2.0, 0.36) * (1.6 if noise.noise(Vector((y * 0.7, 3, 1))) > 0.05 else 0.6), 0.95 if abs(y) > 3.0 else 1.9 - 1.15 * (abs(y) < 1.9))
    old, line_ = rng.uniform(0.6, 1.15), []
    tints, leaf_p, leaf_f = bunches[int(np.searchsorted(FRONTS, y)) - 1]
    for t in np.arange(-0.55, L, 0.055):
        yy = y + 0.13 * noise.noise(Vector((y * 9, t * 2.0, 0)))
        out_ = front_x + 0.015 + 0.02 * noise.noise(Vector((y * 5, t * 3, 7))) if t > 0 else front_x + t
        line_.append((out_, yy, top - max(t, 0) + (0.012 if t < 0 else 0)))
        for _ in range(1 + (rng.random() < 0.40)):
            size = rng.uniform(0.034, 0.068) * (1.12 - 0.5 * max(t, 0) / max(L, 0.05))
            n_ = np.array([1.0, rng.normal(0, 0.45), rng.normal(0.35, 0.35)]) if t > 0 else np.array([0.35, rng.normal(0, 0.3), 1.0])
            n_ /= np.linalg.norm(n_)
            down = np.array([0.15, rng.normal(0, 0.55), -1.0]) if t > 0 else np.array([1.0, rng.normal(0, 0.8), 0.0])
            down -= n_ * down.dot(n_); down /= np.linalg.norm(down)
            side = np.cross(n_, down)
            c = np.array(line_[-1]) + (rng.uniform(0.012, 0.05) * n_) + side * rng.normal(0, 0.028)
            count = len(leaf_p)
            pts = [c + (side * a + down * b) * size - n_ * size * 0.22 * abs(a) for a, b in OUTLINE]
            leaf_f += [(count, count + i, count + i + 1) for i in (1, 2, 3, 4)]
            leaf_p += pts
            tint = np.array([0.036, 0.074, 0.026]) * old * rng.uniform(0.65, 1.35) + (np.array([0.05, 0.02, 0.0]) if rng.random() < 0.05 else 0)
            tints += [np.append(tint * 1.25, 0.10)] + [np.append(tint, 0.25)] * 5
    for p_, q_ in zip(line_[::2], line_[2::2]):
        p_, q_ = np.array(p_), np.array(q_)
        ivy.add([e_ + o_ for e_ in (p_, q_) for o_ in ((0.002, 0.0035, 0), (0.002, -0.0035, 0), (0.0065, 0, 0))], [(0, 3, 5, 2), (2, 5, 4, 1)], "Lab_Stem", None, True)
leaves = []
for k_, (tints, leaf_p, leaf_f) in enumerate(bunches, 1):
    leaves.append(Part(f"Lab_Ivy_Leaves_{k_}")); leaves[-1].add(leaf_p, leaf_f, "Leaf_Ivy", None, True)
print("ivy leaves:", sum(len(b[2]) for b in bunches), "triangles in", len(leaves), "stretches")

objects = {q.name: q.done() for q in (hall, front, white, eyes, gear, turf, ivy, *leaves)}
for k_, b in enumerate(bunches, 1):
    objects[f"Lab_Ivy_Leaves_{k_}"].data.color_attributes[0].data.foreach_set("color", np.array(b[0], np.float32).ravel())
for o in objects.values():
    o.data.calc_loop_triangles()

# The game draws a face from its front only: from where people stand, nobody may see a back.
bpy.context.view_layer.update()
from mathutils.bvhtree import BVHTree
seen_ = {}
for name_, o in objects.items():
    if name_.startswith("Lab_Ivy"):
        continue
    tree = BVHTree.FromObject(o, bpy.context.evaluated_depsgraph_get())
    seen_[name_] = (o, tree)
wrong, look_ = {}, np.random.default_rng(5)
for eye_ in ((0, 0, 1.6), (4, 1, 1.6), (4, -6, 1.6), (4, 7, 1.6), (-4.5, -3, 1.6), (-3, 6, 1.6), (0, 5, 0.6), (5.6, 0, 1.6), (9, 0, 1.7), (11, 1, 3), (16, 3, 3.1), (14, -9, 3), (13, 12, 4), (-12, 0, 6), (0, -14, 6), (0, 14, 6), (3, 3, 8)):
    for way_ in look_.normal(size=(1500, 3)):
        way_ = Vector(way_).normalized(); near = None
        for name_, (o, tree) in seen_.items():
            hit = tree.ray_cast(Vector(eye_), way_)
            if hit[0] is not None and (near is None or hit[3] < near[0]):
                near = (hit[3], name_, o.data.materials[o.data.polygons[hit[2]].material_index].name, hit[1].dot(way_), hit[0])
        # What lies under the meadow is nobody's to see.
        if near and near[3] > 0.02 and near[2] != "Lab_Pane" and not (abs(eye_[0]) + abs(eye_[1]) > 10 and near[4].z < 1.4 and abs(near[4].y) > 2.8):
            wrong.setdefault((near[1], near[2]), []).append((eye_, tuple(round(q, 2) for q in near[4])))
for k_, v_ in wrong.items():
    print("SEEN FROM BEHIND", k_, len(v_), v_[0], v_[-1], flush=True)
print("STEP 6 of 7: sky and light", flush=True)
# How much sky each corner sees: the ground outside, the rooms shut off.
u, v = np.meshgrid(np.arange(-16, 20, 0.5), np.arange(-18, 18.1, 0.5), indexing="ij")
off = np.hypot(np.maximum(np.maximum(-6.8 - u, u - 5.4), 0), np.maximum(np.abs(v) - 9.7, 0))
h = 1.4 + 1.45 * (1 - smooth(0, 5, off)) * (1 - smooth(4.4, 6.6, u))
h = np.where((u > -6.3) & (u < 6.4) & (np.abs(v) < 9.3), -0.3, h)
h = np.where((u >= 6.0) & (u < 12.6) & (np.abs(v) < 2.3), -0.32 + 1.4 * np.clip((u - 6.4) / 6, 0, 1), h)
ground = Part("Ground"); k = np.arange(u.size).reshape(u.shape)
M["Earth"] = paint("Earth", (0.08, 0.09, 0.04), 1.0)
ground.add(np.stack([u, v, h], -1), np.stack([k[:-1, :-1], k[1:, :-1], k[1:, 1:], k[:-1, 1:]], -1).reshape(-1, 4), "Earth")
land = ground.done()
lit = [o for n, o in objects.items() if not n.startswith("Lab_Ivy_Leaves")]
sky = {}
shading.FAR = 40.0
shading.shade([o for o in lit] + [land])
for o in lit:
    c = np.empty(len(o.data.vertices) * 4); o.data.color_attributes[0].data.foreach_get("color", c)
    sky[o.name] = c.reshape(-1, 4)[:, 3].copy()
scene.render.engine = "CYCLES"
if not DRY:
    pref = bpy.context.preferences.addons["cycles"].preferences
    try:
        pref.compute_device_type = "OPTIX"; pref.get_devices()
        for d in pref.devices:
            d.use = d.type == "OPTIX"
        scene.cycles.device = "GPU"
    except TypeError:
        print("no card: by the processor", flush=True)
scene.cycles.samples = 4 if DRY else 128 if QUICK else 1024
scene.cycles.max_bounces, scene.cycles.diffuse_bounces, scene.cycles.sample_clamp_indirect = 8, 6, 4.0
scene.world = bpy.data.worlds.new("night"); scene.world.color = (0, 0, 0)
scene.render.bake.target = "VERTEX_COLORS"
# What glows is mild to look at, so at the two benches a lamp that is only here helps the light down.
helpers = []
for at_, long_, watts in (((-3.40, -8.31, 2.28), 2.3, 26), ((3.0, -7.40, 1.91), 2.6, 9)):
    lamp = bpy.data.lights.new("Helper", "AREA"); lamp.shape, lamp.size, lamp.size_y, lamp.energy, lamp.color = "RECTANGLE", long_, 0.10, watts, (1.0, 0.93, 0.82)
    helpers.append(bpy.data.objects.new("Helper", lamp)); helpers[-1].location = at_; scene.collection.objects.link(helpers[-1])
scene.render.bake.use_pass_direct, scene.render.bake.use_pass_indirect, scene.render.bake.use_pass_color = True, True, False
for o in lit:
    # Glass and what glows keep their own colour; only alpha is asked of them.
    a = o.data.color_attributes.new("Light", "FLOAT_COLOR", "POINT")
    o.data.color_attributes.active_color = a
    for q in bpy.context.selected_objects:
        q.select_set(False)
    o.select_set(True); bpy.context.view_layer.objects.active = o
    bpy.ops.object.bake(type="DIFFUSE")
    n = len(o.data.vertices)
    c = np.empty(n * 4); a.data.foreach_get("color", c); c = c.reshape(-1, 4)[:, :3]
    c = c / (1 + c / 2.0)  # right beside a lamp a single corner would burn
    # Grains of the rays are evened out between neighbours, a little.
    e = np.empty(len(o.data.edges) * 2, int); o.data.edges.foreach_get("vertices", e); e = e.reshape(-1, 2)
    for _ in range(2):
        s, w_ = c * 2.0, np.full(n, 2.0)
        np.add.at(s, e[:, 0], c[e[:, 1]]); np.add.at(s, e[:, 1], c[e[:, 0]]); np.add.at(w_, e.ravel(), 1)
        c = s / w_[:, None]
    print(f"{o.name:18} light: middle {np.median(c.sum(1)) / 3:.3f}, brightest {np.percentile(c, 99.5):.2f}; sky {sky[o.name].mean():.2f}", flush=True)
    o.data.color_attributes.remove(a)
    o.data.color_attributes.active_color = o.data.color_attributes[0]
    o["bright"] = float(np.percentile(c, 99.8))
    # Kept as a root, so that dark corners keep their steps; the most that fits is 4.
    root = np.tile((0.0, 1.0, 0.0), (n, 1)) if o.name == "Lab_Turf" else np.clip(np.sqrt(np.clip(c / 4.0, 0, 1)), 0.02, 1)  # turf: all grass, no sand
    o.data.color_attributes[0].data.foreach_set("color", np.concatenate([root, sky[o.name][:, None]], 1).astype(np.float32).ravel())
for o in [land] + helpers:
    bpy.data.objects.remove(o)
for o in lit:  # glass and what glows keep their own colour
    own_ = [i for i, q in enumerate(o.data.materials) if q.name.startswith(("Lab_Glow", "Lab_Screen", "Lab_Pane"))]
    for v_ in {v_ for q in o.data.polygons if q.material_index in own_ for v_ in q.vertices}:
        o.data.color_attributes[0].data[v_].color = (1, 1, 1, 1)

print("STEP 7 of 7: places and file", flush=True)


def place(name, at, look):
    """An empty whose +Y looks that way here, which is -Z in the game."""
    o = bpy.data.objects.new(name, None)
    o.empty_display_type, o.empty_display_size = "ARROWS", 0.4
    o.location, o.rotation_euler = at, (0, 0, math.atan2(look[1], look[0]) - math.pi / 2)
    scene.collection.objects.link(o)


for i in range(5):
    place(f"Robot_{i + 1}", (BX, -4.4 + (i - 2) * GAP, 0.012), (1, 0))
place("Stand_Portal_Gun", (1.2, -0.3, 1.22), (1, 0)); place("Stand_Laser_Rifle", (1.2, -3.2, 1.22), (1, 0))
place("Portal_Blue", (A, (B + D) / 2, 1.25), (1, 0)); place("Portal_Orange", (C, (B + D) / 2, 1.25), (-1, 0))
total = 0
for n, o in objects.items():
    P = np.array([q.co for q in o.data.vertices]); total += len(o.data.loop_triangles)
    print(f"{n:18} {len(o.data.loop_triangles):6} triangles  x {P[:, 0].min():.2f} {P[:, 0].max():.2f}  y {P[:, 1].min():.2f} {P[:, 1].max():.2f}  z {P[:, 2].min():.2f} {P[:, 2].max():.2f}", [q.name for q in o.data.materials])
print("triangles", total)
for o in scene.objects:
    o.select_set(True)
bpy.ops.export_scene.gltf(filepath=str(OUT / "lab.glb"), export_format="GLB", use_selection=True, export_yup=True, export_texcoords=True, export_normals=True, export_tangents=True, export_materials="EXPORT",
                          export_image_format="JPEG", export_jpeg_quality=90, export_vertex_color="ACTIVE", export_active_vertex_color_when_no_material=True, export_all_vertex_colors=False, export_animations=False)
slim(str(OUT / "lab.glb"))
print(f"lab.glb {(OUT / 'lab.glb').stat().st_size / 1e6:.1f} MB")
bpy.ops.wm.save_as_mainfile(filepath=str(OUT / "lab.blend"), compress=True)
