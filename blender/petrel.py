"""The Petrel: a small ship that stands on beaches, floats, and flies.

    python3 blender/petrel_paint.py            # only when the paint changes
    blender --background --python blender/petrel.py

Makes assets/things/petrel.glb, which src/world/ship.rs puts in the world. She
is not part of any area's .blend. Built from reference/flying-boat (the Grumman
Goose): a boat's bottom with a hard chine, lapped plates, a rounded fin.

Metres. +Y is the bow, z = 0 the waterline, feet of the legs at GROUND.
Names the game looks for: see `Parts` in ship.rs.
"""

import math
import sys
from pathlib import Path

import bmesh
import bpy
import numpy as np
from mathutils import Matrix, Vector

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE / "lib"))
import shade  # noqa: E402
from slim import slim  # noqa: E402

PAINT = HERE.parent / "assets_src" / "petrel"
OUT = HERE.parent / "assets" / "things" / "petrel.glb"
GROUND = -1.05
rng = np.random.default_rng(11)

bpy.ops.wm.read_factory_settings(use_empty=True)
mats = {}


# --- paint -----------------------------------------------------------------

def image(name, data=False):
    im = bpy.data.images.load(str(PAINT / f"{name}.jpg"), check_existing=True)
    if data:
        im.colorspace_settings.name = "Non-Color"
    return im


def material(name, color=(1, 1, 1), rough=0.5, metal=0.0, skin=None, glow=None, power=1.0, alpha=1.0, relief=1.0):
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    m.use_backface_culling = alpha == 1.0
    tree = m.node_tree
    b = tree.nodes["Principled BSDF"]
    b.inputs["Base Color"].default_value = (*color, 1)
    b.inputs["Roughness"].default_value = rough
    b.inputs["Metallic"].default_value = metal
    if alpha < 1:
        b.inputs["Alpha"].default_value = alpha
        m.surface_render_method = "BLENDED"
    if glow:
        b.inputs["Emission Color"].default_value = (*glow, 1)
        b.inputs["Emission Strength"].default_value = power
    if skin:
        def tex(im):
            n = tree.nodes.new("ShaderNodeTexImage")
            n.image = im
            return n
        c = tex(image(f"{skin}_color"))
        tree.links.new(c.outputs["Color"], b.inputs["Base Color"])
        if skin == "bits":      # by night the little instruments and labels can just be read
            tree.links.new(c.outputs["Color"], b.inputs["Emission Color"])
            b.inputs["Emission Strength"].default_value = power
        elif skin == "dials":
            tree.links.new(c.outputs["Color"], b.inputs["Emission Color"])
            b.inputs["Emission Strength"].default_value = power
        else:
            split = tree.nodes.new("ShaderNodeSeparateColor")
            tree.links.new(tex(image(f"{skin}_orm", True)).outputs["Color"], split.inputs["Color"])
            tree.links.new(split.outputs["Green"], b.inputs["Roughness"])
            tree.links.new(split.outputs["Blue"], b.inputs["Metallic"])
            bump = tree.nodes.new("ShaderNodeNormalMap")
            bump.inputs["Strength"].default_value = relief
            tree.links.new(tex(image(f"{skin}_normal", True)).outputs["Color"], bump.inputs["Color"])
            tree.links.new(bump.outputs["Normal"], b.inputs["Normal"])
    mats[name] = m


material("Petrel_Hull", skin="hull")
material("Petrel_Cream", skin="cream")
material("Petrel_Ink", skin="ink")
material("Petrel_Wood", skin="wood")
material("Petrel_Leather", skin="leather")
material("Petrel_Dials", skin="dials", rough=0.5, power=0.35)
material("Petrel_Lining", skin="lining")
material("Petrel_Bits", skin="bits", rough=0.5, power=0.05)
material("Petrel_Iron", (0.050, 0.052, 0.055), 0.52, 0.8)
material("Petrel_Steel", (0.42, 0.41, 0.40), 0.30, 0.95)
material("Petrel_Brass", (0.50, 0.32, 0.12), 0.36, 0.92)
material("Petrel_Rubber", (0.018, 0.017, 0.017), 0.85)
material("Petrel_Needle", (0.85, 0.45, 0.16), 0.5, glow=(0.9, 0.42, 0.12), power=0.5)
material("Petrel_Glass", (0.30, 0.36, 0.36), 0.05, alpha=0.10)
# Alight only when lamps are: painted.rs knows this name.
material("Emissive_Fresnel", (1.0, 0.86, 0.60), 0.2, glow=(1.0, 0.66, 0.30), power=5.0)
# The game turns this one up and down with the engines.
material("Petrel_Glow", (0.05, 0.05, 0.055), 0.6, 0.7, glow=(1.0, 1.0, 1.0), power=1.0)
lit = mats["Petrel_Glow"].node_tree
light = lit.nodes.new("ShaderNodeTexImage")
light.image = image("throat_color")
lit.links.new(light.outputs["Color"], lit.nodes["Principled BSDF"].inputs["Emission Color"])


# Where things are in bits_color.jpg, in eighths from its top left: see petrel_paint.py.
BITS = {"chart": (0, 0, 4, 4), "card": (4, 3, 2, 1), "tape": (6, 3, 2, 1), "red": (0, 4, 1, 1), "cream": (1, 4, 1, 1),
        "yellow": (2, 4, 1, 1), "green": (3, 4, 1, 1), "blue": (4, 4, 1, 1), "grey": (0, 5, 4, 3), "canvas": (4, 5, 4, 3)}
BITS |= {f"gauge{k}": (4 + k, 0, 1, 1) for k in range(4)}
BITS |= {word: (4 + 2 * (k % 2), 1 + 0.5 * (k // 2), 2, 0.5)
         for k, word in enumerate(("LAMPS", "PUMPS", "HEAT", "RADIO", "TRIM", "MIXTURE", "PITCH", "THROTTLE"))}


# --- making meshes ----------------------------------------------------------

INWARD = []     # closed shapes seen only from inside: right for a throat or a cup, wrong for the rest


class Part:
    """One object: points, faces, and what each face is painted with."""

    def __init__(self, name, at=(0, 0, 0), under=None, turn=None):
        self.name, self.at, self.under, self.turn = name, Vector(at), under, turn or Matrix.Identity(3)
        self.v, self.f, self.uv, self.m, self.smooth = [], [], [], [], []
        self.chip = None        # what enamel the next "Petrel_Bits" are, a name in BITS
        self.grain = None       # for planks: grain along y, and where on the sheet it starts

    def grid(self, P, uv, mat, closed=False, flip=False, smooth=True, skip=None):
        """A sheet of points P[i][j]; `closed` joins the last j to the first."""
        P = np.asarray(P, float)
        rows, cols = P.shape[:2]
        first = len(self.v)
        self.v += [tuple(p) for p in P.reshape(-1, 3)]
        if closed:
            # The game draws no surface from behind, and Blender does: so say what is inside out.
            a, b, c = P[:-1], P[1:], np.roll(P, -1, axis=1)[:-1]
            out = (np.cross(b - a, c - a) * (a - a.mean(axis=1, keepdims=True))).sum()
            if (out < 0) != flip:
                caller = sys._getframe(1)
                while caller.f_code.co_name in ("tube", "ring", "lathe", "slab"):
                    caller = caller.f_back
                INWARD.append((self.name, caller.f_lineno))
        for i in range(rows - 1):
            for j in range(cols if closed else cols - 1):
                if skip and skip(i, j):
                    continue
                k = (j + 1) % cols
                q = [(i, j), (i + 1, j), (i + 1, k), (i, k)]
                t = [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)]
                if flip:
                    q, t = q[::-1], t[::-1]
                self.face([first + a * cols + b for a, b in q], [uv(a, b) for a, b in t], mat(i, j) if callable(mat) else mat, smooth)

    def face(self, points, uvs, mat, smooth=False):
        if mat == "Petrel_Bits" and self.chip:
            a, b, wide, high = BITS[self.chip]
            # There and back again, so that no seam and no neighbour shows.
            fold = lambda q: 0.06 + 0.88 * (1 - abs((q % 2) - 1))
            uvs = [((a + wide * fold(u)) / 8, 1 - (b + high * fold(v)) / 8) for u, v in uvs]
        self.f.append(points)
        self.uv.append(uvs)
        self.m.append(mat)
        self.smooth.append(smooth)

    def poly(self, points, mat, scale=1.0, normal=None, along=None):
        pts = [Vector(p) for p in points]
        n = Vector((0, 0, 0))
        for a, b in zip(pts, pts[1:] + pts[:1]):
            n += a.cross(b)
        if normal and n.dot(Vector(normal)) < 0:
            pts.reverse()
            n = -n
        n.normalize()
        t = Vector(along) if along else n.orthogonal().normalized()
        b = n.cross(t)
        first = len(self.v)
        self.v += [tuple(p) for p in pts]
        self.face(list(range(first, first + len(pts))), [(p.dot(t) / scale, p.dot(b) / scale) for p in pts], mat)

    def tube(self, path, r, mat, sides=8, ends=True, flat=1.0, scale=0.5):
        """A pipe along a path; r one number, or one for each point."""
        path = [Vector(p) for p in path]
        rs = [r] * len(path) if np.isscalar(r) else list(r)
        rows, along, far = [], [0.0], 0.0
        way = (path[1] - path[0]).normalized()
        up = way.orthogonal().normalized()
        if abs(way.z) < 0.9:
            up = (Vector((0, 0, 1)) - way * way.z).normalized()
        for i, p in enumerate(path):
            ahead = (path[min(i + 1, len(path) - 1)] - path[max(i - 1, 0)]).normalized()
            up = (up - ahead * up.dot(ahead)).normalized()
            side = ahead.cross(up)
            rows.append([p + (side * math.cos(a) + up * math.sin(a) * flat) * rs[i]
                         for a in (k * math.tau / sides for k in range(sides))])
            if i:
                far += (p - path[i - 1]).length
                along.append(far)
        self.grid(rows, lambda i, j: (along[i] / scale, j / sides * math.tau * max(rs) / scale), mat, closed=True)
        if ends:
            self.poly(rows[0], mat, scale, normal=path[0] - path[1])
            self.poly(rows[-1], mat, scale, normal=path[-1] - path[-2])

    def ring(self, at, normal, r, thick, mat, sides=28):
        n = Vector(normal).normalized()
        t = n.orthogonal().normalized()
        b = n.cross(t)
        at = Vector(at)
        P = []
        for i in range(sides + 1):
            a = i * math.tau / sides
            out = t * math.cos(a) + b * math.sin(a)
            P.append([at + out * (r + thick * math.cos(c)) + n * thick * math.sin(c) for c in (k * math.tau / 8 for k in range(8))])
        self.grid(P, lambda i, j: (i * 0.1, j * 0.05), mat, closed=True)

    def disc(self, at, normal, r, mat, sides=28, uv=None, up=(0, 0, 1)):
        n = Vector(normal).normalized()
        b = (Vector(up) - n * n.dot(Vector(up))).normalized()
        t = b.cross(n)
        at = Vector(at)
        first = len(self.v)
        turns = [(math.cos(i * math.tau / sides), math.sin(i * math.tau / sides)) for i in range(sides)]
        self.v += [tuple(at + (t * c + b * s) * r) for c, s in turns]
        uv = uv or (lambda c, s: (c * r, s * r))
        self.face(list(range(first, first + sides)), [uv(c, s) for c, s in turns], mat)

    def lathe(self, profile, mat, sides=36, axis="y", at=(0, 0, 0), scale=3.0, flip=False, smooth=True, wob=0.0):
        """Turned round an axis: a list of (along, radius). The outside shows
        where the list goes up the axis; `flip` for where it goes down."""
        at = Vector(at)
        P, along, far = [], [], 0.0
        for i, (y, r) in enumerate(profile):
            if i:
                far += math.hypot(y - profile[i - 1][0], r - profile[i - 1][1])
            along.append(far)
            row = []
            for k in range(sides):
                a = k * math.tau / sides
                q = r * (1 + wob * math.sin(a * 3 + y * 5))
                c, s = math.cos(a) * q, math.sin(a) * q
                row.append(at + Vector({"y": (c, y, s), "x": (y, c, s), "z": (s, c, y)}[axis]))
            P.append(row)
        big = max(r for _, r in profile)
        self.grid(P, lambda i, j: (along[i] / scale + 0.13, j / sides * round(math.tau * big / scale * 4) / 4 + 0.07), mat, closed=True, flip=flip, smooth=smooth)

    def slab(self, middle, size, mat, soft=0.01, turn=None, scale=0.5):
        """A box with its edges taken off."""
        x, y, z = (s / 2 for s in size)
        s = min(soft, x * 0.9, y * 0.9, z * 0.9)
        turn, middle = turn or Matrix.Identity(3), Vector(middle)
        # Rounded by walking round it in rings from bottom to top.
        def loop(ix, iy, iz):
            r = []
            for cx, cy, start in ((1, 1, 0), (-1, 1, 1), (-1, -1, 2), (1, -1, 3)):
                for k in range(3):
                    a = (start + k / 2) * math.pi / 2
                    r.append(middle + turn @ Vector((cx * (x - s) + math.cos(a) * ix, cy * (y - s) + math.sin(a) * iy, iz)))
            return r
        rows = [loop(s * math.cos(t), s * math.cos(t), -z + s - s * math.sin(t)) for t in (math.pi / 2, math.pi / 4, 0)]
        rows += [loop(s * math.cos(t), s * math.cos(t), z - s + s * math.sin(t)) for t in (0, math.pi / 4, math.pi / 2)]
        flat = lambda p: turn.transposed() @ (p - middle)
        def uv(i, j):
            p = flat(rows[i][j % 12])
            if self.grain:
                return (p.y / 1.1 + self.grain[0], (p.x + p.z) / 0.27 + self.grain[1])
            return ((p.x + p.y) / scale, p.z / scale)
        self.grid(rows, uv, mat, closed=True, flip=True)
        for r, n in ((rows[0], -1), (rows[-1], 1)):
            pts = r if n > 0 else r[::-1]
            first = len(self.v)
            self.v += [tuple(p) for p in pts]
            self.face(list(range(first, first + 12)), [(flat(p).y / 1.1 + self.grain[0], flat(p).x / 0.27 + self.grain[1]) if self.grain
                                                       else (flat(p).x / scale, flat(p).y / scale) for p in pts], mat, True)

    def plate(self, middle, right, up, name):
        """A flat piece showing one picture from the sheet of bits; `right` and
        `up` are half its size. Faces the way right x up points."""
        middle, right, up = Vector(middle), Vector(right), Vector(up)
        a, b, wide, high = BITS[name]
        first = len(self.v)
        self.v += [tuple(middle + right * x + up * y) for x, y in ((-1, -1), (1, -1), (1, 1), (-1, 1))]
        e = 0.01
        q = [((a + wide * (x * (1 - 2 * e) + e)) / 8, 1 - (b + high * (1 - e - y * (1 - 2 * e))) / 8) for x, y in ((0, 0), (1, 0), (1, 1), (0, 1))]
        chip, self.chip = self.chip, None
        self.face([first, first + 1, first + 2, first + 3], q, "Petrel_Bits")
        self.chip = chip

    def make(self):
        me = bpy.data.meshes.new(self.name)
        me.from_pydata(self.v, [], self.f)
        names = list(dict.fromkeys(self.m))
        for n in names:
            me.materials.append(mats[n])
        layer = me.uv_layers.new(name="UVMap")
        flat = [c for face in self.uv for c in face]
        layer.data.foreach_set("uv", np.array(flat, np.float32).ravel())
        me.polygons.foreach_set("material_index", [names.index(m) for m in self.m])
        me.polygons.foreach_set("use_smooth", self.smooth)
        me.validate()
        me.update()
        o = bpy.data.objects.new(self.name, me)
        bpy.context.scene.collection.objects.link(o)
        o.matrix_world = Matrix.Translation(self.at) @ self.turn.to_4x4()
        if self.under:
            o.parent = self.under
            o.matrix_parent_inverse = self.under.matrix_world.inverted()
        return o


def through(knots, many):
    """A smooth way through rows of numbers, `many` of them, evenly along the first three."""
    K = np.array(knots, float)
    at = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(K[:, :3], axis=0), axis=1))])
    d = np.gradient(K, at, axis=0)
    out = []
    for u in np.linspace(0, at[-1], many):
        i = min(max(np.searchsorted(at, u, "right") - 1, 0), len(at) - 2)
        h = at[i + 1] - at[i]
        t = (u - at[i]) / h
        out.append((2 * t**3 - 3 * t**2 + 1) * K[i] + (t**3 - 2 * t**2 + t) * h * d[i] + (-2 * t**3 + 3 * t**2) * K[i + 1] + (t**3 - t**2) * h * d[i + 1])
    return np.array(out)


# --- the hull ----------------------------------------------------------------

#        y     half wide  crown  chine  keel
LINES = [
    (-4.45, 0.07, 1.10, 0.86, 0.80), (-3.90, 0.24, 1.17, 0.68, 0.50), (-2.90, 0.56, 1.28, 0.36, 0.08),
    (-1.70, 0.92, 1.40, 0.10, -0.27), (-0.50, 1.13, 1.45, 0.00, -0.46), (0.60, 1.19, 1.36, 0.00, -0.50),
    (1.70, 1.15, 1.20, 0.02, -0.48), (2.60, 1.00, 1.06, 0.07, -0.40), (3.30, 0.76, 0.93, 0.15, -0.25),
    (3.85, 0.46, 0.78, 0.25, -0.03), (4.20, 0.17, 0.60, 0.37, 0.24), (4.30, 0.05, 0.53, 0.42, 0.38),
]
KNOTS = np.array(LINES)


def lines(y):
    """Smooth through the table above, never overshooting."""
    x, Y = KNOTS[:, 0], KNOTS[:, 1:]
    h, d = np.diff(x), np.diff(Y, axis=0) / np.diff(x)[:, None]
    m = np.zeros_like(Y)
    m[0], m[-1] = d[0], d[-1]
    for i in range(1, len(x) - 1):
        same = d[i - 1] * d[i] > 0
        w1, w2 = 2 * h[i] + h[i - 1], h[i] + 2 * h[i - 1]
        with np.errstate(divide="ignore", invalid="ignore"):
            m[i] = np.where(same, (w1 + w2) / (w1 / d[i - 1] + w2 / d[i]), 0)
    y = min(max(y, x[0]), x[-1])
    i = min(np.searchsorted(x, y, "right") - 1, len(x) - 2)
    t = (y - x[i]) / h[i]
    return ((2 * t**3 - 3 * t**2 + 1) * Y[i] + (t**3 - 2 * t**2 + t) * h[i] * m[i]
            + (-2 * t**3 + 3 * t**2) * Y[i + 1] + (t**3 - t**2) * h[i] * m[i + 1])


SOFT = 0.78
RIM = math.radians(60)              # how far up the side the cockpit opening is
FORE, AFT, SPLIT = 2.30, 0.10, 1.52   # the opening, and where the hood parts


def side(y, a, less=0.0):
    """A place on the topsides, a from the chine (0) to the crown (90 degrees)."""
    w, crown, chine, _ = lines(y)
    return Vector(((w - less) * max(math.cos(a), 0) ** SOFT, y, chine + (crown - less - chine) * math.sin(a) ** SOFT))


def bottom(y, t):
    w, _, chine, keel = lines(y)
    return Vector((w * t, y, keel + (chine - keel) * t ** 1.35))


def outward(y, a):
    e = 0.01
    n = (side(y, a + e) - side(y, a - e)).cross(side(y + e, a) - side(y - e, a))
    return (n if n.x > 0 else -n).normalized()


root = bpy.data.objects.new("Petrel", None)
bpy.context.scene.collection.objects.link(root)

hull = Part("Ship_Hull", under=root)
ys = sorted(set(np.round(np.concatenate([np.linspace(-4.45, -3.9, 5), np.linspace(-3.9, 3.3, 37), np.linspace(3.3, 4.30, 13), [AFT, FORE]]), 3)))
ups = [math.radians(a) for a in (0, 4, 9, 15, 22, 30, 38, 46, 53, 60, 67, 74, 82, 90)]
RIM_AT = 9
DOOR = 3                                                    # so many of the seven strips from the keel out
BAY = [min(ys, key=lambda y: abs(y - at)) for at in (3.10, 3.88)]
for s, base in ((1, 0.0), (-1, 0.5)):
    flip = lambda p: Vector((p.x * s, p.y, p.z))
    U = [(y + 4.5) / 9.0 for y in ys]
    low = [[flip(bottom(y, t)) for t in np.linspace(0, 1, 8)] for y in ys]
    # Under the nose two doors are cut out of her: the searchlight lies behind them.
    hull.grid(low, lambda i, j: (U[i], base + 0.5 * 0.30 * j / 7), "Petrel_Hull", flip=s < 0,
              skip=lambda i, j: j < DOOR and BAY[0] - 0.001 <= ys[i] and ys[i + 1] <= BAY[1] + 0.001)
    high = [[flip(side(y, a)) for a in ups] for y in ys]
    hull.grid(high, lambda i, j: (U[i], base + 0.5 * (0.30 + 0.70 * ups[j] / (math.pi / 2))), "Petrel_Hull", flip=s < 0,
              skip=lambda i, j: j >= RIM_AT and AFT - 0.001 <= ys[i] and ys[i + 1] <= FORE + 0.001)
    # The chine wears a strip of brass, dented by docks.
    rail = [flip(side(y, 0.0)) + Vector((s * 0.008, 0, 0)) for y in np.linspace(-3.4, 3.95, 60)]
    hull.tube(rail, [0.020 + 0.003 * rng.random() for _ in rail], "Petrel_Brass", 6, flat=1.5)
# A joint strip along her back, where the plates of the two sides meet.
for a, b in ((-4.40, AFT - 0.05), (FORE + 0.05, 4.22)):
    P = []
    for y in np.linspace(a, b, max(8, int((b - a) / 0.12))):
        top = side(y, math.pi / 2)
        P.append([top + Vector((x, 0, z)) for x, z in ((-0.034, -0.004), (-0.030, 0.0035), (0.030, 0.0035), (0.034, -0.004))])
    hull.grid(P, lambda i, j: (i * 0.04, 0.17 + 0.0113 * j), "Petrel_Cream", flip=True)
for y in (ys[0], ys[-1]):
    pts = [bottom(y, t) for t in np.linspace(0, 1, 5)] + [side(y, a) for a in ups[1:]]
    pts += [Vector((-p.x, p.y, p.z)) for p in pts[-2:0:-1]]
    if y > 0:
        hull.poly(pts, "Petrel_Brass", normal=(0, y, 0))
        continue
    # The stern is beaten round, not sawn off.
    mid = sum(pts, Vector()) / len(pts)
    P = [[mid + (p - mid) * math.cos(t) + Vector((0, -0.10 * math.sin(t), 0)) for p in pts] for t in np.linspace(0, 1.5, 7)]
    hull.grid(P, lambda i, j: (0.004 * i, 0.3 + 0.01 * j), "Petrel_Hull", closed=True, flip=True)
# Keel: a bar of worn steel to slide up beaches on.
for a, b, many in ((-3.9, BAY[0] - 0.002, 44), (BAY[1] + 0.002, 4.05, 4)):
    hull.tube([bottom(y, 0) + Vector((0, 0, -0.012)) for y in np.linspace(a, b, many)], 0.030, "Petrel_Steel", 6)


# --- inside ------------------------------------------------------------------

FLOOR = 0.36
inside = [y for y in np.linspace(AFT, FORE, 14)]


def lining(y, k):
    """From the floor (k 0) up to the rim (k 1), a hand inside the hull."""
    w, crown, chine, _ = lines(y)
    a0 = math.asin(((FLOOR - chine) / (crown - 0.05 - chine)) ** (1 / SOFT))
    return side(y, a0 + (RIM - a0) * k, 0.05)


for s in (1, -1):
    P = [[Vector((p.x * s, p.y, p.z)) for p in (lining(y, k) for k in np.linspace(0, 1, 7))] for y in inside]
    hull.grid(P, lambda i, j: (inside[i] / 0.8 + (0.4 if s < 0 else 0), j * 0.17), "Petrel_Lining", flip=s > 0)
    # Ribs you can see and count.
    for y in np.linspace(0.38, 2.0, 5):
        hull.tube([Vector((q.x * s - 0.012 * s, q.y, q.z)) for q in (lining(y, k) for k in np.linspace(0, 0.97, 7))], 0.022, "Petrel_Iron", 5, flat=0.8)
        for k in np.linspace(0.10, 0.92, 7):
            q, d = lining(y, k), 0.0
            for dy in (-0.012, 0.012):
                p = Vector(((q.x - 0.030) * s, q.y + dy, q.z))
                hull.tube([p, p + Vector((-0.006 * s, 0, 0.001))], 0.0045, "Petrel_Steel", 5)
    lip = [side(y, RIM) for y in inside]
    lin_ = [lining(y, 1) for y in inside]
    hull.grid([[Vector((a.x * s, a.y, a.z)), Vector((b.x * s, b.y, b.z))] for a, b in zip(lip, lin_)], lambda i, j: (i * 0.2, j * 0.1), "Petrel_Lining", flip=s < 0)
for y, n in ((AFT, 1), (FORE, -1)):
    wall = [lining(y, k) for k in np.linspace(0, 1, 7)]
    top = [side(y, a, 0.0) for a in np.linspace(RIM, math.pi / 2, 6)]
    pts = wall + top
    hull.poly(pts + [Vector((-p.x, p.y, p.z)) for p in reversed(pts)], "Petrel_Lining", 0.8, normal=(0, n, 0), along=(1, 0, 0))
# Under the boards and out to the walls: a dark pan, or her bare outside shows in the gaps.
hull.grid([[Vector((s * (lining(y, 0).x + 0.03), y, FLOOR + 0.001)) for s in (-1, 1)] for y in [AFT - 0.03, *inside, FORE + 0.03]], lambda i, j: (i * 0.2, j * 0.2), "Petrel_Iron", flip=True)
# What follows is seen only from near by (`Ship_Inside`), but for the few things between `afar` and `near`.
SMALL = []
near = lambda: SMALL.append([len(hull.f), None])


def afar():
    SMALL[-1][1] = len(hull.f)


near()
# Floor boards, each its own length and gap.
x, boards = -0.98, []
while x < 0.95:
    wide = 0.13 + 0.035 * rng.random()
    mid = x + wide / 2
    fits = [y for y in np.linspace(AFT + 0.03, FORE - 0.04, 40) if lining(y, 0).x > abs(mid) + wide * 0.35]
    if fits:
        hull.grain = (rng.random(), rng.random())
        middle = Vector((mid, (fits[0] + fits[-1]) / 2, FLOOR + 0.004 * rng.random()))
        hull.slab(middle, (wide - 0.008, fits[-1] - fits[0], 0.03), "Petrel_Wood", 0.006)
        boards.append((middle, wide - 0.014, fits[-1] - fits[0], hull.grain))
        hull.grain = None
        for y in (fits[0] + 0.05, 1.18, fits[-1] - 0.05):
            for dx in (-0.3, 0.3):
                hull.disc((mid + dx * wide, y, FLOOR + 0.0195), (0, 0, 1), 0.0055, "Petrel_Iron", 7, up=(0, 1, 0))
    x += wide

afar()
# A padded rim all round the opening.
pad = [side(y, RIM) for y in np.linspace(AFT, FORE, 24)]
front = [side(FORE, a) for a in np.linspace(RIM, math.pi / 2, 7)]
back = [side(AFT, a) for a in np.linspace(math.pi / 2, RIM, 7)]
loop = [Vector((p.x, p.y, p.z)) for p in back[:-1] + pad + front[1:]]
loop += [Vector((-p.x, p.y, p.z)) for p in reversed(loop[1:-1])]
loop = [p + Vector((0, 0, 0.012)) for p in loop + loop[:2]]
hull.tube(loop, [0.034 + 0.004 * math.sin(i * 1.7) for i in range(len(loop))], "Petrel_Leather", 8, ends=False)

# The dash: one plank, four faces, a padded brow over them.
LEAN = math.radians(20)
panel = Matrix.Rotation(-LEAN, 3, "X")
DASH = Vector((0, 1.93, 0.90))
hull.slab(DASH, (1.16, 0.035, 0.36), "Petrel_Wood", 0.012, panel, 0.6)
brow = [Vector((x, 1.93 + 0.10 - 0.16 * (x / 0.62) ** 2, 1.105 - 0.05 * (x / 0.62) ** 2)) for x in np.linspace(-0.62, 0.62, 15)]
hull.tube(brow, 0.045, "Petrel_Leather", 8, flat=0.7)
hull.grid([[p, Vector((p.x * 0.99, FORE + 0.0, min(p.z, side(FORE, RIM).z + 0.02)))] for p in brow], lambda i, j: (i * 0.2, j * 0.4), "Petrel_Leather", flip=False)
hull.grid([[p, Vector((p.x * 0.99, FORE + 0.0, min(p.z, side(FORE, RIM).z + 0.02) - 0.004))] for p in brow], lambda i, j: (i * 0.2, j * 0.4), "Petrel_Leather", flip=True)
near()
toward = panel @ Vector((0, -1, 0))
aloft = panel @ Vector((0, 0, 1))
DIALS = [(-0.315, 0.010, 0.078), (-0.110, 0.028, 0.095), (0.110, 0.028, 0.095), (0.315, 0.010, 0.078)]
faces = []
for k, (dx, dz, r) in enumerate(DIALS):
    at = DASH + Vector((dx, 0, 0)) + aloft * dz + toward * 0.0195
    hull.disc(at, toward, r, "Petrel_Dials", 32, uv=lambda c, s, k=k: ((k + 0.5 + c * 0.47) / 4, 0.5 + s * 0.47), up=aloft)
    hull.ring(at + toward * 0.004, toward, r + 0.006, 0.010, "Petrel_Brass")
    for i in range(4):
        a = math.pi / 4 + i * math.pi / 2
        hull.disc(at + (Vector((1, 0, 0)) * math.cos(a) + aloft * math.sin(a)) * (r + 0.026) + toward * 0.001, toward, 0.005, "Petrel_Steel", 8, up=aloft)
    faces.append((at, r))
# Switches and a row of stops nobody has labelled.
for i, dx in enumerate((-0.47, -0.43, -0.39, 0.42, 0.47)):
    at = DASH + Vector((dx, 0, 0)) + aloft * (-0.09 + 0.012 * (i % 2)) + toward * 0.018
    hull.lathe([(0, 0.013), (0.006, 0.012), (0.007, 0.0)], "Petrel_Brass", 10, "z", at)
    hull.tube([at, at + toward * 0.022 + aloft * (0.013 if i % 3 else -0.013)], 0.0045, "Petrel_Steel", 6)
for i in range(6):
    at = DASH + Vector((-0.19 + 0.076 * i, 0, 0)) + aloft * -0.115 + toward * 0.017
    out = 0.018 + 0.030 * rng.random()
    hull.tube([at, at + toward * out], 0.005, "Petrel_Steel", 6)
    hull.tube([at + toward * out, at + toward * (out + 0.014)], [0.012, 0.010], "Petrel_Brass", 10)

# The seat: a steel bucket, a cushion somebody has sat in for years.
hull.slab((0, 0.72, 0.52), (0.30, 0.34, 0.30), "Petrel_Iron", 0.03)
tilt = Matrix.Rotation(math.radians(12), 3, "X")
afar()
hull.slab((0, 0.74, 0.735), (0.50, 0.50, 0.13), "Petrel_Leather", 0.055, Matrix.Rotation(math.radians(5), 3, "X"))
for i in range(4):
    hull.slab(Vector((0, 0.455, 0.80)) + tilt @ Vector((0, 0, 0.09 + 0.150 * i)), (0.48 - 0.03 * i, 0.12, 0.148), "Petrel_Leather", 0.050, tilt)
near()
for s in (-1, 1):
    hull.tube([(s * 0.27, 0.46, 0.66), (s * 0.27, 0.42, 0.95), (s * 0.24, 0.32, 1.32)], 0.014, "Petrel_Steel", 6)
    hull.tube([(s * 0.13, 0.52, 1.28), (s * 0.12, 0.545, 1.02), (s * 0.17, 0.60, 0.815)], 0.021, "Petrel_Rubber", 6, flat=0.3)
    # Pedals.
    lean = Matrix.Rotation(math.radians(-25), 3, "X")
    foot = Vector((s * 0.17, 1.78, 0.52))
    hull.slab(foot, (0.115, 0.020, 0.19), "Petrel_Iron", 0.008, lean)
    for k in range(6):
        hull.tube([foot + lean @ Vector((dx, -0.013, -0.075 + 0.030 * k)) for dx in (-0.046, 0.046)], 0.0045, "Petrel_Steel", 5)
    for dx in (-0.07, 0.07):
        hull.tube([foot + Vector((dx, 0.02, 0.02)), foot + Vector((dx, 0.10, 0.10)), foot + Vector((dx, 0.16, 0.26))], 0.008, "Petrel_Steel", 6)
    # Pipes along the wall.
    for k in range(3):
        q = [lining(y, 0.34 + 0.09 * k) for y in np.linspace(0.14, 2.24, 12)]
        hull.tube([Vector((s * (p.x - 0.035 - 0.006 * math.sin(i * 2.1 + k)), p.y, p.z)) for i, p in enumerate(q)], 0.008 + 0.004 * k, "Petrel_Brass" if k == 1 else "Petrel_Iron", 6)

# Left hand: a console with the throttle's quadrant, two more levers, the trim wheel.
def enamel(name):
    hull.chip = name


enamel("grey")
hull.slab((-0.63, 1.34, 0.485), (0.27, 0.76, 0.24), "Petrel_Bits", 0.014)
hull.slab((-0.55, 1.18, 0.635), (0.17, 0.30, 0.10), "Petrel_Bits", 0.016)
for dx in (-0.080, -0.026, 0.026, 0.080):
    arc = [Vector((-0.55 + dx, 1.18 + 0.115 * math.cos(t), 0.675 + 0.085 * math.sin(t))) for t in np.linspace(0, math.pi, 13)]
    for n in (-1, 1):
        hull.poly([p + Vector((n * 0.003, 0, 0)) for p in arc], "Petrel_Iron", normal=(n, 0, 0))
    hull.tube(arc, 0.0045, "Petrel_Brass", 5)
for dx, back, knob in ((-0.053, -0.045, "red"), (0.053, 0.030, "blue")):
    foot, top = Vector((-0.55 + dx, 1.18, 0.70)), Vector((-0.55 + dx, 1.18 + back, 0.845))
    hull.tube([foot, top], 0.006, "Petrel_Steel", 6)
    enamel(knob)
    hull.lathe([(-0.016, 0.0), (-0.012, 0.013), (0.004, 0.018), (0.018, 0.012), (0.022, 0.0)], "Petrel_Bits", 12, "z", top)
hull.plate((-0.55, 1.0285, 0.635), (0.060, 0, 0), (0, 0, 0.015), "THROTTLE")
hub = Vector((-0.475, 1.52, 0.625))
hull.ring(hub, (1, 0, 0), 0.095, 0.011, "Petrel_Iron", 28)
for k in range(5):
    a = k * math.tau / 5 + 0.3
    hull.tube([hub, hub + Vector((0, math.cos(a), math.sin(a))) * 0.092], 0.007, "Petrel_Iron", 6)
hull.tube([hub - Vector((0.05, 0, 0)), hub + Vector((0.016, 0, 0))], 0.017, "Petrel_Brass", 12)
grip = hub + Vector((0, math.cos(0.3), math.sin(0.3))) * 0.092
hull.tube([grip, grip + Vector((0.045, 0, 0))], [0.010, 0.012], "Petrel_Wood", 8)
hull.plate((-0.63, 1.50, 0.6065), (0.055, 0, 0), (0, 0.014, 0), "TRIM")
for k in range(4):
    at = Vector((-0.70 + 0.045 * k, 1.63, 0.605))
    hull.tube([at, at + Vector((0, 0, 0.010))], 0.011, "Petrel_Brass", 10)
    hull.tube([at + Vector((0, 0, 0.008)), at + Vector((0, 0.014 * (1 if k % 3 else -1), 0.036))], 0.0045, "Petrel_Steel", 6)
hull.plate((-0.632, 1.585, 0.6065), (0.055, 0, 0), (0, 0.014, 0), "PUMPS")

# The enamel mug, in a ring screwed to the console's back end.
cup = Vector((-0.705, 1.11, 0.606))
enamel("cream")
hull.lathe([(0.0, 0.0), (0.001, 0.034), (0.008, 0.038), (0.080, 0.041)], "Petrel_Bits", 22, "z", cup)
hull.lathe([(0.010, 0.0), (0.011, 0.035), (0.080, 0.039)], "Petrel_Bits", 22, "z", cup, flip=True)
hull.tube([cup + Vector((-0.040 - 0.026 * math.sin(t), 0, 0.040 + 0.024 * math.cos(t))) for t in np.linspace(0, math.pi, 9)], 0.0045, "Petrel_Bits", 6)
hull.disc(cup + Vector((0, 0, 0.056)), (0, 0, 1), 0.038, "Petrel_Leather", 20, up=(0, 1, 0))
enamel("blue")
hull.ring(cup + Vector((0, 0, 0.081)), (0, 0, 1), 0.040, 0.0024, "Petrel_Bits", 24)
hull.ring(cup + Vector((0, 0, 0.030)), (0, 0, 1), 0.045, 0.004, "Petrel_Brass", 24)

# Under the dash: a shelf of small gauges and painted switches.
SHELF = Vector((0, 1.885, 0.655))
rake = Matrix.Rotation(math.radians(-34), 3, "X")
out, high = rake @ Vector((0, -1, 0)), rake @ Vector((0, 0, 1))
LIP = SHELF - high * 0.100 + out * 0.015      # where a lamp strip hides: panel_light
enamel("grey")
hull.slab(SHELF, (0.94, 0.05, 0.150), "Petrel_Bits", 0.012, rake)
for k in range(4):
    at = SHELF + Vector((-0.150 + 0.100 * k, 0, 0)) + out * 0.0255 + high * 0.022
    a, b, wide, tall = BITS[f"gauge{k}"]
    hull.chip = None
    hull.disc(at, out, 0.036, "Petrel_Bits", 22, uv=lambda c, q, a=a, b=b: ((a + 0.5 + 0.47 * c) / 8, 1 - (b + 0.5 - 0.47 * q) / 8), up=high)
    hull.ring(at + out * 0.002, out, 0.038, 0.005, "Petrel_Brass", 22)
for k, name in enumerate(("cream", "cream", "red", "cream", "cream", "yellow", "yellow", "cream", "red", "cream")):
    at = SHELF + Vector((-0.198 + 0.044 * k, 0, 0)) + out * 0.028 - high * 0.044
    enamel(name)
    tip = Matrix.Rotation(math.radians(14 if k in (0, 3, 4, 7) else -14), 3, "X")
    hull.slab(at, (0.030, 0.018, 0.038), "Petrel_Bits", 0.005, rake @ tip)
for x, word in ((-0.36, "LAMPS"), (0.36, "HEAT")):
    hull.plate(SHELF + Vector((x, 0, 0)) + out * 0.0262 + high * 0.050, (0.052, 0, 0), high * 0.013, word)
    for k in range(3):
        at = SHELF + Vector((x - 0.05 + 0.05 * k, 0, 0)) + out * 0.025 - high * 0.005
        hull.tube([at, at + out * 0.008], 0.012, "Petrel_Brass", 10)
        hull.tube([at, at + out * 0.030 + high * (0.014 if (k + (x > 0)) % 2 else -0.014)], 0.005, "Petrel_Steel", 6)
hull.plate(SHELF + Vector((-0.36, 0, 0)) + out * 0.0262 - high * 0.050, (0.050, 0, 0), high * 0.0145, "tape")
# A row of jewels along the top of the dash, and a card tucked into its edge.
for k, name in enumerate(("green", "green", "yellow", "red", "blue")):
    at = DASH + Vector((-0.10 + 0.05 * k, 0, 0)) + aloft * 0.148 + toward * 0.018
    hull.ring(at, toward, 0.0095, 0.003, "Petrel_Brass", 14)
    enamel(name)
    hull.disc(at + toward * 0.004, toward, 0.009, "Petrel_Bits", 12, up=aloft)
slant = Matrix.Rotation(math.radians(7), 3, toward)
hull.plate(DASH + Vector((0.485, 0, 0)) + aloft * 0.095 + toward * 0.024, slant @ Vector((0.072, 0, 0)), slant @ (aloft * 0.036), "card")
hull.plate(DASH + Vector((-0.43, 0, 0)) + aloft * -0.135 + toward * 0.0185, (0.045, 0, 0), aloft * 0.011, "PITCH")

# The compass, standing on the brow where the eye finds it.
bowl = Vector((0, 1.985, 1.158))
hull.tube([bowl + Vector((0, 0.01, -0.05)), bowl + Vector((0, 0.005, -0.02))], [0.030, 0.018], "Petrel_Brass", 12)
hull.lathe([(-0.034, 0.0), (-0.030, 0.026), (0.0, 0.040), (0.026, 0.038), (0.034, 0.030)], "Petrel_Iron", 20, "y", bowl, flip=False)
hull.lathe([(-0.034, 0.030), (-0.026, 0.038), (0.0, 0.040), (0.030, 0.026), (0.034, 0.0)], "Petrel_Iron", 20, "y", bowl)
hull.disc(bowl + Vector((0, -0.036, 0)), (0, -1, 0), 0.030, "Petrel_Dials", 20, uv=lambda c, q: ((3.5 + c * 0.47) / 4, 0.5 + q * 0.47))
hull.ring(bowl + Vector((0, -0.036, 0)), (0, -1, 0), 0.031, 0.004, "Petrel_Brass", 20)

# Binoculars left lying in front of the brow, and a coil of line.
for dx in (-0.032, 0.032):
    at = Vector((0.33 + dx, 2.135, 1.085))
    hull.lathe([(-0.075, 0.0), (-0.074, 0.015), (-0.045, 0.017), (-0.040, 0.023), (0.020, 0.024), (0.060, 0.030), (0.078, 0.030), (0.074, 0.026), (0.070, 0.0)], "Petrel_Leather", 16, "y", at, flip=False)
    hull.ring(at + Vector((0, 0.076, 0)), (0, 1, 0), 0.028, 0.0028, "Petrel_Brass", 16)
    hull.ring(at + Vector((0, -0.074, 0)), (0, 1, 0), 0.015, 0.0025, "Petrel_Brass", 14)
hull.tube([(0.30, 2.12, 1.090), (0.36, 2.12, 1.090)], 0.007, "Petrel_Brass", 8)

# Right hand: the locker with the chart on it, a radio, its wire.
hull.grain = (0.3, 0.1)
hull.slab((0.67, 1.10, 0.50), (0.30, 0.46, 0.26), "Petrel_Wood", 0.012)
hull.slab((0.67, 1.10, 0.640), (0.32, 0.48, 0.022), "Petrel_Wood", 0.007)
hull.grain = None
for y in (0.95, 1.25):
    hull.slab((0.515, y, 0.640), (0.008, 0.035, 0.050), "Petrel_Brass", 0.003)
hull.tube([(0.514, 1.05, 0.565), (0.498, 1.07, 0.555), (0.498, 1.13, 0.555), (0.514, 1.15, 0.565)], 0.006, "Petrel_Brass", 6)
quarter = Matrix.Rotation(math.radians(80), 3, "Z")
sheet = []
for i, a in enumerate(np.linspace(-1, 1, 13)):
    lift = 0.6535 + 0.004 * abs(math.sin(a * 4.7)) + 0.030 * max(0, abs(a) - 0.80) ** 1.2
    sheet.append([Vector((0.665, 1.10, lift)) + quarter @ Vector((a * 0.20, b * 0.135, 0)) for b in (-1, 0, 1)])
for flip in (False, True):
    drop = 0.0015 if flip else 0.0
    hull.chip = None
    hull.grid([[p - Vector((0, 0, drop)) for p in row] for row in sheet], lambda i, j: ((0.02 + i / 12 * 3.96) / 8, 1 - (3.98 - j / 2 * 3.96) / 8), "Petrel_Bits", flip=not flip)
hull.tube([(0.60, 0.98, 0.667), (0.70, 1.06, 0.667)], [0.0045, 0.0045], "Petrel_Brass", 6)            # a pencil
enamel("grey")
hull.slab((0.74, 1.63, 0.505), (0.28, 0.24, 0.29), "Petrel_Bits", 0.014)
hull.plate((0.74, 1.5085, 0.625), (0.050, 0, 0), (0, 0, 0.0125), "RADIO")
hull.disc((0.67, 1.509, 0.55), (0, -1, 0), 0.034, "Petrel_Dials", 20, uv=lambda c, q: ((3.5 + c * 0.47) / 4, 0.5 + q * 0.47))
hull.ring((0.67, 1.508, 0.55), (0, -1, 0), 0.036, 0.004, "Petrel_Brass", 20)
for k in range(6):
    hull.slab((0.785, 1.509, 0.585 - 0.016 * k), (0.095, 0.006, 0.007), "Petrel_Iron", 0.002)
for x, q in ((0.645, 0.013), (0.70, 0.016), (0.76, 0.013), (0.82, 0.011)):
    hull.tube([(x, 1.51, 0.445), (x, 1.485, 0.445)], [q, q * 0.85], "Petrel_Rubber", 12)
# The receiver, hung on the radio's side by its hook, and the curl of its wire.
hull.tube([(0.590, 1.60, 0.52), (0.583, 1.60, 0.545), (0.583, 1.60, 0.60), (0.590, 1.60, 0.625)], [0.020, 0.013, 0.013, 0.020], "Petrel_Rubber", 10)
curl = [Vector((0.585 + 0.010 * math.cos(t * 40) + 0.05 * t, 1.60 - 0.09 * t + 0.010 * math.sin(t * 40), 0.515 - 0.42 * t * (1 - t) - 0.05 * t)) for t in np.linspace(0, 1, 90)]
hull.tube(curl, 0.0032, "Petrel_Rubber", 5)

# A red hose for warm air, ribbed, from the shelf down through the floor.
enamel("red")
way = through([(0.36, 1.93, 0.62), (0.40, 1.99, 0.55), (0.42, 2.02, 0.46), (0.42, 2.10, 0.39)], 60)
hull.tube([Vector(q) for q in way], [0.036 + 0.004 * math.cos(i * math.pi * 0.72) for i in range(60)], "Petrel_Bits", 12, scale=0.3)
# The fire bottle, strapped to the left wall behind the seat.
wall = lining(0.42, 0.30)
at = Vector((-(wall.x - 0.085), 0.42, 0.45))
hull.lathe([(0.0, 0.0), (0.004, 0.050), (0.018, 0.058), (0.27, 0.058), (0.31, 0.040), (0.325, 0.020), (0.33, 0.0)], "Petrel_Bits", 22, "z", at, scale=0.3)
hull.tube([at + Vector((0, 0, 0.32)), at + Vector((0, 0, 0.37))], 0.016, "Petrel_Brass", 10)
hull.tube([at + Vector((0, 0, 0.365)), at + Vector((0.05, 0.03, 0.375)), at + Vector((0.075, 0.045, 0.33)), at + Vector((0.068, 0.040, 0.16))], 0.007, "Petrel_Rubber", 6)
for z in (0.07, 0.22):
    hull.ring(at + Vector((0, 0, z)), (0, 0, 1), 0.060, 0.0045, "Petrel_Steel", 22)
# A canvas bag with rolled charts in it, on the right.
wall = lining(0.45, 0.35)
at = Vector((wall.x - 0.115, 0.45, 0.60))
enamel("canvas")
hull.slab(at, (0.13, 0.36, 0.26), "Petrel_Bits", 0.045, Matrix.Rotation(math.radians(-10), 3, "Y"), 0.6)
hull.slab(at + Vector((-0.048, 0, 0.055)), (0.055, 0.37, 0.13), "Petrel_Bits", 0.022, Matrix.Rotation(math.radians(-10), 3, "Y"), 0.6)
for dy in (-0.10, 0.10):
    hull.slab(at + Vector((-0.078, dy, 0.00)), (0.006, 0.022, 0.16), "Petrel_Leather", 0.002, Matrix.Rotation(math.radians(-10), 3, "Y"))
enamel("cream")
for dy, tip, q in ((-0.06, 0.30, 0.021), (0.02, 0.36, 0.017), (0.09, 0.26, 0.024)):
    foot = at + Vector((0.02, dy, 0.02))
    hull.tube([foot, foot + Vector((-0.03, dy * 0.4, tip))], q, "Petrel_Bits", 12)
# Lap straps thrown across the cushion, with their buckle.
for s in (-1, 1):
    hull.tube([(s * 0.255, 0.60, 0.72), (s * 0.235, 0.63, 0.795), (s * 0.13, 0.76, 0.812), (s * 0.05, 0.86 + 0.03 * s, 0.812)], 0.021, "Petrel_Rubber", 6, flat=0.25)
    hull.slab((s * 0.045, 0.865 + 0.03 * s, 0.818), (0.050, 0.055, 0.010), "Petrel_Steel", 0.003, Matrix.Rotation(math.radians(-45 * s), 3, "Z"))
hull.chip = None
afar()

# --- wings, fin, windows ------------------------------------------------------

def section(many=15, hinge=None):
    """A wing cut through, for a chord of 1 and a thickness of 1: along, up.
    Round nose, thickest a third back, a trailing edge you could hold. At the
    hinge a groove, where rudder or elevator is hung."""
    c = [(1 - math.cos(math.pi * k / many)) / 2 for k in range(many + 1)]
    if hinge:
        c = sorted([x for x in c if abs(x - hinge) > 0.03] + [hinge - 0.012, hinge - 0.004, hinge + 0.004, hinge + 0.012])
    half = lambda x: 5 * (0.2969 * math.sqrt(x) - 0.1260 * x - 0.3516 * x * x + 0.2843 * x**3 - 0.1015 * x**4) + 0.035 * x
    deep = lambda x: 0.72 if hinge and abs(x - hinge) < 0.006 else 1.0
    bend = lambda x: 0.10 * 4 * x * (1 - x)
    top = [(x, (half(x) + bend(x)) * deep(x)) for x in reversed(c)]
    low = [(x, (-half(x) + bend(x)) * deep(x)) for x in c[1:]]
    return top + low


def wing(part, knots, mat, many=22, tip=0.0, root=0.0, flare=0.0, drum=0.0, hinge=None, scale=3.0):
    """A wing, a fin or a strut. Each knot: the middle of the section (x, y, z),
    its length and its thickness in metres. `tip` rounds off that many metres at
    the end; `root` swells the last bit before the hull, by `flare` metres;
    `drum`: the end becomes a round of that radius over the last 0.35 m."""
    R = through(knots, many * 2)
    far = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(R[:, :3], axis=0), axis=1))])
    all_ = far[-1]
    # Rows close together where the shape turns quickly.
    marks = list(np.linspace(0, all_ - tip, many))
    if tip:
        marks += [all_ - tip + tip * math.sin(a) for a in np.linspace(0, math.pi / 2, 9)[1:]]
    cut = section(hinge=hinge)
    rows = []
    for u in marks:
        x, y, z, chord, thick = (np.interp(u, far, R[:, k]) for k in range(5))
        a, b = (np.array([np.interp(min(max(u + e, 0), all_), far, R[:, k]) for k in range(3)]) for e in (-0.03, 0.03))
        along = Vector(b - a).normalized()
        back = Vector((0, -1, 0))
        up = along.cross(back).normalized()
        if up.z < -0.2 or (abs(up.z) <= 0.2 and up.x < 0):
            up = -up
        if tip and u > all_ - tip:
            k = math.sqrt(max(1 - ((u - all_ + tip) / tip) ** 2, 0.0))
            chord, thick = chord * max(k, 0.03), thick * max(k, 0.03) ** 0.8
        if root:
            k = math.exp(-((u / root) ** 2))
            chord, thick = chord + 1.6 * flare * k, thick + flare * k
        m = 0.0
        if drum:
            m = min(max((u - all_ + 0.35) / 0.35, 0), 1)
            m = m * m * (3 - 2 * m)
        row = []
        for n, (c, t) in enumerate(cut):
            p = Vector((x, y, z)) + back * ((c - 0.46) * chord) + up * (t * thick)
            if m:
                w = math.pi * n / (len(cut) - 1) * 2
                p = p.lerp(Vector((x, y, z)) + back * (math.cos(w) * drum) + up * (math.sin(w) * drum), m)
            row.append(p)
        rows.append(row)
    lap = [0.0]
    for (a, b), (c, d) in zip(cut, cut[1:] + cut[:1]):
        lap.append(lap[-1] + math.hypot((a - c) * R[0][3], (b - d) * R[0][4]))
    k = len(cut) // 4
    seen = (rows[1][k] - rows[0][k]).cross(rows[0][k + 1] - rows[0][k]).dot(rows[0][k] - sum(rows[0], Vector()) / len(cut))
    paint = mat if isinstance(mat, str) else lambda i, j: mat[1] if min(cut[j][0], cut[(j + 1) % len(cut)][0]) >= hinge - 0.005 else mat[0]
    part.grid(rows, lambda i, j: (marks[i] / scale + 0.2, lap[j] / scale + 0.1), paint, closed=True, flip=seen < 0)
    part.poly(rows[-1], mat if isinstance(mat, str) else mat[0], scale, normal=Vector(R[-1][:3]) - Vector(R[-3][:3]))


def strut(part, foot, top, chord, thick, out_foot, out_top):
    """A streamlined brace, bolted to a plate at each end."""
    foot, top = Vector(foot), Vector(top)
    k = top - foot
    a, b = foot + k * 0.06, top - k * 0.06
    wing(part, [(*a.lerp(b, t), chord * (0.72 + 0.28 * math.sin(math.pi * t)), thick) for t in np.linspace(0, 1, 5)], "Petrel_Cream", 9)
    for p, q, n in ((foot, a, Vector(out_foot)), (top, b, Vector(out_top))):
        n.normalize()
        turn = n.to_track_quat("Z", "Y").to_matrix()
        part.slab(p, (chord * 0.75, chord * 1.35, 0.022), "Petrel_Steel", 0.008, turn)
        for dy in (-1, 1):
            part.tube([p + turn @ Vector((0, dy * chord * 0.48, 0.008)), p + turn @ Vector((0, dy * chord * 0.48, 0.020))], 0.011, "Petrel_Iron", 6)
        part.tube([p, p.lerp(q, 1.6)], [0.026, 0.022], "Petrel_Steel", 8)
        side_ = Vector((0, 1, 0))
        pin = p.lerp(q, 0.75)
        part.tube([pin - side_ * 0.045, pin + side_ * 0.045], 0.013, "Petrel_Iron", 8)


POD = Vector((2.93, -0.72, 1.44))
TRIM = ("Petrel_Cream", "Petrel_Ink")
for s in (1, -1):
    # The wing: out of the shoulder of the hull, and round at the end, where the engine turns.
    wing(hull, [(s * 0.62, -0.86, 1.13, 1.86, 0.30), (s * 1.00, -0.84, 1.30, 1.74, 0.285), (s * 1.45, -0.81, 1.42, 1.58, 0.265),
                (s * 1.90, -0.77, 1.465, 1.40, 0.245), (s * 2.25, -0.74, 1.46, 1.16, 0.26), (s * 2.52, POD.y, POD.z, 0.80, 0.30)],
         "Petrel_Cream", 26, root=0.62, flare=0.11, drum=0.205, hinge=0.76)
    hull.tube([(s * 2.50, POD.y, POD.z), (s * 2.565, POD.y, POD.z)], 0.215, "Petrel_Steel", 28)
    hull.tube([(s * 2.55, POD.y, POD.z), (s * 2.62, POD.y, POD.z)], 0.185, "Petrel_Iron", 24)
    for k in range(10):
        a = k * math.tau / 10
        hull.tube([(s * 2.560, POD.y + 0.200 * math.cos(a), POD.z + 0.200 * math.sin(a)), (s * 2.574, POD.y + 0.200 * math.cos(a), POD.z + 0.200 * math.sin(a))], 0.009, "Petrel_Iron", 6)
    foot, n = side(-0.78, math.radians(13)), outward(-0.78, math.radians(13))
    strut(hull, (s * foot.x, foot.y, foot.z), (s * 1.80, -0.78, 1.375), 0.17, 0.062, (s * n.x, n.y, n.z), (0, 0, -1))
    # The tailplane, braced from below.
    wing(hull, [(s * 0.02, -3.74, 1.03, 1.16, 0.175), (s * 0.40, -3.76, 1.05, 1.08, 0.165), (s * 0.90, -3.80, 1.085, 0.94, 0.145), (s * 1.52, -3.85, 1.13, 0.74, 0.115)],
         TRIM, 16, tip=0.24, root=0.34, flare=0.06, hinge=0.62)
    foot, n = side(-3.62, math.radians(6)), outward(-3.62, math.radians(6))
    strut(hull, (s * foot.x, foot.y, foot.z), (s * 0.80, -3.66, 1.00), 0.085, 0.034, (s * n.x, n.y, n.z), (0, 0, -1))
    # Round windows of the hold, lit from within after dark.
    for y in (-0.62, -1.22, -1.80):
        a = math.radians(33)
        at, n = side(y, a), outward(y, a)
        at, n = Vector((at.x * s, at.y, at.z)), Vector((n.x * s, n.y, n.z))
        r = 0.135 if y > -1.7 else 0.115
        hull.disc(at + n * 0.006, n, r, "Emissive_Fresnel", 24)
        hull.ring(at + n * 0.008, n, r, 0.020, "Petrel_Brass", 24)
        for k in range(8):
            t = n.orthogonal().normalized()
            hull.disc(at + n * 0.029 + (t * math.cos(k * math.tau / 8) + n.cross(t) * math.sin(k * math.tau / 8)) * r, n, 0.006, "Petrel_Steel", 6)
# The fin, with its rudder, and a long fillet forward along her back.
wing(hull, [(0, -3.20, 1.02, 2.30, 0.21), (0, -3.42, 1.30, 1.92, 0.205), (0, -3.62, 1.65, 1.60, 0.190), (0, -3.76, 2.05, 1.36, 0.165), (0, -3.86, 2.62, 1.12, 0.130)],
     TRIM, 18, tip=0.34, root=0.36, flare=0.05, hinge=0.62)
# A brass cap on the nose, a cleat behind it, a hoop to lift her by.
hull.lathe([(4.12, 0.150), (4.20, 0.142), (4.27, 0.118), (4.325, 0.080), (4.352, 0.036), (4.358, 0.0)], "Petrel_Brass", 28, at=(0, 0, 0.49))
z = lines(3.15)[1]
hull.tube([(0, 3.02, z + 0.055), (0, 3.28, z + 0.045)], [0.020, 0.016], "Petrel_Iron", 8)
for dy in (3.10, 3.20):
    hull.tube([(0, dy, z - 0.03), (0, dy, z + 0.05)], 0.017, "Petrel_Iron", 8)
hull.tube([(0, -0.30 - 0.12 * math.cos(a), 1.43 + 0.11 * math.sin(a)) for a in np.linspace(0, math.pi, 9)], 0.015, "Petrel_Steel", 7)
# The bay the searchlight folds into: walls up from the edges of the doors, and a roof.
ROOF = 0.34
edge = [bottom(y, DOOR / 7) for y in ys if BAY[0] - 0.001 <= y <= BAY[1] + 0.001]
for s in (1, -1):
    for a, b in zip(edge, edge[1:]):
        hull.poly([(a.x * s, a.y, a.z), (b.x * s, b.y, b.z), (b.x * s, b.y, ROOF), (a.x * s, a.y, ROOF)], "Petrel_Lining", 0.8, normal=(-s, 0, 0), along=(0, 1, 0))
for y, n in ((BAY[0], 1), (BAY[1], -1)):
    low = [bottom(y, j / 7) for j in range(DOOR + 1)]
    wide = low[-1].x
    hull.poly([(wide, y, ROOF), (-wide, y, ROOF)] + [(-q.x, y, q.z) for q in reversed(low)] + [(q.x, y, q.z) for q in low[1:]], "Petrel_Lining", 0.8, normal=(0, n, 0), along=(1, 0, 0))
hull.poly([(edge[0].x, edge[0].y, ROOF), (-edge[0].x, edge[0].y, ROOF), (-edge[-1].x, edge[-1].y, ROOF), (edge[-1].x, edge[-1].y, ROOF)], "Petrel_Lining", 0.8, normal=(0, 0, -1), along=(0, 1, 0))
# Two ribs across the roof, and the bracket the arm hangs from.
for y in (3.36, 3.60):
    hull.tube([(-bottom(y, DOOR / 7).x, y, ROOF - 0.015), (bottom(y, DOOR / 7).x, y, ROOF - 0.015)], 0.016, "Petrel_Iron", 6)
SHOULDER = Vector((0, 3.18, 0.21))
for s in (1, -1):
    hull.slab(SHOULDER + Vector((s * 0.088, 0, 0.055)), (0.014, 0.10, 0.16), "Petrel_Iron", 0.004)
hull_o = hull.make()


def mark(name, at, under, turn=0.0, scale=1.0):
    """A place the game looks for by name; its -Z there is +Y here."""
    e = bpy.data.objects.new(name, None)
    bpy.context.scene.collection.objects.link(e)
    e.matrix_world = Matrix.Translation(Vector(at)) @ Matrix.Rotation(turn, 4, "Z") @ Matrix.Scale(scale, 4)
    e.parent = under
    e.matrix_parent_inverse = under.matrix_world.inverted()



# --- the searchlight on its arm ---------------------------------------------------
# Folded up as it is built. ship_lights.rs turns the parts by name, each about its own origin: the two halves of the arm and
# the lamp about x, the ring about z, the doors about y, which runs along their hinges.
UPPER, FORE_ARM, HANG = 0.56, 0.44, 0.165
FOLDED = math.radians(-168)         # which way the forearm lies when folded: back, and a little down

doors = []
for s, tag, base in ((1, "R", 0.0), (-1, "L", 0.5)):
    rows = [y for y in ys if BAY[0] - 0.001 <= y <= BAY[1] + 0.001]
    at = [y + (0.004 if y == rows[0] else -0.004 if y == rows[-1] else 0) for y in rows]
    across = [0.012, 1 / 7, 2 / 7, DOOR / 7 - 0.008]
    place = lambda y, t: Vector((bottom(y, t).x * s, y, bottom(y, t).z))
    first, last = place(at[0], across[-1]), place(at[-1], across[-1])
    long = (last - first).normalized()
    wide = (Vector((1, 0, 0)) - long * long.x).normalized()
    turn = Matrix((wide, long, wide.cross(long))).transposed()
    door = Part(f"Ship_Lamp_Door_{tag}", first, root, turn)
    here = lambda p: turn.transposed() @ (p - first)
    skin = [[here(place(y, t)) for t in across] for y in at]
    back = [[p + Vector((0, 0, 0.014)) for p in row] for row in skin]
    door.grid(skin, lambda i, j: ((at[i] + 4.5) / 9.0, base + 0.5 * 0.30 * across[j]), "Petrel_Hull", flip=s < 0)
    door.grid(back, lambda i, j: (i * 0.1, j * 0.1), "Petrel_Cream", flip=s > 0)
    for line, over, n in (([r_[0] for r_ in skin], [r_[0] for r_ in back], (-s, 0, 0)), ([r_[-1] for r_ in skin], [r_[-1] for r_ in back], (s, 0, 0)),
                          (skin[0], back[0], (0, -1, 0)), (skin[-1], back[-1], (0, 1, 0))):
        for a, b, c, d in zip(line, line[1:], over[1:], over):
            door.poly([a, b, c, d], "Petrel_Brass", normal=n)
    if s > 0:       # her keel runs on across the door that closes last
        door.tube([here(bottom(y, 0) + Vector((0, 0, -0.012))) for y in np.linspace(BAY[0] + 0.002, BAY[1] - 0.002, 10)], 0.030, "Petrel_Steel", 6)
    # A stiffener inside, and the hinge.
    door.tube([back[1][1] + Vector((0, 0, 0.006)), back[-2][1] + Vector((0, 0, 0.006))], 0.010, "Petrel_Iron", 6)
    for k in (0.12, 0.5, 0.88):
        q = here(first.lerp(last, k))
        door.tube([q + Vector((0, -0.035, 0.010)), q + Vector((0, 0.035, 0.010))], 0.012, "Petrel_Steel", 8)
    doors.append(door.make())

tilt = lambda a: Matrix.Rotation(a, 3, "X")


def pivot(part, at, half, r, mat="Petrel_Brass"):
    """A drum across the arm with a bolt's head on both ends."""
    part.lathe([(-half, 0.0), (-half, r * 0.86), (-half + 0.006, r), (half - 0.006, r), (half, r * 0.86), (half, 0.0)], mat, 20, "x", at, flip=True)
    for s in (1, -1):
        part.lathe([(0, 0.0), (0, r * 0.42), (0.009, r * 0.38), (0.009, 0.0)] if s > 0 else [(-0.009, 0.0), (-0.009, r * 0.38), (0, r * 0.42), (0, 0.0)], "Petrel_Steel", 6, "x", Vector(at) + Vector((s * half, 0, 0)), smooth=False, flip=True)


upper = Part("Ship_Search_Upper", SHOULDER, root)
pivot(upper, (0, 0, 0), 0.078, 0.036)
for s in (1, -1):                   # two rails, so that the forearm folds in between
    upper.tube([(s * 0.056, 0.0, 0), (s * 0.056, UPPER, 0)], [0.021, 0.017], "Petrel_Ink", 12)
    upper.ring((s * 0.056, 0.07, 0), (0, 1, 0), 0.021, 0.004, "Petrel_Brass", 14)
    upper.ring((s * 0.056, UPPER - 0.06, 0), (0, 1, 0), 0.018, 0.004, "Petrel_Brass", 14)
for y in (0.15, 0.27):
    upper.tube([(-0.056, y, 0.0), (0.056, y, 0.0)], 0.010, "Petrel_Steel", 8)
upper.tube([(0.0, 0.0, 0.040), (0.0, 0.10, 0.026), (0.020, 0.18, 0.018), (0.034, 0.30, 0.020), (0.036, 0.46, 0.020), (0.036, UPPER, 0.030)], 0.0075, "Petrel_Rubber", 8)
# The ram that pushes it out: a cylinder and its polished rod.
upper.tube([(0, 0.04, 0.052), (0, 0.17, 0.034)], 0.016, "Petrel_Iron", 10)
upper.tube([(0, 0.16, 0.0355), (0, 0.27, 0.012)], 0.0085, "Petrel_Steel", 8)
upper_o = upper.make()
bpy.context.view_layer.update()

ELBOW = SHOULDER + Vector((0, UPPER, 0))
fore = Part("Ship_Search_Fore", ELBOW, upper_o, tilt(FOLDED))
pivot(fore, (0, 0, 0), 0.080, 0.030)
fore.tube([(0, 0.0, 0), (0, 0.05, 0), (0, FORE_ARM - 0.03, 0)], [0.027, 0.024, 0.019], "Petrel_Ink", 14)
fore.ring((0, 0.075, 0), (0, 1, 0), 0.023, 0.005, "Petrel_Brass", 16)
fore.ring((0, FORE_ARM - 0.055, 0), (0, 1, 0), 0.020, 0.005, "Petrel_Brass", 16)
fore.tube([(0.030, -0.005, 0.030), (0.032, 0.06, 0.012), (0.027, 0.16, 0.004), (0.025, 0.30, 0.004), (0.022, FORE_ARM - 0.04, 0.010), (0.014, FORE_ARM, 0.012)], 0.007, "Petrel_Rubber", 8)
for y in (0.12, 0.22, 0.32):
    fore.ring((0, y, 0), (0, 1, 0), 0.0245, 0.0025, "Petrel_Steel", 14)
pivot(fore, (0, FORE_ARM, 0), 0.030, 0.026)
fore_o = fore.make()
bpy.context.view_layer.update()

WRIST = ELBOW + tilt(FOLDED) @ Vector((0, FORE_ARM, 0))
R = 0.096                           # the housing
ring = Part("Ship_Search_Ring", WRIST, fore_o)
ring.lathe([(-0.046, 0.0), (-0.046, 0.042), (-0.040, 0.050), (-0.030, 0.050), (-0.024, 0.042), (-0.020, 0.028), (0.0, 0.024), (0.004, 0.0)], "Petrel_Brass", 24, "z")
for k in range(8):                  # its cogs show under the brass
    a = k * math.tau / 8
    ring.lathe([(-0.042, 0.0), (-0.042, 0.006), (-0.028, 0.006), (-0.028, 0.0)], "Petrel_Steel", 6, "z", (0.050 * math.cos(a), 0.050 * math.sin(a), 0))
for s in (1, -1):                   # the fork
    ring.tube([(s * 0.030, 0, -0.036), (s * 0.080, 0, -0.038), (s * (R + 0.018), 0, -0.058), (s * (R + 0.026), 0, -0.095), (s * (R + 0.026), 0, -HANG)], [0.013, 0.013, 0.013, 0.012, 0.012], "Petrel_Steel", 10, flat=1.5)
    ring.lathe([(-0.010, 0.0), (-0.010, 0.026), (-0.004, 0.030), (0.004, 0.030), (0.010, 0.026), (0.010, 0.0)], "Petrel_Brass", 18, "x", (s * (R + 0.026), 0, -HANG), flip=True)
# The cable goes down one side of the fork and in at the trunnion.
ring.tube(through([(0.014, -0.012, 0.0), (0.050, -0.030, -0.030), (R + 0.030, -0.026, -0.066), (R + 0.044, -0.014, -0.110), (R + 0.044, 0.0, -HANG)], 16), 0.0065, "Petrel_Rubber", 8)
ring_o = ring.make()
bpy.context.view_layer.update()

lamp = Part("Ship_Search_Lamp", WRIST + Vector((0, 0, -HANG)), ring_o)
# A drum of blue enamel with cooling fins behind, a brass bezel, and glass with ribs. It turns about a place near its
# back, so that tipped steeply down nothing of it comes up into the ring.
lamp.lathe([(-0.062, 0.0), (-0.060, 0.026), (-0.050, 0.046), (-0.036, 0.060)], "Petrel_Ink", 32)
for k in range(4):
    y = -0.034 + 0.015 * k
    lamp.lathe([(y, 0.056), (y, 0.076 + 0.004 * k), (y + 0.006, 0.076 + 0.004 * k), (y + 0.006, 0.056)], "Petrel_Iron", 28)
lamp.lathe([(-0.036, 0.058), (0.022, 0.062), (0.026, R - 0.004), (0.034, R), (0.130, R), (0.136, R - 0.002)], "Petrel_Ink", 36)
lamp.lathe([(0.126, R), (0.130, R + 0.009), (0.162, R + 0.009), (0.170, R + 0.004), (0.168, R - 0.007), (0.152, R - 0.011)], "Petrel_Brass", 36)
wide = R - 0.011
ribs = [(0.152, wide)]
for k in range(6):
    ribs += [(0.153 + 0.002 * k, wide * (1 - k / 6) * 0.995), (0.160 + 0.002 * k, wide * (1 - (k + 0.7) / 6))]
lamp.lathe([*ribs, (0.170, 0.0)], "Emissive_Fresnel", 32)
for k in range(8):                  # screws round the bezel
    a = (k + 0.5) * math.tau / 8
    lamp.lathe([(0.166, 0.006), (0.173, 0.005), (0.174, 0.0)], "Petrel_Steel", 6, "y", ((R + 0.001) * math.cos(a), 0, (R + 0.001) * math.sin(a)), smooth=False)
for s in (1, -1):                   # trunnions, a grip behind
    lamp.lathe([(-0.040, 0.0), (-0.040, 0.016), (0.018, 0.016), (0.018, 0.0)], "Petrel_Brass", 14, "x", (s * R, 0, 0), flip=True)
lamp.tube([(-0.040, -0.044, -0.018), (-0.040, -0.082, -0.022), (0.040, -0.082, -0.022), (0.040, -0.044, -0.018)], 0.006, "Petrel_Steel", 8)
lamp_o = lamp.make()
bpy.context.view_layer.update()
search = [upper_o, fore_o, ring_o, lamp_o]
mark("Ship_Lamp_1", lamp_o.matrix_world @ Vector((0, 0.172, 0)), lamp_o)

# --- the hood -----------------------------------------------------------------


def arch(y):
    """How high the glass stands over the rim."""
    knots = ((AFT, 0.25), (0.45, 0.50), (0.85, 0.62), (1.25, 0.63), (SPLIT, 0.55), (1.95, 0.30), (FORE, 0.03))
    return float(np.interp(y, *zip(*knots))) if False else _smooth(knots, y)


def _smooth(k, y):
    x, v = np.array(k).T
    d = np.gradient(v, x)
    i = min(max(np.searchsorted(x, y, "right") - 1, 0), len(x) - 2)
    h = x[i + 1] - x[i]
    t = min(max((y - x[i]) / h, 0), 1)
    return (2 * t**3 - 3 * t**2 + 1) * v[i] + (t**3 - 2 * t**2 + t) * h * d[i] + (-2 * t**3 + 3 * t**2) * v[i + 1] + (t**3 - t**2) * h * d[i + 1]


def dome(y, a):
    """a from 0 at the right rim to pi at the left."""
    r = side(y, RIM)
    c, s = math.cos(a), math.sin(a)
    return Vector((math.copysign(abs(c) ** 0.85, c) * (r.x + 0.012), y, r.z + 0.03 + arch(y) * s ** 0.80))


def glaze(part, y0, y1, hoops, off):
    many = max(4, int((y1 - y0) / 0.10))
    P = [[dome(y, a) - off for a in np.linspace(0, math.pi, 25)] for y in np.linspace(y0, y1, many)]
    part.grid(P, lambda i, j: (i * 0.1, j * 0.1), "Petrel_Glass", flip=True)
    for y, r in hoops:
        part.tube([dome(y, a) - off for a in np.linspace(0, math.pi, 29)], r, "Petrel_Cream", 6, flat=0.8)
    for a in (math.radians(48), math.radians(132)):
        part.tube([dome(y, a) - off for y in np.linspace(y0, y1, many)], 0.012, "Petrel_Cream", 6)
    for a in (0.0, math.pi):
        part.tube([dome(y, a) - off for y in np.linspace(y0, y1, many)], 0.021, "Petrel_Cream", 6)


screen = Part("Ship_Screen", under=root)
glaze(screen, SPLIT + 0.02, FORE, ((SPLIT + 0.02, 0.020), (FORE, 0.018)), Vector())
screen_o = screen.make()
at = Vector((0, 0.8, 1.3))
hood = Part("Ship_Hood", at, root)
glaze(hood, AFT, SPLIT - 0.02, ((AFT, 0.018), (0.62, 0.013), (1.10, 0.013), (SPLIT - 0.02, 0.020)), at)
# The handle to slide her hood by: a bent brass bar on two feet, screwed to the hoop.
BAR = [dome(1.485, math.radians(a)) - at - Vector((0, 0, d)) for a, d in ((78, 0.016), (78.6, 0.050), (81, 0.062), (90, 0.066), (99, 0.062), (101.4, 0.050), (102, 0.016))]
hood.tube(BAR, [0.010, 0.009, 0.009, 0.010, 0.009, 0.009, 0.010], "Petrel_Brass", 8)
for a in (78, 102):
    foot = dome(1.485, math.radians(a)) - at - Vector((0, 0, 0.020))
    hood.slab(foot, (0.062, 0.030, 0.008), "Petrel_Brass", 0.003)
    for dx in (-0.021, 0.021):
        hood.tube([foot + Vector((dx, 0, -0.003)), foot + Vector((dx, 0, -0.008))], 0.0055, "Petrel_Steel", 6)
hood_o = hood.make()

# --- engines ------------------------------------------------------------------

pods, glows = [], []
for s, tag in ((1, "R"), (-1, "L")):
    pod = Part(f"Ship_Pod_{tag}", (s * POD.x, POD.y, POD.z), root)
    pod.lathe([(0.60, 0.295), (0.70, 0.305), (0.755, 0.325), (0.765, 0.345), (0.745, 0.372), (0.68, 0.392)], "Petrel_Steel", flip=True)
    pod.lathe([(0.68, 0.392), (0.52, 0.412), (0.30, 0.420), (0.02, 0.416)], "Petrel_Ink", flip=True)
    pod.lathe([(0.02, 0.416), (-0.30, 0.392), (-0.58, 0.340), (-0.74, 0.300)], "Petrel_Cream", flip=True)
    pod.lathe([(0.30, 0.27), (0.60, 0.295)], "Petrel_Iron", flip=True)
    # Vanes behind a worn spinner, no two set quite alike.
    pod.lathe([(0.30, 0.095), (0.52, 0.090), (0.62, 0.066), (0.68, 0.034), (0.695, 0.0)], "Petrel_Brass", 20)
    for k in range(13):
        a = k * math.tau / 13 + 0.05 * rng.random()
        out = Vector((math.cos(a), 0, math.sin(a)))
        turnv = Vector((-math.sin(a), 0, math.cos(a)))
        P = [[out * r + turnv * (0.035 * u + 0.02 * (r - 0.09) / 0.2) * (1 + 0.1 * rng.random()) + Vector((0, 0.44 - 0.045 * u, 0)) for u in (-1, 0, 1)] for r in (0.085, 0.18, 0.29)]
        pod.grid(P, lambda i, j: (i * 0.2, j * 0.2), "Petrel_Steel")
        pod.grid(P, lambda i, j: (i * 0.2, j * 0.2), "Petrel_Steel", flip=True)
    pod.disc((0, 0.31, 0), (0, 1, 0), 0.28, "Petrel_Rubber", 24)
    # Petals round the nozzle, scorched and overlapping.
    for k in range(12):
        a0, a1 = k * math.tau / 12 - 0.02, (k + 1) * math.tau / 12 + 0.03
        end = 0.215 + 0.018 * rng.random()
        long = -0.965 - 0.035 * rng.random()
        for lift, turn in ((0.004, False), (-0.004, True)):
            P = [[Vector((math.cos(a) * (r + lift + 0.004 * (k % 2)), y, math.sin(a) * (r + lift + 0.004 * (k % 2)))) for a in np.linspace(a0, a1, 4)]
                 for y, r in ((-0.70, 0.306), (-0.84, 0.268), (long, end))]
            pod.grid(P, lambda i, j: (i * 0.2, j * 0.2), "Petrel_Iron", flip=turn)
    for y, r in ((0.30, 0.421), (0.02, 0.418), (-0.72, 0.306)):
        pod.ring((0, y, 0), (0, 1, 0), r, 0.011, "Petrel_Brass", 36)
    for k in range(3):
        a = math.radians(70 + 20 * k)
        pod.slab((math.cos(a) * 0.408, -0.17, math.sin(a) * 0.408), (0.05, 0.22, 0.02), "Petrel_Rubber", 0.008, Matrix.Rotation(a - math.pi / 2, 3, "Y").transposed())
    pod.tube([(-s * 0.32, 0, 0), (-s * 0.46, 0, 0)], [0.19, 0.17], "Petrel_Iron", 16)
    pod_o = pod.make()
    glow = Part(f"Ship_Glow_{tag}", (s * POD.x, POD.y, POD.z), pod_o)
    # In along the wall, over the ring that burns, out to the tip of the plug.
    line = [(-0.955, 0.214), (-0.90, 0.226), (-0.80, 0.240), (-0.68, 0.246), (-0.56, 0.244), (-0.47, 0.232), (-0.43, 0.205), (-0.425, 0.170), (-0.45, 0.138), (-0.54, 0.112), (-0.65, 0.074), (-0.74, 0.034), (-0.775, 0.0)]
    way = np.cumsum([0.0] + [math.dist(a, b) for a, b in zip(line, line[1:])])
    way = 0.01 + 0.98 * way / way[-1]
    P = [[Vector((math.cos(a) * r, y, math.sin(a) * r)) for a in np.linspace(0, math.tau, 48, endpoint=False)] for y, r in line]
    glow.grid(P, lambda i, j: (way[i], j / 48), "Petrel_Glow", closed=True, flip=True)
    print("burning ring at", [round(float(w), 2) for w in way])
    bpy.context.view_layer.update()
    mark(f"Ship_Jet_{tag}", (s * POD.x, POD.y - 0.97, POD.z), pod_o, math.pi, 0.215)
    pods.append(pod_o)
    glows.append(glow.make())

# --- legs, ladder, and what moves inside ----------------------------------------

legs = []
for tag, knee, foot in (("F", (0, 2.72, 0.02), (0, 2.72, GROUND)), ("R", (0.98, -1.05, 0.85), (1.42, -1.12, GROUND)), ("L", (-0.98, -1.05, 0.85), (-1.42, -1.12, GROUND))):
    knee, foot = Vector(knee), Vector(foot)
    leg = Part(f"Ship_Leg_{tag}", foot, root)
    k = knee - foot
    mid = k * 0.42
    ankle = Vector((0, 0, 0.09))
    leg.tube([mid, k], 0.058, "Petrel_Ink", 12)
    leg.tube([ankle, mid + (k - mid) * 0.1], 0.036, "Petrel_Steel", 12)
    leg.ring(mid, k, 0.058, 0.014, "Petrel_Brass", 16)
    back = Vector((0, -0.17, 0))
    leg.tube([ankle + Vector((0, -0.03, 0.05)), (ankle + mid) / 2 + back, mid + Vector((0, -0.05, 0.05))], 0.015, "Petrel_Iron", 6)
    leg.lathe([(0.0, 0.0), (0.0, 0.17), (0.018, 0.215), (0.045, 0.222), (0.060, 0.205), (0.050, 0.13), (0.095, 0.060), (0.125, 0.035), (0.13, 0.0)], "Petrel_Iron", 22, "z")
    leg.ring((0, 0, 0.040), (0, 0, 1), 0.216, 0.016, "Petrel_Rubber", 24)
    legs.append(leg.make())

LADDER = 1.45
hook = side(LADDER, RIM - 0.25)
top = Vector((-side(LADDER, 0.35).x - 0.10, LADDER, 0.80))
ladder = Part("Ship_Ladder", (top.x, top.y, top.z), root)
foot = Vector((-0.30, 0, GROUND - top.z + 0.02))
for s in (-1, 1):
    ladder.tube([Vector((0, s * 0.19, 0)), foot + Vector((0, s * 0.205, 0))], 0.019, "Petrel_Steel", 8)
    ladder.slab(foot + Vector((0, s * 0.205, 0.01)), (0.07, 0.06, 0.03), "Petrel_Rubber", 0.01)
for k in np.linspace(0.05, 0.92, 7):
    p = foot * k
    ladder.tube([p + Vector((0, -0.2, 0)), p + Vector((0, 0.05, -0.004)), p + Vector((0, 0.2, 0))], 0.016, "Petrel_Wood", 8)
ladder_o = ladder.make()
# The part that stays: hooks over the rim, and two treads on the hull.
grips = Part("Ship_Grips", under=root)
for s in (-1, 1):
    y = LADDER + s * 0.19
    out = [Vector((-p.x, y, p.z)) + Vector((-outward(y, a).x, 0, outward(y, a).z)) * 0.055 for a in np.linspace(0.40, RIM - 0.05, 8) for p in (side(y, a),)]
    grips.tube([top + Vector((0, s * 0.19, 0))] + out + [Vector((-side(y, RIM).x + 0.05, y, side(y, RIM).z + 0.02))], 0.019, "Petrel_Steel", 8)
grips_o = grips.make()

stick = Part("Ship_Stick", (0, 1.42, FLOOR), root)
stick.tube([(0, 0, 0), (0, 0.02, 0.20), (0, -0.05, 0.36)], [0.017, 0.015, 0.014], "Petrel_Steel", 8)
stick.tube([(0, -0.05, 0.35), (0, -0.063, 0.40), (0, -0.075, 0.47)], [0.021, 0.024, 0.019], "Petrel_Leather", 10)
stick.lathe([(0, 0.075), (0.03, 0.065), (0.09, 0.025), (0.10, 0.0)], "Petrel_Leather", 16, "z")
stick_o = stick.make()
lever = Part("Ship_Lever", (-0.55, 1.18, 0.70), root)
lever.tube([(0, 0, 0), (0, 0, 0.16)], 0.008, "Petrel_Steel", 6)
lever.lathe([(0.145, 0.0), (0.150, 0.018), (0.170, 0.025), (0.190, 0.018), (0.196, 0.0)], "Petrel_Brass", 14, "z")
lever_o = lever.make()

needles = []
for tag, (at, r) in zip(("Speed", "Height", "Power", "Way"), faces):
    n = Part(f"Ship_Needle_{tag}", at + toward * 0.006, root, panel)
    n.poly([(-0.0035, 0, -r * 0.2), (0.0035, 0, -r * 0.2), (0.0012, 0, r * 0.80), (-0.0012, 0, r * 0.80)], "Petrel_Needle", normal=(0, -1, 0))
    n.disc((0, -0.002, 0), (0, -1, 0), 0.009, "Petrel_Brass", 12)
    needles.append(n.make())


# --- the light under the dash at night -----------------------------------------

def panel_light():
    """A lamp strip under the lip of the shelf. What it falls on is copied, a hair
    nearer, in the same paint, its corners as bright as the lamp makes them; the
    game adds that to the dark cockpit (`Dusk` in ship.rs). No lamp of the game's
    own: that would cost something on everything around."""
    lamps = [LIP + Vector((x, 0, 0)) for x in np.linspace(-0.40, 0.40, 7)]
    blocks = shade._tree([hull_o])
    amber = np.array((1.0, 0.70, 0.40))     # on brown boards a yellower one turns red

    def falls(p, n):
        total = 0.0
        for lamp in lamps:
            way = lamp - p
            d = way.length
            facing = n.dot(way) / d
            if facing > 0 and blocks.ray_cast(p + n * 0.004, way / d, d - 0.012)[0] is None:
                total += facing * 0.055 / (d * d + 0.045)
        return total / len(lamps)

    bm = bmesh.new()
    bm.from_mesh(hull_o.data)
    names = [m.name for m in hull_o.data.materials]
    takes = {"Petrel_Leather", "Petrel_Iron", "Petrel_Lining", "Petrel_Bits"}
    near = lambda f: 0.60 < (c := f.calc_center_median()).y < 2.20 and abs(c.x) < 1.0 and 0.30 < c.z < 0.95
    bmesh.ops.delete(bm, geom=[f for f in bm.faces if names[f.material_index] not in takes or not near(f)], context="FACES")
    bmesh.ops.triangulate(bm, faces=bm.faces)
    bm.normal_update()
    faint = lambda f: max(falls(p, f.normal) for p in (f.calc_center_median(), *(v.co for v in f.verts))) < 0.012
    bmesh.ops.delete(bm, geom=[f for f in bm.faces if max(e.calc_length() for e in f.edges) < 0.10 and (f.calc_area() < 6e-5 or faint(f))], context="FACES")
    # Light needs corners to change at: long boards have them only at their ends.
    for _ in range(8):
        long = [e for e in bm.edges if e.calc_length() > 0.15]
        if not long:
            break
        bmesh.ops.subdivide_edges(bm, edges=long, cuts=1)
        bmesh.ops.triangulate(bm, faces=[f for f in bm.faces if len(f.verts) > 3])
    # The boards are boxes with a dozen corners at either end: a plain strip over each instead.
    uv, wood = bm.loops.layers.uv.active, names.index("Petrel_Wood")
    for middle, wide, long, grain in boards:
        rows = [[bm.verts.new(middle + Vector((x, y, 0.015))) for x in (-wide / 2, wide / 2)] for y in np.linspace(-long / 2, long / 2, 15)]
        for a, b in zip(rows, rows[1:]):
            f = bm.faces.new((a[0], a[1], b[1], b[0]))
            f.material_index = wood
            for corner in f.loops:
                p = corner.vert.co - middle
                corner[uv].uv = (p.y / 1.1 + grain[0], p.x / 0.27 + grain[1])
    bm.normal_update()
    lit_ = {v: falls(v.co, v.normal) for v in bm.verts}
    bmesh.ops.delete(bm, geom=[f for f in bm.faces if max(lit_[v] for v in f.verts) < 0.012], context="FACES")
    bmesh.ops.delete(bm, geom=[v for v in bm.verts if not v.link_faces], context="VERTS")
    bm.verts.index_update()
    level = np.array([lit_[v] for v in bm.verts]) / 0.30
    print("panel light by paint:", {names[i]: sum(f.material_index == i for f in bm.faces) for i in {f.material_index for f in bm.faces}})
    print(f"panel light: {len(bm.faces)} triangles, brightest {level.max():.2f}")
    for v in bm.verts:
        v.co += v.normal * 0.0012
    me = bpy.data.meshes.new("Ship_Panel")
    bm.to_mesh(me)
    bm.free()
    me.validate()
    which = [p.material_index for p in me.polygons]     # adding or clearing paints forgets them
    me.materials.clear()
    colour = np.ones((len(me.vertices), 4), np.float32)
    colour[:, :3] = np.minimum(level, 1.0)[:, None] * amber
    for name in names:
        # The same paint, and the game lights it itself.
        dusk = mats[name].copy()
        dusk.name = name.replace("Petrel_", "Dusk_")
        me.materials.append(dusk)
    me.polygons.foreach_set("material_index", which)
    layer = me.color_attributes.new("Color", "FLOAT_COLOR", "POINT")
    layer.data.foreach_set("color", colour.ravel())
    me.color_attributes.active_color = layer
    me.color_attributes.render_color_index = 0
    o = bpy.data.objects.new("Ship_Panel", me)
    bpy.context.scene.collection.objects.link(o)
    o.parent = root
    return o


bpy.context.view_layer.update()
panel_o = panel_light()

# --- how much sky each corner sees ----------------------------------------------

still = [hull_o, *pods]
tree = shade._tree(still + [ladder_o, *legs, grips_o])
bpy.context.view_layer.update()
own = {o.name: shade._tree([o]) for o in (stick_o, lever_o, *doors)}
# The arm is seen when it is out: it shades itself, and nothing else does.
own |= {o.name: shade._tree(search) for o in search}
for o in [hull_o, *doors, *search, *pods, *legs, ladder_o, grips_o, stick_o, lever_o, screen_o, hood_o, *needles]:
    me = o.data
    m, turn = o.matrix_world, o.matrix_world.to_3x3()
    layer = me.color_attributes.new("Color", "FLOAT_COLOR", "POINT")
    a = np.ones(len(me.vertices) * 4, np.float32)
    if o not in (screen_o, hood_o) and o not in needles:
        t = own.get(o.name, tree)
        a[3::4] = [max(0.06, shade._open(t, m @ v.co, (turn @ v.normal).normalized())) for v in me.vertices]
    layer.data.foreach_set("color", a)
    me.color_attributes.active_color = layer
    me.color_attributes.render_color_index = 0

# --- plainer from afar -------------------------------------------------------------


def only(o, faces):
    """Those faces of a mesh and no others."""
    bm = bmesh.new()
    bm.from_mesh(o.data)
    bm.faces.ensure_lookup_table()
    faces = set(faces)
    bmesh.ops.delete(bm, geom=[f for f in bm.faces if f.index not in faces], context="FACES")
    bmesh.ops.delete(bm, geom=[v for v in bm.verts if not v.link_faces], context="VERTS")
    bm.to_mesh(o.data)
    bm.free()
    used = sorted({p.material_index for p in o.data.polygons})
    names, which = [m for m in o.data.materials], [used.index(p.material_index) for p in o.data.polygons]
    o.data.materials.clear()
    for k in used:
        o.data.materials.append(names[k])
    o.data.polygons.foreach_set("material_index", which)


def copy(o, name, under):
    c = bpy.data.objects.new(name, o.data.copy())
    bpy.context.scene.collection.objects.link(c)
    c.matrix_world = o.matrix_world.copy()
    c.parent = under
    c.matrix_parent_inverse = under.matrix_world.inverted()
    return c


def fewer(o, ratio):
    bm = bmesh.new()
    bm.from_mesh(o.data)
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=0.0005)
    bm.to_mesh(o.data)
    bm.free()
    cut = o.modifiers.new("fewer", "DECIMATE")
    cut.ratio = ratio
    cut.use_collapse_triangulate = True
    done = bpy.data.meshes.new_from_object(o.evaluated_get(bpy.context.evaluated_depsgraph_get()))
    o.modifiers.clear()
    done.validate()
    o.data = done


def count(o):
    return sum(len(p.vertices) - 2 for p in o.data.polygons)


assert len(hull_o.data.polygons) == len(hull.f), "Blender dropped faces of the hull: SMALL no longer fits"
small = {f for a, b in SMALL for f in range(a, b)}
inside_o = copy(hull_o, "Ship_Inside", root)
only(inside_o, small)
only(hull_o, set(range(len(hull_o.data.polygons))) - small)
# In place of the boards, under them.
planks = Part("Ship_Planks", under=root)
planks.grid([[Vector((s * (lining(y, 0).x - 0.01), y, FLOOR + 0.003)) for s in (-1, 1)] for y in inside], lambda i, j: (j * 1.0, i * 0.5), "Petrel_Wood", flip=True)
planks_o = planks.make()
shades = planks_o.data.color_attributes.new("Color", "FLOAT_COLOR", "POINT")
shades.data.foreach_set("color", [1.0, 1.0, 1.0, 0.45] * len(planks_o.data.vertices))
planks_o.data.color_attributes.active_color = shades
bpy.context.view_layer.update()
# What throws her shadow: her shape, a finger smaller, or it would lie on her own skin.
shade_o = copy(hull_o, "Ship_Shade", root)
names = [m.name for m in shade_o.data.materials]
only(shade_o, [p.index for p in shade_o.data.polygons if names[p.material_index] in ("Petrel_Hull", "Petrel_Cream", "Petrel_Ink", "Petrel_Leather", "Petrel_Lining")])
shade_o.data.materials.clear()
shade_o.data.materials.append(mats["Petrel_Hull"])
fewer(shade_o, 0.22)
for v, n in [(v, v.normal.copy()) for v in shade_o.data.vertices]:
    v.co -= n * 0.012
for o, ratio in ((hull_o, 0.25), *((p, 0.25) for p in pods), *((leg, 0.25) for leg in legs), (hood_o, 0.3), (screen_o, 0.3)):
    plain = copy(o, "Ship_Plain_" + o.name.removeprefix("Ship_"), o)
    fewer(plain, ratio)
    print(f"  {o.name}: {count(o)} near, {count(plain)} afar")
print(f"  inside {count(inside_o)}, shade {count(shade_o)}")

OUT.parent.mkdir(parents=True, exist_ok=True)
bpy.ops.object.select_all(action="SELECT")
bpy.ops.export_scene.gltf(
    filepath=str(OUT), export_format="GLB", use_selection=True, export_yup=True, export_apply=True,
    export_texcoords=True, export_normals=True, export_materials="EXPORT",
    export_vertex_color="ACTIVE", export_image_format="AUTO", export_image_quality=86)
slim(OUT)
print("facing inward:", *(f"{n} line {k}" for n, k in dict.fromkeys(INWARD)))
faces_ = sum(len(p.vertices) - 2 for o in bpy.data.objects if o.type == "MESH" for p in o.data.polygons)
print(f"exported petrel: {faces_} triangles, {OUT.stat().st_size / 1e6:.1f} MB")
if "--keep" in sys.argv:
    bpy.ops.wm.save_as_mainfile(filepath=sys.argv[sys.argv.index("--keep") + 1])
