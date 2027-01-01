"""Everything inside the keeper's house: furniture, small things, four lamps,
and what there is to find. The house itself comes from station.py.

    blender --background blender/areas/twinmoon_cove.blend --python blender/furnish.py
    ... --python blender/furnish.py -- 1      only the first pass (or 2: the first two)

Run it after station.py and after props.py: props.py clears everything called
Prop_ or Seat_. Each piece is a function in its own frame: metres, x along its
width, +y out of its front, z up from the floor. PLACE says where it stands.
"""

import math
import os
import random
import sys
import traceback
import zlib
from pathlib import Path

import bmesh
import bpy
import numpy as np
from mathutils import Euler, Matrix, Vector

HERE = Path(__file__).resolve().parent
BLENDER = HERE
sys.path.insert(0, str(BLENDER / "lib"))
from grain import grain
from mindtide import material
from sculpt import Clay, cut, join, melt, noise3
from shade import shade

# props.py does its work as soon as it is imported, so take only its tools.
props = {"__file__": str(BLENDER / "props.py"), "__name__": "props_tools"}
exec(compile((BLENDER / "props.py").read_text().split("\ntry:\n    main()")[0], "props.py", "exec"), props)

# The house: its middle, its turn, its finished floor. The same as in station.py.
HOUSE_AT, HOUSE_TURN, FLOOR = (18.60, -33.60), math.radians(6), 6.80
HOUSE = Matrix.Translation((*HOUSE_AT, FLOOR)) @ Matrix.Rotation(HOUSE_TURN, 4, "Z") @ Matrix.Translation((-6.7, -4.5, 0))
TAG = "furnish"
PI, TAU = math.pi, math.tau


# ------------------------------------------------------------------ colours

def rgb(code):
    """A colour as it is written on the web, for Blender."""
    c = [int(code[i:i + 2], 16) / 255 for i in (1, 3, 5)]
    return tuple(x / 12.92 if x <= 0.04045 else ((x + 0.055) / 1.055) ** 2.4 for x in c)


# Few materials, so little to draw: the colour is in the corners of each shape.
SURFACES = {
    "PBR_DockPlanks": None, "PBR_DarkTimber": None, "Charred_Log": None, "Coals": None,
    "Indoor_Paint": (0.68, 0.0), "Indoor_Cloth": (0.96, 0.0), "Indoor_Glaze": (0.24, 0.0), "Indoor_Stone": (0.90, 0.0), "Indoor_Bark": (0.95, 0.0),
    "Indoor_Mirror": (0.14, 0.0), "Indoor_Iron": (0.52, 0.75), "Indoor_Brass": (0.36, 0.95),
}
DOCK, DARK = ("PBR_DockPlanks", (1, 1, 1)), ("PBR_DarkTimber", (1, 1, 1))
CHAR, COALS = ("Charred_Log", (1, 1, 1)), ("Coals", (1, 1, 1))
paint = lambda c: ("Indoor_Paint", rgb(c))
cloth = lambda c: ("Indoor_Cloth", rgb(c))
glaze = lambda c: ("Indoor_Glaze", rgb(c))
SEA, DEEP, BONE, PAPER = paint("#6F8A8C"), paint("#40585C"), paint("#D3CAB4"), paint("#CDBE9C")
CREAM, TEAL, PLUM, AMBER, LINEN, STRAW = (cloth(c) for c in ("#C9B48F", "#2F5257", "#5C4358", "#A0642C", "#D9D0BE", "#94866A"))
ENAMEL, CLAY, GLASS = glaze("#E9E4D6"), glaze("#87593F"), glaze("#7FB3A6")
STONE, SLATE = ("Indoor_Stone", rgb("#7C7672")), ("Indoor_Stone", rgb("#4B5058"))
IRON = ("Indoor_Iron", rgb("#2B2C30"))
BRASS, COPPER = ("Indoor_Brass", rgb("#9C8452")), ("Indoor_Brass", rgb("#8F6248"))
INK = paint("#2A2926")
BARK = ("Indoor_Bark", rgb("#4A3C31"))  # the game's own Bark sways in the wind


def dye(style, k):
    """The same stuff, lighter or darker."""
    return style[0], tuple(min(c * k, 1) for c in style[1])


def blend(a, b, t):
    return a[0], tuple(x + (y - x) * t for x, y in zip(a[1], b[1]))


# -------------------------------------------------------------------- tools

class Kit:
    """One mesh in the making. Every shape put in is closed, so inside and
    outside can be told apart afterwards."""

    def __init__(self, seed):
        self.r = random.Random(zlib.crc32(seed.encode()))
        self.points, self.colors, self.faces, self.mats, self.uvs = [], [], [], [], {}
        self.frame = Matrix()

    def under(self, at=(0, 0, 0), rot=(0, 0, 0), scale=1.0):
        """The same kit seen from another place: what is made there lands here."""
        k = object.__new__(Kit)
        k.__dict__.update(self.__dict__)
        k.frame = self.frame @ Matrix.LocRotScale(Vector(at), Euler(rot), Vector((scale,) * 3))
        return k

    def add(self, points, faces, style, color=None, vary=0.05, uv=None):
        """`color(p)` gives a factor, or a colour, at a point in this frame."""
        first, name = len(self.points), style[0]
        lift = 1 + self.r.uniform(-vary, vary)
        for p in points:
            p = Vector(p)
            c = color(p) if color else 1.0
            c = tuple(x * c for x in style[1]) if isinstance(c, (int, float)) else c
            self.points.append(self.frame @ p)
            self.colors.append(tuple(min(max(x * lift, 0), 1) for x in c))
        for i, f in enumerate(faces):
            if uv:
                self.uvs[len(self.faces)] = uv[i]
            self.faces.append([first + j for j in f])
            self.mats.append(name)

    def box(self, size, at, style, rot=(0, 0, 0), bevel=0.004, jig=0.0012, taper=(1, 1), color=None, vary=0.05):
        """A box with its edges taken off. `at` is its middle; `taper` narrows its top."""
        h = [s / 2 for s in size]
        b = min(bevel, min(h) * 0.6)
        turn = Euler(rot).to_matrix()
        points, where = [], {}
        for sx in (-1, 1):
            for sy in (-1, 1):
                for sz in (-1, 1):
                    off = Vector(self.r.uniform(-jig, jig) for _ in range(3))
                    for axis in range(3):
                        p = Vector((sx * (h[0] - b), sy * (h[1] - b), sz * (h[2] - b)))
                        p[axis] = (sx, sy, sz)[axis] * h[axis]
                        if sz > 0:
                            p.x, p.y = p.x * taper[0], p.y * taper[1]
                        where[sx, sy, sz, axis] = len(points)
                        points.append(turn @ (p + off) + Vector(at))
        faces = []
        for axis in range(3):
            u, v = (axis + 1) % 3, (axis + 2) % 3
            def key(s, a, su, sv):
                q = [0, 0, 0]
                q[axis], q[u], q[v] = s, su, sv
                return where[(*q, a)]
            for s in (-1, 1):
                faces.append([key(s, axis, *c) for c in ((-1, -1), (1, -1), (1, 1), (-1, 1))])
                for sv in (-1, 1):  # the edge it shares with the next axis round
                    pass
        for axis in range(3):  # edges along `axis`
            u, v = (axis + 1) % 3, (axis + 2) % 3
            for su in (-1, 1):
                for sv in (-1, 1):
                    def at_(s, a):
                        q = [0, 0, 0]
                        q[axis], q[u], q[v] = s, su, sv
                        return where[(*q, a)]
                    faces.append([at_(-1, u), at_(1, u), at_(1, v), at_(-1, v)])
        for sx in (-1, 1):
            for sy in (-1, 1):
                for sz in (-1, 1):
                    faces.append([where[sx, sy, sz, a] for a in range(3)])
        self.add(points, faces, style, color, vary)

    def slab(self, size, at, style, rot=(0, 0, 0), color=None, vary=0.05):
        """A plain six-sided box, for books and slats nobody looks at closely."""
        x, y, z = (s / 2 for s in size)
        m = Matrix.Translation(at) @ Euler(rot).to_matrix().to_4x4()
        p = [m @ Vector(c) for c in ((-x, -y, -z), (x, -y, -z), (x, y, -z), (-x, y, -z), (-x, -y, z), (x, -y, z), (x, y, z), (-x, y, z))]
        self.add(p, [(0, 3, 2, 1), (4, 5, 6, 7), (0, 1, 5, 4), (1, 2, 6, 5), (2, 3, 7, 6), (3, 0, 4, 7)], style, color, vary)

    def sweep(self, line, shape, style, up=(0, 0, 1), grow=None, color=None, vary=0.05, closed=False, skip=()):
        """Push a flat outline [(across, up), ...] along a line of points."""
        line = [Vector(p) for p in line]
        n, m, points = len(line), len(shape), []
        for i, p in enumerate(line):
            a = line[(i - 1) % n] if closed or i else p
            b = line[(i + 1) % n] if closed or i < n - 1 else p
            way = (b - a).normalized()
            side = way.cross(Vector(up))
            side = side.normalized() if side.length > 1e-4 else way.orthogonal().normalized()
            top = side.cross(way)
            g = grow[i] if grow else 1.0
            points += [p + (side * x + top * z) * g for x, z in shape]
        faces = [[i * m + k, i * m + (k + 1) % m, ((i + 1) % n) * m + (k + 1) % m, ((i + 1) % n) * m + k] for i in range(n if closed else n - 1) for k in range(m) if k not in skip]
        if not closed:
            faces += [list(range(m)), list(range((n - 1) * m, n * m))]
        self.add(points, faces, style, color, vary)

    def tube(self, line, radius, style, sides=8, closed=False, **more):
        """Radius: one number, or one for every point."""
        many = isinstance(radius, (list, tuple))
        shape = [(math.cos(a), math.sin(a)) for a in np.linspace(0, TAU, sides, endpoint=False)]
        up = (0.13, 0.27, 0.95)
        self.sweep(line, shape, style, up, list(radius) if many else [radius] * len(line), closed=closed, **more)

    def strap(self, line, wide, thick, style, up=(0, 0, 1), **more):
        w, t = wide / 2, thick / 2
        b = min(w, t) * 0.5
        self.sweep(line, [(-w, -t + b), (-w + b, -t), (w - b, -t), (w, -t + b), (w, t - b), (w - b, t), (-w + b, t), (-w, t - b)], style, up, **more)

    def lathe(self, profile, style, at=(0, 0, 0), sides=20, rot=(0, 0, 0), oval=(1, 1), square=2.0, color=None, vary=0.05, sag=0.0):
        """Turn (radius, height) pairs. A radius of 0 ends in a point. `square`
        above 2 pushes a round thing towards a box."""
        turn = Matrix.Translation(at) @ Euler(rot).to_matrix().to_4x4()
        points, rings = [], []
        for r, z in profile:
            if r <= 1e-5:
                rings.append([len(points)] * sides)
                points.append(turn @ Vector((0, 0, z)))
                continue
            rings.append(list(range(len(points), len(points) + sides)))
            for a in np.linspace(0, TAU, sides, endpoint=False):
                c, s = math.cos(a), math.sin(a)
                q = (abs(c) ** square + abs(s) ** square) ** (-1 / square)
                points.append(turn @ Vector((c * q * r * oval[0], s * q * r * oval[1], z - sag * c)))
        faces = []
        for a, b in zip(rings, rings[1:]):
            for k in range(sides):
                f = [a[k], a[(k + 1) % sides], b[(k + 1) % sides], b[k]]
                f = [x for i, x in enumerate(f) if x not in f[:i]]
                if len(f) > 2:
                    faces.append(f)
        for ring in (rings[0], rings[-1]):
            if len(set(ring)) > 1:
                faces.append(list(ring))
        self.add(points, faces, style, color, vary)

    def puff(self, size, at, style, rot=(0, 0, 0), n=(8, 8), soft=3.0, dents=(), color=None, crumple=0.0, flat=0.35, vary=0.05):
        """A cushion: full in the middle, thin at the seam. `flat` is how much of
        its height lies below the seam. A dent is (x, y, radius, depth)."""
        x, y, z = size[0] / 2, size[1] / 2, size[2]
        turn = Matrix.Translation(at) @ Euler(rot).to_matrix().to_4x4()
        seed = self.r.random() * 50
        def high(u, v):
            h = max((1 - abs(u) ** soft) * (1 - abs(v) ** soft), 0) ** 0.42
            for dx, dy, r, d in dents:
                h -= d / z * math.exp(-(((u * x - dx) ** 2 + (v * y - dy) ** 2) / r**2))
            wave = math.sin(u * 7 + seed) * math.sin(v * 9 + seed * 2) + 0.5 * math.sin(u * 17 + v * 13 + seed)
            return h + crumple * wave * min(h, 0.5)
        us, vs = np.sin(np.linspace(-1, 1, n[0] + 1) * PI / 2), np.sin(np.linspace(-1, 1, n[1] + 1) * PI / 2)
        points, top, low = [], {}, {}
        for i, u in enumerate(us):
            for j, v in enumerate(vs):
                rim = i in (0, n[0]) or j in (0, n[1])
                # Corners of a sewn thing are a little drawn in.
                pull = 1 - 0.05 * (abs(u) * abs(v)) ** 4
                px, py = u * x * pull, v * y * pull
                top[i, j] = len(points)
                points.append(turn @ Vector((px, py, z * flat + (0 if rim else high(u, v) * z * (1 - flat)))))
                if rim:
                    low[i, j] = top[i, j]
                else:
                    low[i, j] = len(points)
                    points.append(turn @ Vector((px, py, z * flat - min(high(u, v) * 1.6, 1) * z * flat)))
        faces = []
        for i in range(n[0]):
            for j in range(n[1]):
                q = ((i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1))
                faces += [[top[c] for c in q], [low[c] for c in reversed(q)]]
        self.add(points, faces, style, color, vary)

    def sheet(self, at, nu, nv, thick, style, color=None, vary=0.03, one=False):
        """Cloth or paper: `at(u, v)` for u, v in 0..1 gives the point, `thick` how thick.
        `one`: lies on something, so its underside is left out."""
        P = np.array([[at(i / nu, j / nv) for j in range(nv + 1)] for i in range(nu + 1)], float)
        N = np.cross(np.gradient(P, axis=0), np.gradient(P, axis=1))
        N /= np.maximum(np.linalg.norm(N, axis=2, keepdims=True), 1e-9)
        points = [tuple(p) for p in (P + N * thick / 2).reshape(-1, 3)] + [tuple(p) for p in (P - N * thick / 2).reshape(-1, 3)]
        w, half = nv + 1, (nu + 1) * (nv + 1)
        ix = lambda i, j: i * w + j
        faces = []
        for i in range(nu):
            for j in range(nv):
                q = [ix(i, j), ix(i + 1, j), ix(i + 1, j + 1), ix(i, j + 1)]
                faces += [q] if one else [q, [x + half for x in reversed(q)]]
        rim = [ix(i, 0) for i in range(nu)] + [ix(nu, j) for j in range(nv)] + [ix(i, nv) for i in range(nu, 0, -1)] + [ix(0, j) for j in range(nv, 0, -1)]
        for a, b in zip(rim, rim[1:] + rim[:1]):
            faces.append([b, a, a + half, b + half])
        self.add(points, faces, style, color, vary)

    def rock(self, size, at, style, rot=(0, 0, 0), rough=0.10, color=None, vary=0.14, back=True):
        """A dressed stone: a box with worn corners and no straight edge."""
        r, h = self.r, [s / 2 for s in size]
        turn = Matrix.Translation(at) @ Euler(rot).to_matrix().to_4x4()
        n = [max(1, min(4, round(s / 0.11))) for s in size]
        n = [2 if k == 1 and s > 0.05 else k for k, s in zip(n, size)]
        if not back:
            n[1] = min(n[1], 2)
        seed, where, points, faces = r.random() * 90, {}, [], []
        edge = min(min(h) * 0.35, 0.013)
        def spot(i, j, k):
            key = (i, j, k)
            if key not in where:
                q = Vector((2 * i / n[0] - 1, 2 * j / n[1] - 1, 2 * k / n[2] - 1))
                p = Vector(q[a] * h[a] for a in range(3))
                near = sum(abs(q[a]) > 0.99 for a in range(3))
                if near >= 2:  # corners and edges are knocked back
                    for a in range(3):
                        if abs(q[a]) > 0.99:
                            p[a] -= math.copysign(edge * (0.45 if near == 2 else 0.75) * r.uniform(0.5, 1.4), q[a])
                else:
                    for a in range(3):
                        if abs(q[a]) > 0.99:
                            p[a] += r.uniform(-0.6, 1) * rough * min(h)
                where[key] = len(points)
                points.append(turn @ p)
            return where[key]
        for a in range(3):
            u, v = (a + 1) % 3, (a + 2) % 3
            for s in (0, n[a]) if back or a != 1 else (n[a],):  # its back is in the wall
                for i in range(n[u]):
                    for j in range(n[v]):
                        def c(x, y):
                            q = [0, 0, 0]
                            q[a], q[u], q[v] = s, x, y
                            return spot(*q)
                        faces.append([c(i, j), c(i + 1, j), c(i + 1, j + 1), c(i, j + 1)])
        grit = lambda p: (color(p) if color else 1.0) * r.uniform(0.86, 1.10)
        self.add(points, faces, style, grit, vary)

    def mesh(self, me, style=None, at=(0, 0, 0), rot=(0, 0, 0), scale=1.0):
        """Take in a finished Blender mesh, keeping its own colours if it has any."""
        m = Matrix.LocRotScale(Vector(at), Euler(rot), Vector((scale,) * 3))
        layer = me.color_attributes.get("Color")
        own = [tuple(c.color)[:3] for c in layer.data] if layer and layer.domain == "POINT" else None
        first = len(self.points)
        self.points += [self.frame @ m @ v.co for v in me.vertices]
        self.colors += own or [(style or DOCK)[1]] * len(me.vertices)
        uv = me.uv_layers.active
        for p in me.polygons:
            if uv:
                self.uvs[len(self.faces)] = [tuple(uv.data[i].uv) for i in p.loop_indices]
            self.faces.append([first + v for v in p.vertices])
            self.mats.append(style[0] if style else me.materials[p.material_index].name)
        bpy.data.meshes.remove(me)

    def log(self, seed, length, radius, flat, at, rot=(0, 0, 0), bark=True):
        """A split log from props.py, thinned: these lie in heaps."""
        core, skin = props["log_part"](seed, length, radius, flat)
        for me in (core, skin):
            bm = bmesh.new()
            bm.from_mesh(me)
            seams = bmesh.ops.dissolve_limit(bm, angle_limit=math.radians(14), verts=bm.verts, edges=bm.edges, delimit={"UV"})
            bmesh.ops.triangulate(bm, faces=bm.faces)
            bm.to_mesh(me)
            bm.free()
        self.mesh(core, None, at, rot)
        if bark:
            layer = skin.color_attributes["Color"]
            for v, c in zip(skin.vertices, layer.data):
                t = math.atan2(v.co.z, v.co.y)
                rough = 0.72 + 0.34 * math.sin(t * 11 + seed + 2 * math.sin(v.co.x * 23)) * math.sin(v.co.x * 31 + t * 3) + self.r.uniform(-0.12, 0.12)
                c.color = (*(x * rough for x in BARK[1]), 1)
            self.mesh(skin, BARK, at, rot)
        else:
            bpy.data.meshes.remove(skin)

    def clay(self, lo, hi, step, field, style, faces, color=None, at=(0, 0, 0), rot=(0, 0, 0)):
        """Sculpted: `field(s)` builds the shape in clay, `color(p, n)` its shade."""
        s = Clay(lo, hi, step)
        base = np.array(style[1])
        shadeof = lambda p, n: base * (color(p, n) if color else np.ones(len(p)))[:, None]
        self.mesh(s.mesh("lump", field(s), shadeof, faces=faces), style, at, rot)

    def count(self):
        return sum(len(f) - 2 for f in self.faces)

    def build(self, name):
        me = bpy.data.meshes.new(name)
        me.from_pydata([tuple(p) for p in self.points], [], self.faces)
        names = sorted(set(self.mats))
        for n in names:
            me.materials.append(surface(n))
        me.polygons.foreach_set("material_index", [names.index(n) for n in self.mats])
        bm = bmesh.new()
        bm.from_mesh(me)
        bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
        layer = bm.loops.layers.uv.new("UVMap")
        bm.faces.ensure_lookup_table()
        for i, uv in self.uvs.items():
            # Turning a face over keeps its first corner and reverses the rest.
            f = bm.faces[i]
            spots = dict(zip(self.faces[i], uv))
            for loop in f.loops:
                loop[layer].uv = spots[loop.vert.index]
        bm.to_mesh(me)
        bm.free()
        c = np.ones((len(self.points), 4), np.float32)
        c[:, :3] = self.colors
        col = me.color_attributes.new("Color", "FLOAT_COLOR", "POINT")
        col.data.foreach_set("color", c.ravel())
        me.color_attributes.active_color_index = me.color_attributes.render_color_index = 0
        me.shade_smooth()
        me.set_sharp_from_angle(angle=math.radians(38))
        return me


def surface(name):
    made = SURFACES.get(name)
    if made is None:
        return bpy.data.materials.get(name) or material(name, (0.2, 0.15, 0.1))
    return material(name, (1, 1, 1), *made)


def rbox(s, at, half, r, tilt=0.0):
    """Clay: a block with soft edges, leaned back by `tilt` round the x axis."""
    y, z = s.y - at[1], s.z - at[2]
    y, z = y * math.cos(tilt) + z * math.sin(tilt), z * math.cos(tilt) - y * math.sin(tilt)
    q = [np.abs(s.x - at[0]) - half[0] + r, np.abs(y) - half[1] + r, np.abs(z) - half[2] + r]
    return np.sqrt(sum(np.maximum(a, 0) ** 2 for a in q)) + np.minimum(np.maximum.reduce(q), 0) - r


def fuzz(size, amount, seed=0):
    """Clay colour: uneven, as wool is."""
    return lambda p: 1 + amount * noise3(p[:, 0] / size, p[:, 1] / size, p[:, 2] / size, seed)


def arc(a, b, rise, n=8, way=(0, 0, 1)):
    """Points from a to b, bowed towards `way` in the middle."""
    a, b, way = Vector(a), Vector(b), Vector(way)
    return [a.lerp(b, t) + way * rise * 4 * t * (1 - t) for t in np.linspace(0, 1, n)]


def ring(r, n, at=(0, 0, 0), ry=None, turn=None):
    m = turn or Matrix()
    return [m @ Vector((math.cos(a) * r, math.sin(a) * (ry or r), 0)) + Vector(at) for a in np.linspace(0, TAU, n, endpoint=False)]


# ------------------------------------------------------ parts used many times

def boards(k, wide, tall, thick, at, style, n, rot=(0, 0, 0), gap=0.002, upright=True):
    """A panel made of boards side by side, each its own width."""
    share = [k.r.uniform(0.85, 1.15) for _ in range(n)]
    total, x = sum(share), -wide / 2 if upright else -tall / 2
    f = k.under(at, rot)
    for s in share:
        w = s / total * (wide if upright else tall)
        size, spot = ((w - gap, thick, tall), (x + w / 2, 0, 0)) if upright else ((wide, thick, w - gap), (0, 0, x + w / 2))
        f.slab(size, spot, style) if thick <= 0.016 else f.box(size, spot, style, bevel=min(0.004, thick * 0.3))
        x += w


def knob(k, at, r=0.016, style=DARK, rot=(-PI / 2, 0, 0)):
    k.lathe([(0, 0), (r * 0.5, 0), (r * 0.45, r * 0.8), (r, r * 1.3), (r * 0.95, r * 2.0), (0, r * 2.3)], style, at, 8, rot)


def drawer(k, wide, tall, at, style, knobs=2, out=0.0):
    """A drawer front with its lip and knobs, `out` metres open."""
    x, y, z = at
    k.box((wide, 0.020, tall), (x, y + 0.006 + out, z), style, bevel=0.007)
    if out > 0.01:
        for s in (-1, 1):
            k.box((0.014, out + 0.01, tall * 0.75), (x + s * (wide / 2 - 0.02), y + out / 2, z - 0.01), DOCK)
        k.box((wide - 0.04, out + 0.01, 0.010), (x, y + out / 2, z - tall * 0.38), DOCK)
    for i in range(knobs):
        knob(k, (x + (0 if knobs == 1 else (i - 0.5) * wide * 0.56), y + 0.016 + out, z))


def door(k, wide, tall, at, style, n=3, side=1, swing=0.0, button=True):
    """A plank door on two ledges. `side` is where it is hinged, `swing` how far open."""
    x, y, z = at
    f = k.under((x + side * wide / 2, y, z), (0, 0, side * -swing))
    boards(f, wide - 0.006, tall, 0.018, (-side * wide / 2, 0.009, 0), style, n)
    for s in (-1, 1):
        zz = s * tall * 0.32
        f.strap([(-side * 0.004, 0.021, zz), (-side * wide * 0.42, 0.021, zz)], 0.018, 0.004, IRON)
    if button:
        f.box((0.016, 0.014, 0.060), (-side * (wide - 0.035), 0.026, 0.02), DARK, rot=(0, 0.2, 0))


def leg(k, x, y, tall, thick, style, thin=0.72, lean=(0, 0)):
    """A square leg that gets thinner towards the floor."""
    k.box((thick * thin, thick * thin, tall), (x + lean[0] / 2, y + lean[1] / 2, tall / 2), style, taper=(1 / thin, 1 / thin), rot=(lean[1] / tall, -lean[0] / tall, 0))


def chair(k, style, wide=0.42, deep=0.42, tall=0.86, seat=0.45, back="ladder", rush=False):
    """A country chair. Its back is at -y."""
    w, d = wide / 2 - 0.022, deep / 2 - 0.022
    for s in (-1, 1):
        k.tube([(s * (w + 0.012), d + 0.010, 0), (s * w, d, seat * 0.5), (s * (w - 0.006), d - 0.006, seat - 0.012)], [0.013, 0.019, 0.016], style, 8)
        lean = 0.045
        k.tube([(s * (w - 0.002), -d + 0.012, 0), (s * (w - 0.012), -d + 0.022, seat), (s * (w - 0.010), -d + 0.010, seat + (tall - seat) * 0.5), (s * (w - 0.004), -d - lean + 0.030, tall - 0.012), (s * (w - 0.004), -d - lean + 0.028, tall)],
               [0.014, 0.018, 0.016, 0.014, 0.008], style, 8)
        for z in (0.16, 0.29):
            k.tube([(s * w, d, z), (s * (w - 0.008), -d + 0.018, z + 0.01)], [0.010, 0.010], style, 6)
    for z in (0.20, 0.34):
        k.tube([(-w, d, z), (0, d + 0.002, z), (w, d, z)], [0.009, 0.012, 0.009], style, 6)
    k.tube([(-w, -d + 0.018, 0.24), (w, -d + 0.018, 0.24)], 0.009, style, 6)
    if rush:  # woven in four triangles to the middle
        for q in range(4):
            t = q * PI / 2
            for i in range(5):
                a = 1 - i * 0.2
                e = [Vector((x * wide / 2 * a, deep / 2 * a, seat + 0.004 - 0.012 * (1 - a))) for x in (-1, 1)]
                m = Matrix.Rotation(t, 3, "Z")
                k.tube([m @ e[0], m @ ((e[0] + e[1]) / 2 + Vector((0, 0, -0.004))), m @ e[1]], 0.0165, dye(STRAW, 0.75), 6, vary=0.12)
    else:
        for i in range(3):
            k.box((wide / 3 - 0.002, deep, 0.026), ((i - 1) * wide / 3, 0.004, seat - 0.004 - 0.004 * (i == 1)), style, bevel=0.008)
    y = lambda z: -d + 0.022 - 0.040 * max(0, (z - seat) / (tall - seat)) ** 1.3
    if back == "ladder":
        for i, z in enumerate((seat + 0.12, seat + 0.23, tall - 0.075)):
            high = 0.050 + 0.012 * i
            k.sweep(arc((-w + 0.012, y(z), z), (w - 0.012, y(z), z), 0.024, 9, (0, -1, 0)), [(-0.005, -high / 2), (0.005, -high / 2), (0.005, high / 2), (-0.005, high / 2)], style,
                    grow=[0.86, 0.95, 1.0, 1.04, 1.06, 1.04, 1.0, 0.95, 0.86])
    else:
        k.strap(arc((-w - 0.012, y(tall), tall - 0.030), (w + 0.012, y(tall), tall - 0.030), 0.026, 9, (0, -1, 0)), 0.020, 0.062, style)
        for i in range(5):
            x = (i - 2) * w * 0.40
            bow = -0.026 * (1 - (x / w) ** 2)
            k.tube([(x, y(seat) + 0.004, seat), (x * 1.04, y((seat + tall) / 2) + bow * 0.6, (seat + tall) / 2), (x * 1.08, y(tall) + bow, tall - 0.055)], [0.007, 0.011, 0.006], style, 6)


def books(k, wide, at, tall=0.21, deep=0.14, seed_lean=True, colors=("#5B4A3C", "#40585C", "#6B5A3A", "#5C4358", "#4A4A44", "#7A6A50")):
    """A run of books standing along x, spines to +y, the last one leaning."""
    x, y, z = at
    end = x + wide
    while x < end - 0.02:
        t, h, d = k.r.uniform(0.016, 0.042), tall * k.r.uniform(0.72, 1.0), deep * k.r.uniform(0.8, 1.0)
        if x + t > end:
            break
        c = paint(k.r.choice(colors))
        last = seed_lean and x + t * 2.2 > end - 0.05
        lean = 0.24 if last else 0.0
        f = k.under((x + t / 2 + (h * 0.10 if last else 0), y - deep / 2 + k.r.uniform(-0.008, 0.004), z), (0, lean, 0))
        f.slab((t, d, h), (0, 0, h / 2 + 0.002), c)
        f.slab((t * 0.72, d * 0.96, 0.002), (0, -0.002, h + 0.003), PAPER)
        if t > 0.026:
            f.slab((t + 0.001, 0.0015, 0.010), (0, d / 2, h * 0.78), dye(c, 1.8))
        x += t + 0.0015 + (0.05 if last else 0)


def folded(k, size, at, style, n=3, rot=(0, 0, 0)):
    """Cloth folded into a pile, each layer its own soft slab."""
    f = k.under(at, rot)
    for i in range(n):
        f.puff((size[0] - k.r.uniform(0, 0.012), size[1] - k.r.uniform(0, 0.012), size[2] / n * 1.12), (k.r.uniform(-1, 1) * 0.004, k.r.uniform(-1, 1) * 0.004, size[2] / n * i), style, n=(5, 5), soft=7, crumple=0.12, flat=0.45)


def mug(k, at, style, band=None, turn=0.0, tall=0.092, chip=False):
    f = k.under(at, (0, 0, turn))
    hue = (lambda p: blend(style, band, 1.0)[1] if 0.030 < p[2] < 0.052 else 1.0) if band else None
    f.lathe([(0, 0), (0.034, 0), (0.038, 0.006), (0.040, 0.030), (0.040, 0.031), (0.040, 0.051), (0.040, 0.052), (0.040, tall - 0.004), (0.038, tall), (0.035, tall - 0.004), (0.035, 0.014), (0, 0.012)], style, sides=16, color=hue)
    f.tube([(0.038, 0, 0.070), (0.056, 0, 0.074), (0.066, 0, 0.056), (0.058, 0, 0.034), (0.038, 0, 0.026)], 0.0062, style, 6)
    if chip:
        f.box((0.010, 0.010, 0.008), (-0.038, 0.004, tall), CREAM, rot=(0.4, 0.5, 0), bevel=0.002)


def crock(k, at, r, tall, style=CLAY, lid=True, band=None):
    p = [(0, 0), (r * 0.82, 0), (r * 0.96, tall * 0.12), (r, tall * 0.5), (r * 0.94, tall * 0.80), (r * 0.76, tall * 0.92), (r * 0.80, tall), (r * 0.70, tall), (r * 0.66, tall * 0.9), (0, tall * 0.88)]
    k.lathe(p, style, at, 16, color=(lambda q: 1.35 if q[2] - at[2] < tall * 0.45 else 0.95))
    if lid:
        k.lathe([(0, tall * 0.98), (r * 0.72, tall * 0.98), (r * 0.70, tall * 1.03), (r * 0.18, tall * 1.08), (r * 0.16, tall * 1.13), (r * 0.22, tall * 1.18), (0, tall * 1.21)], style, at, 14)


def oil_lamp(k):
    """A table lamp: turned foot, glass font, brass burner. The chimney is apart,
    since see-through things are drawn by themselves. The flame is 0.30 up."""
    k.lathe([(0, 0), (0.070, 0), (0.072, 0.010), (0.050, 0.022), (0.020, 0.034), (0.014, 0.070), (0.020, 0.084), (0.016, 0.092), (0, 0.092)], BRASS, sides=18)
    k.lathe([(0, 0.090), (0.026, 0.092), (0.062, 0.120), (0.068, 0.150), (0.058, 0.180), (0.030, 0.196), (0, 0.197)], GLASS, sides=18)
    k.lathe([(0, 0.194), (0.030, 0.194), (0.031, 0.210), (0.022, 0.216), (0.034, 0.230), (0.036, 0.246), (0.030, 0.252), (0.010, 0.262), (0, 0.262)], BRASS, sides=16)
    k.tube([(0.026, 0, 0.222), (0.056, 0, 0.222)], 0.0025, BRASS, 5)
    k.lathe([(0, -0.003), (0.011, -0.003), (0.011, 0.003), (0, 0.003)], BRASS, (0.058, 0, 0.222), 10, (0, PI / 2, 0))


def chimney_glass():
    """The lamp glass: open at both ends, thin as paper."""
    bm = bmesh.new()
    props["lathe"](bm, [(0.030, 0.246), (0.031, 0.262), (0.043, 0.292), (0.044, 0.315), (0.030, 0.360), (0.025, 0.400), (0.026, 0.470)], 0, 20)
    me = props["finish"]("House_LampGlass", bm, [bpy.data.materials["Lantern_Glass"]], 180)
    return me


def blanket(k, wide, long, top, hang, style, y0, y1, nu=20, nv=16, puffy=0.012, color=None, thick=0.012, foot=False, slope=None):
    """Bedding over a mattress `wide` across x, from y0 to y1, hanging `hang`
    down both sides in soft folds, and over the foot if asked."""
    seed, r = k.r.random() * 30, 0.05
    side = wide / 2
    def at(u, v):
        s = (u * 2 - 1) * (side + hang)
        y = y0 + (y1 - y0) * v
        a, sg = abs(s), math.copysign(1, s)
        lump = puffy * (math.sin(s * 9 + seed) * math.sin(y * 7 + seed) + 0.6 * math.sin(s * 17 + y * 11 + seed)) + (slope(s, y) if slope else 0)
        if a <= side - r:
            x, z = s, top + lump
        elif a <= side + r * 0.57:
            t = (a - side + r) / (r * 1.57) * PI / 2
            x, z = sg * (side - r + r * math.sin(t)), top - r + r * math.cos(t) + lump * (1 - t / 1.57)
        else:
            down = a - side - r * 0.57
            fold = 0.016 * math.sin(y * 16 + seed + sg) + 0.010 * math.sin(y * 29 + seed * 2)
            x, z = sg * (side + 0.006 + max(0, fold + 0.012) * min(1, down / 0.10)), top - r - down
        return x, y, z + (0.010 * math.sin(y * 5 + seed) if a > side + hang * 0.9 else 0)
    k.sheet(at, nu, nv, thick, style, color, one=True)


# -------------------------------------------------------------------- pass 1
# k takes the parts one bumps into, k.soft those one walks through.

def fireplace(k):
    s, r = k.soft, k.r
    def soot(p):
        near = math.exp(-max(0, abs(p[0]) - 0.42) / 0.16) * math.exp(-max(0, p[2] - 0.86) / 0.24)
        return 1 - 0.72 * near
    tones = [STONE, blend(STONE, ("", rgb("#6A6058")), 0.8), blend(STONE, ("", rgb("#8D8478")), 0.8), blend(STONE, ("", rgb("#5F6268")), 0.7), blend(STONE, ("", rgb("#85705C")), 0.5)]
    front = 0.200  # the breast ends here
    def course(z, tall, x0, x1):
        x = x0
        while x < x1 - 0.01:
            w = min(r.uniform(0.16, 0.44), x1 - x)
            if x1 - x - w < 0.12:
                w = x1 - x
            proud = r.uniform(0.022, 0.050)
            end = abs(x + (w if x > 0 else 0)) > 0.94
            deep = front + 0.200 + proud if end else 0.10  # those at the ends go back to the wall
            s.rock((w - 0.009, deep, tall - 0.009), (x + w / 2 + (0.018 if end else 0) * math.copysign(1, x + w / 2), front + proud - deep / 2, z + tall / 2), r.choice(tones), rot=(0, r.uniform(-1, 1) * 0.010, r.uniform(-1, 1) * 0.012), color=lambda p: soot(p), back=False)
            x += w
    # The breast itself: dark mortar just behind the stones, and what one bumps into.
    mortar = dye(STONE, 0.60)
    for sg in (-1, 1):
        k.part("left" if sg < 0 else "right").box((0.44, 0.395, 1.07), (sg * 0.72, 0.0, 0.535), mortar, color=soot, vary=0)
    k.part("over").box((1.88, 0.395, 1.73), (0, 0.0, 1.735), mortar, bevel=0.002, color=soot, vary=0)
    z, sides = 0.0, [0.17, 0.13, 0.19, 0.12, 0.15, 0.10]
    for tall in sides:  # the jambs, up to the lintel
        for sg in (-1, 1):
            w = 0.45
            split = r.uniform(0.18, 0.28) if r.random() < 0.7 else None
            cuts = [0.485, 0.485 + split, 0.95] if split else [0.485, 0.95]
            for a, b in zip(cuts, cuts[1:]):
                proud = r.uniform(0.024, 0.050)
                deep = front + 0.200 + proud
                s.rock((b - a - 0.009, deep, tall - 0.009), (sg * ((a + b) / 2 + (0.018 if b > 0.94 else 0)), front + proud - deep / 2, z + tall / 2), r.choice(tones), rot=(0, r.uniform(-1, 1) * 0.010, 0), color=soot, back=False)
        z += tall
    # One long lintel, and what is over it: long and thin, like the headland.
    s.rock((1.44, 0.44, 0.235), (0.02, front + 0.055 - 0.22, z + 0.1175), dye(STONE, 0.95), color=soot, rough=0.16, back=False)
    for sg in (-1, 1):
        s.rock((0.215, 0.43, 0.225), (sg * 0.855 + 0.01 * (sg < 0), front + 0.030 - 0.215, z + 0.1175), r.choice(tones), color=soot, back=False)
    z += 0.24
    while z < 2.585:
        tall = min(r.uniform(0.085, 0.185), 2.60 - z)
        if 2.60 - z - tall < 0.07:
            tall = 2.60 - z
        course(z, tall, -0.95, 0.95)
        z += tall
    # Grate, coals, and two logs burnt through.
    for i in range(5):
        s.tube([(-0.27, 0.10 - i * 0.055, 0.115), (0.27, 0.10 - i * 0.055, 0.112)], 0.009, IRON, 6)
    for z in (0.15, 0.20):
        s.tube([(-0.30, 0.125, z), (0.30, 0.125, z)], 0.008, IRON, 6)
    for sg in (-1, 1):
        s.tube([(sg * 0.29, 0.135, 0.0), (sg * 0.29, 0.125, 0.10), (sg * 0.29, 0.125, 0.27), (sg * 0.29, 0.14, 0.29)], [0.013, 0.011, 0.011, 0.016], IRON, 8)
        s.tube([(sg * 0.27, -0.14, 0.0), (sg * 0.27, -0.13, 0.24)], 0.011, IRON, 6)
        s.tube([(sg * 0.28, 0.125, 0.11), (sg * 0.27, -0.13, 0.11)], 0.010, IRON, 6)
    for i in range(26):
        q = r.uniform(0.035, 0.062)
        s.rock((q * 1.3, q, q), (r.uniform(-0.22, 0.22), r.uniform(-0.11, 0.09), 0.135 + r.uniform(0, 0.03)), COALS, rot=(r.random() * 3, r.random() * 3, r.random() * 3), rough=0.4)
    for x, y, z, turn, tip in ((-0.02, -0.05, 0.215, 0.18, 0.06), (0.03, 0.045, 0.205, -0.22, -0.05), (0.0, 0.0, 0.275, 0.75, 0.10)):
        f = s.under((x, y, z), (0, tip, turn))
        f.tube([(-0.20, 0, 0), (-0.19, 0, 0.002), (-0.05, 0.006, 0.004), (0.10, -0.004, 0), (0.19, 0, 0.004), (0.20, 0, 0.004)], [0.026, 0.040, 0.044, 0.041, 0.038, 0.024], CHAR, 9)


def hearth(k):
    at = -0.85
    for w in (0.52, 0.66, 0.52):
        k.rock((w - 0.008, 0.50, 0.034), (at + w / 2, 0, 0.013), dye(SLATE, k.r.uniform(1.0, 1.35)), rough=0.05, rot=(0, 0, k.r.uniform(-1, 1) * 0.006))
        at += w


def mantel(k):
    s, r = k.soft, k.r
    line = [(x, 0.006 * math.sin(x * 5 + 1), 0.06 + 0.005 * math.sin(x * 7)) for x in np.linspace(-0.92, 0.92, 11)]
    s.sweep(line, [(-0.086, -0.060), (0.080, -0.060), (0.100, -0.040), (0.098, 0.048), (0.088, 0.060), (-0.086, 0.060)], DARK, grow=[r.uniform(0.96, 1.03) for _ in line])
    for x in (-0.62, 0.60):  # corbels
        s.rock((0.15, 0.17, 0.17), (x, -0.005, -0.083), dye(STONE, 0.92))
    for x in (-0.31, 0.44):  # where a bolt once went through
        s.lathe([(0, 0), (0.011, 0), (0.011, 0.003), (0, 0.003)], CHAR, (x, -0.0995, 0.065), 10, (PI / 2, 0, 0))
        s.lathe([(0, 0), (0.012, 0), (0.012, 0.002), (0, 0.002)], IRON, (x, 0.0995, 0.065), 10, (-PI / 2, 0, 0))


def settle(k):
    b = k.part("back")
    for i in range(4):  # the box and seat
        k.box((1.52, 0.128, 0.032), (0, -0.215 + i * 0.137 + 0.012, 0.416 - 0.003 * (i % 2)), DARK, bevel=0.007)
    boards(k, 1.46, 0.36, 0.022, (0, 0.235, 0.215), DARK, 7)
    k.box((1.52, 0.035, 0.05), (0, 0.235, 0.045), DARK)
    for sg in (-1, 1):  # solid ends: one curved cut from arm to back
        x = sg * 0.775
        edge = [(0.300, 0.0), (0.300, 0.56), (0.285, 0.615), (0.235, 0.635), (0.08, 0.632), (-0.08, 0.66), (-0.185, 0.76), (-0.235, 0.90), (-0.262, 0.95), (-0.305, 0.95), (-0.305, 0.0)]
        target = b if False else b
        n, v = len(edge), []
        for dx in (-0.018, 0.018):
            v += [(x + dx, y, z) for y, z in edge]
        target.add(v, [list(range(n)), list(range(n, 2 * n))] + [[i, (i + 1) % n, n + (i + 1) % n, n + i] for i in range(n)], DARK)
    boards(b, 1.51, 0.52, 0.020, (0, -0.268, 0.665), DARK, 8, rot=(0.09, 0, 0))
    b.strap([(-0.77, -0.300, 0.925), (0, -0.302, 0.918), (0.77, -0.300, 0.925)], 0.05, 0.045, DARK)
    k.soft.puff((1.48, 0.50, 0.085), (0, 0.020, 0.428), PLUM, n=(16, 8), soft=5, dents=((-0.32, 0.02, 0.17, 0.028), (0.36, 0.0, 0.15, 0.018)), crumple=0.05)


def mara_chair(k):
    def shape(s):
        base = rbox(s, (0, 0.03, 0.28), (0.33, 0.34, 0.14), 0.06)
        cushion = rbox(s, (0, 0.075, 0.445), (0.245, 0.30, 0.075), 0.055)
        dent = s.ball((0.01, 0.10, 0.58), (0.21, 0.23, 0.085))
        cushion = cut(cushion, dent, 0.05)
        back = rbox(s, (0, -0.265, 0.70), (0.285, 0.080, 0.325), 0.075, 0.17)
        back = cut(back, s.ball((0, -0.10, 0.70), (0.20, 0.085, 0.24)), 0.06)
        out = melt(base, back, 0.03)
        for sg in (-1, 1):
            arm = s.limb([(sg * 0.315, 0.31, 0.585), (sg * 0.325, 0.0, 0.600), (sg * 0.305, -0.22, 0.630)], [0.062, 0.064, 0.060])
            under = rbox(s, (sg * 0.318, 0.05, 0.42), (0.048, 0.285, 0.17), 0.045)
            wing = rbox(s, (sg * 0.300, -0.165, 0.815), (0.040, 0.125, 0.165), 0.038, 0.12)
            out = melt(melt(out, melt(arm, under, 0.03), 0.018), wing, 0.035)
        out = np.minimum(out, cushion + 0.0)
        return out + 0.0025 * s.noise(0.11, 3)
    fz = fuzz(0.05, 0.10)
    def hue(p, n):
        c = fz(p)
        c = c * (1 + 0.75 * np.clip(1 - np.abs(p[:, 2] - 0.655) / 0.035, 0, 1) * (np.abs(p[:, 0]) > 0.25) * (p[:, 1] > -0.05) * np.clip(n[:, 2], 0, 1))  # arms rubbed pale
        c = c * (1 - 0.35 * np.clip((0.30 - p[:, 2]) / 0.2, 0, 1))
        seam = np.abs(np.abs(p[:, 0]) - 0.248) < 0.012
        return c * np.where(seam & (p[:, 2] > 0.36) & (p[:, 2] < 0.52), 0.55, 1)
    k.clay((-0.42, -0.45, 0.08), (0.42, 0.44, 1.08), 0.0125, shape, TEAL, 3600, hue)
    for x, y in ((-0.28, 0.32), (0.28, 0.32), (-0.27, -0.27), (0.27, -0.27)):
        k.lathe([(0, 0), (0.014, 0), (0.020, 0.020), (0.026, 0.055), (0.018, 0.075), (0.030, 0.10), (0.030, 0.15), (0, 0.15)], DARK, (x, y, 0), 10)
    # A cream throw over one arm, slipped.
    def at(u, v):
        a = (v * 2 - 1) * 0.30
        x = 0.320 + 0.079 * math.sin(max(-PI / 2, min(PI / 2, a / 0.075)))
        z = 0.680 - max(0, abs(a) - 0.075) * 1.0 - 0.079 * (1 - math.cos(max(-PI / 2, min(PI / 2, a / 0.075))))
        y = -0.02 + u * 0.24 + 0.02 * math.sin(v * 5)
        return x + 0.012 * math.sin(u * 9 + v * 3), y, z + 0.004 * math.sin(u * 14)
    k.soft.sheet(at, 8, 16, 0.010, CREAM, lambda p: 0.86 + 0.14 * math.sin(p[1] * 110))


def friend_chair(k):
    for sg in (-1, 1):
        x = sg * 0.335
        leg(k, x, 0.33, 0.60, 0.048, DOCK, 0.80)
        k.box((0.044, 0.044, 0.86), (x, -0.305, 0.425), DOCK, rot=(0.10, 0, 0))
        k.strap([(x, 0.385, 0.612), (x, 0.0, 0.606), (x, -0.33, 0.590)], 0.078, 0.024, DOCK)
        k.box((0.026, 0.62, 0.060), (x, 0.01, 0.300), DOCK, rot=(-0.05, 0, 0))
        k.box((0.022, 0.62, 0.030), (x, 0.01, 0.12), DOCK)
    k.box((0.63, 0.030, 0.062), (0, 0.325, 0.315), DOCK)
    k.box((0.63, 0.030, 0.062), (0, -0.265, 0.270), DOCK)
    for i in range(5):  # under the cushion, and up the back
        k.box((0.62, 0.075, 0.014), (0, 0.27 - i * 0.12, 0.345 - i * 0.010), DOCK)
        k.box((0.066, 0.014, 0.52), ((i - 2) * 0.125, -0.335, 0.575), DOCK, rot=(0.17, 0, 0))
    k.box((0.65, 0.030, 0.075), (0, -0.375, 0.810), DOCK, rot=(0.17, 0, 0))
    k.soft.puff((0.60, 0.60, 0.135), (0, 0.030, 0.345), CREAM, rot=(-0.06, 0, 0), n=(10, 10), soft=4, dents=((0, 0.02, 0.2, 0.012),), crumple=0.03)
    k.soft.puff((0.56, 0.44, 0.125), (0, -0.285, 0.655), CREAM, rot=(PI / 2 + 0.20, 0, 0), n=(9, 8), soft=4, crumple=0.04)


def rag_rug(k, wide, long, rings, styles):
    """Plaited rag, wound out from the middle."""
    s, r = k.soft, k.r
    a, b, step = wide / 2, long / 2, min(wide, long) / 2 / rings
    for i in range(rings):
        q = i * step + step * 0.5
        rx, ry = max(a - q, 0.01), max(b - q, 0.01)
        n = max(12, round((rx + ry) * 22))
        c = dye(styles[(i * 2 + i // 3) % len(styles)], r.uniform(0.82, 1.12))
        wob = r.random() * 9
        line = [(math.cos(t) * (rx + 0.007 * min(1, rx * 3) * math.sin(3 * t + wob)), math.sin(t) * (ry + 0.008 * min(1, rx * 3) * math.sin(2 * t + wob)), 0.006) for t in np.linspace(0, TAU, n, endpoint=False)]
        s.sweep(line, [(-step * 0.52, -0.004), (step * 0.52, -0.004), (step * 0.30, 0.008), (-step * 0.30, 0.008)], c, closed=True, skip=(0,), color=lambda p: 0.84 + 0.3 * ((math.atan2(p[1], p[0]) * (rx + ry) * 9) % 1))


def rug(k):
    rag_rug(k, 1.7, 2.2, 14, (PLUM, dye(CREAM, 0.75), TEAL, dye(PLUM, 1.5), dye(CREAM, 0.5)))


def desk(k):
    boards(k, 1.10, 0.55, 0.030, (0, 0, 0.745), DOCK, 3, rot=(PI / 2, 0, 0), upright=False)
    for x in (-0.50, 0.50):
        for y in (-0.225, 0.225):
            leg(k, x, y, 0.73, 0.052, DEEP)
    for y, w in ((-0.235, 1.0), ):
        k.box((w, 0.020, 0.115), (0, y, 0.670), DEEP)
    for x in (-0.505, 0.505):
        k.box((0.020, 0.44, 0.115), (x, 0, 0.670), DEEP)
    k.box((0.30, 0.020, 0.115), (-0.36, 0.238, 0.670), DEEP)
    k.box((0.10, 0.020, 0.115), (0.46, 0.238, 0.670), DEEP)
    drawer(k, 0.62, 0.092, (0.10, 0.232, 0.670), DEEP, 1, 0.014)
    k.soft.box((1.06, 0.014, 0.055), (0, -0.262, 0.787), DEEP)


def desk_chair(k):
    chair(k, DOCK, 0.42, 0.42, 0.86)


def woodbox(k):
    for sg in (-1, 1):
        boards(k, 0.80, 0.40, 0.024, (0, sg * 0.195, 0.215), DOCK, 3, upright=False)
        boards(k, 0.37, 0.36, 0.024, (sg * 0.36, 0, 0.200), DOCK, 3, upright=False)
        for y in (-0.165, 0.165):
            k.box((0.034, 0.034, 0.40), (sg * 0.325, y, 0.205), DARK)
    k.box((0.72, 0.36, 0.02), (0, 0, 0.05), DOCK)
    for i, (x, y, z) in enumerate(((-0.02, -0.115, 0.27), (0.01, 0.0, 0.28), (-0.01, 0.115, 0.27), (0.02, -0.06, 0.375), (-0.02, 0.062, 0.38), (0.0, 0.0, 0.465))):
        k.soft.log(400 + i, 0.60, 0.058 + 0.006 * (i % 3), 0.35 if i % 2 else 1.5, (x, y, z), (k.r.uniform(-0.6, 0.6) + (PI if i == 3 else 0), k.r.uniform(-0.04, 0.04), k.r.uniform(-0.05, 0.05)))


def boot_bench(k):
    s = k.soft
    boards(k, 1.10, 0.36, 0.040, (0, 0, 0.420), DOCK, 2, rot=(PI / 2, 0, 0), upright=False)
    for x in (-0.49, 0.03, 0.49):
        k.box((0.036, 0.31, 0.40), (x, 0, 0.20), DOCK, taper=(1, 0.92))
    boards(k, 0.98, 0.29, 0.020, (0, 0, 0.140), DOCK, 2, rot=(PI / 2, 0, 0), upright=False)
    def boot(c):
        leg_ = c.limb([(0, -0.055, 0.05), (0, -0.060, 0.14), (0, -0.066, 0.235)], [0.042, 0.046, 0.055])
        foot = melt(c.ball((0, -0.045, 0.040), (0.040, 0.052, 0.045)), c.ball((0, 0.060, 0.034), (0.046, 0.078, 0.036)), 0.05)
        b = np.maximum(melt(leg_, foot, 0.05), 0.004 - c.z)
        b = np.maximum(b, c.z - 0.245)
        hole = c.limb([(0, -0.064, 0.19), (0, -0.068, 0.30)], [0.040, 0.048])
        return cut(b, hole)
    black = ("Indoor_Glaze", rgb("#2E3330"))
    hue = lambda p, n: np.where(p[:, 2] < 0.022, 1.9, 1.0) * np.where(p[:, 2] > 0.226, 1.7, 1.0)
    where = [((0.17, 0.01, 0.150), (0, 0, 0.16)), ((0.31, -0.105, 0.198), (PI / 2 * 0.98, 0, 1.25))]
    for at, rot in where:
        s.clay((-0.075, -0.15, -0.01), (0.075, 0.16, 0.27), 0.0085, boot, black, 900, hue, at, rot)


def range_(k):
    """After the cottage range in the photographs: framed doors on strap
    hinges, a rail along the front, ring plates on top."""
    s = k.soft
    k.box((0.93, 0.58, 0.60), (0, -0.01, 0.50), IRON, bevel=0.012)
    k.box((0.98, 0.63, 0.034), (0, 0, 0.832), dye(IRON, 1.25), bevel=0.010)
    k.box((0.95, 0.60, 0.030), (0, -0.002, 0.185), dye(IRON, 1.2), bevel=0.010)
    for x in (-0.41, 0.41):
        for y in (-0.25, 0.23):
            k.tube([(x * 1.06, y * 1.08, 0), (x * 1.05, y * 1.07, 0.03), (x, y, 0.09), (x * 0.98, y * 0.98, 0.18)], [0.026, 0.016, 0.022, 0.040], IRON, 8)
    y = 0.282
    def framed(x, z, w, h, hinge):
        k.box((w, 0.022, h), (x, y + 0.006, z), dye(IRON, 1.15), bevel=0.007)
        k.box((w - 0.075, 0.012, h - 0.075), (x, y + 0.020, z), IRON, bevel=0.006)
        for q in (-1, 1):
            zz = z + q * h * 0.30
            k.strap([(x + hinge * w * 0.52, y + 0.021, zz), (x + hinge * w * 0.10, y + 0.021, zz)], 0.020, 0.008, dye(IRON, 1.5))
            k.tube([(x + hinge * w * 0.52, y + 0.020, zz - 0.02), (x + hinge * w * 0.52, y + 0.020, zz + 0.02)], 0.009, dye(IRON, 1.5), 8)
        k.tube([(x - hinge * w * 0.36, y + 0.030, z), (x - hinge * w * 0.36, y + 0.050, z), (x - hinge * w * 0.20, y + 0.052, z - 0.012)], [0.010, 0.008, 0.011], BRASS, 8)
    framed(0.225, 0.485, 0.400, 0.44, 1)   # the oven
    framed(-0.250, 0.600, 0.290, 0.21, -1)  # the fire
    for i in range(5):
        k.box((0.013, 0.006, 0.070), (-0.310 + i * 0.030, y + 0.027, 0.600), CHAR, bevel=0.002)
    k.box((0.310, 0.024, 0.150), (-0.250, y + 0.007, 0.375), dye(IRON, 1.15), bevel=0.007)  # the ash drawer
    s.tube([(-0.30, y + 0.018, 0.385), (-0.29, y + 0.046, 0.385), (-0.21, y + 0.046, 0.385), (-0.20, y + 0.018, 0.385)], 0.007, BRASS, 6)
    for i in range(3):
        k.box((0.05, 0.006, 0.012), (-0.31 + i * 0.06, y + 0.022, 0.265), CHAR, bevel=0.002)
    s.tube([(-0.44, 0.352, 0.780), (0.44, 0.352, 0.780)], 0.0095, BRASS, 8)
    for x in (-0.40, 0.0, 0.40):
        s.tube([(x, 0.300, 0.790), (x, 0.352, 0.780)], 0.009, BRASS, 6)
    for x, yy in ((-0.24, 0.13), (-0.24, -0.15), (0.20, 0.13), (0.20, -0.15)):  # rings
        k.lathe([(0, 0.846), (0.112, 0.846), (0.112, 0.857), (0.104, 0.8595), (0.100, 0.856), (0.062, 0.856), (0.058, 0.8595), (0, 0.8585)], dye(IRON, 1.45 if x < 0 else 1.2), (x, yy, 0), 20)
    # A cloth on the rail, and the wall behind.
    def at(u, v):
        a = (v * 2 - 1.15) * 0.24
        return 0.17 + u * 0.24 + 0.006 * math.sin(v * 6), 0.352 + 0.013 * math.copysign(1, a) * min(1, abs(a) / 0.02) + 0.005 * math.sin(u * 12), 0.792 - abs(a)
    s.sheet(at, 7, 14, 0.005, LINEN, lambda p: 0.55 if 0.565 < p[2] < 0.585 or 0.60 < p[2] < 0.607 else 1.0)
    z = 0.852
    for tall in (0.15, 0.115, 0.17, 0.10):  # the same stone as the hearth, in thin courses
        x = -0.485
        while x < 0.484:
            w = k.r.uniform(0.15, 0.36)
            w = 0.485 - x if 0.485 - x - w < 0.12 else w
            s.rock((w - 0.008, 0.045, tall - 0.008), (x + w / 2, -0.300 + k.r.uniform(-0.004, 0.006), z + tall / 2), dye(STONE, k.r.uniform(0.62, 0.95)), rough=0.10)
            x += w
        z += tall
    s.box((0.96, 0.020, 0.53), (0, -0.314, 1.118), dye(STONE, 0.35))


def range_flue(k):
    s = k.soft
    s.lathe([(0, 0), (0.095, 0), (0.098, 0.03), (0.080, 0.05), (0.075, 0.06), (0.075, 0.66), (0.081, 0.665), (0.081, 0.690), (0.075, 0.695), (0.075, 1.69), (0.115, 1.70), (0.120, 1.735), (0, 1.735)], IRON, sides=18)
    s.tube([(0.070, 0, 0.64), (0.115, 0, 0.64), (0.125, 0, 0.61)], 0.006, IRON, 6)
    s.lathe([(0, -0.012), (0.014, -0.008), (0.014, 0.008), (0, 0.012)], BRASS, (0.126, 0, 0.60), 8)


def counter(k):
    s = k.soft
    # A top in three boards, cut round the sink: that is 0.80 wide at x = -0.45.
    for y, w, seg in ((-0.225, 0.146, ((-1.20, -0.865), (-0.035, 1.20))), (-0.02, 0.255, ((-1.20, -0.865), (-0.035, 1.20))), (0.2175, 0.165, ((-1.20, 1.20),))):
        for a, b in seg:
            k.box((b - a, w, 0.038), ((a + b) / 2, y - 0.002, 0.861), DOCK, bevel=0.006)
    k.box((2.34, 0.035, 0.80), (0, -0.265, 0.44), SEA)
    for x in (-1.16, -0.90, 0.0, 0.58, 1.16):
        k.box((0.030, 0.50, 0.78), (x, -0.01, 0.45), SEA)
    k.box((2.36, 0.50, 0.025), (0, -0.01, 0.10), SEA)
    k.box((2.36, 0.028, 0.075), (0, 0.245, 0.803), SEA)
    k.box((2.36, 0.028, 0.075), (0, 0.225, 0.040), dye(SEA, 0.6))
    for x, w, side in ((-1.03, 0.235, -1), (0.29, 0.54, 1), (0.87, 0.55, -1)):
        door(k, w, 0.665, (x, 0.232, 0.425), SEA, 2 if w < 0.3 else 4, side, swing=0.05 if x == 0.87 else 0)
    def curtain(u, v):  # under the sink, instead of a door
        x = -0.885 + u * 0.87
        fold = 0.020 * math.sin(u * 42) + 0.008 * math.sin(u * 23 + 1)
        return x, 0.245 + fold * (0.35 + 0.65 * v), 0.765 - 0.675 * v + 0.006 * math.sin(u * 30)
    s.sheet(curtain, 60, 5, 0.006, LINEN, lambda p: 0.72 + 0.28 * min(1, max(0, (p[1] - 0.225) / 0.035)))
    s.tube([(-0.89, 0.246, 0.768), (-0.01, 0.246, 0.768)], 0.006, BRASS, 6)


def sink(k):
    """Five slabs of slate, and the pump that feeds it from the cistern."""
    s = k.soft
    # In this frame the counter top is at 0.22.
    s.rock((0.80, 0.030, 0.215), (0, 0.205, 0.118), SLATE, rough=0.04)
    s.rock((0.80, 0.030, 0.215), (0, -0.215, 0.118), SLATE, rough=0.04)
    for sg in (-1, 1):
        s.rock((0.030, 0.40, 0.212), (sg * 0.385, -0.005, 0.117), dye(SLATE, 1.1), rough=0.04)
    s.rock((0.76, 0.41, 0.026), (0, -0.005, 0.025), dye(SLATE, 0.8), rough=0.03)
    s.lathe([(0, 0), (0.026, 0), (0.026, 0.004), (0, 0.004)], BRASS, (-0.10, 0, 0.038), 12)
    f = s.under((0.475, -0.12, 0.222))
    f.lathe([(0, 0), (0.075, 0), (0.075, 0.014), (0.045, 0.022), (0.040, 0.040), (0.040, 0.25), (0.052, 0.262), (0.056, 0.30), (0.060, 0.355), (0.054, 0.37), (0.020, 0.385), (0, 0.386)], IRON, sides=16)
    f.tube([(-0.035, 0, 0.315), (-0.09, 0, 0.330), (-0.150, 0.010, 0.325), (-0.185, 0.016, 0.285), (-0.188, 0.018, 0.245)], [0.026, 0.023, 0.021, 0.020, 0.023], IRON, 10)
    f.tube([(0.0, 0, 0.37), (0.0, 0, 0.455)], 0.007, IRON, 6)
    f.tube([(-0.035, 0, 0.440), (0.01, 0, 0.462), (0.075, 0.0, 0.425), (0.13, 0.0, 0.32), (0.16, 0, 0.20), (0.175, 0, 0.175)], [0.010, 0.012, 0.011, 0.010, 0.012, 0.016], IRON, 8)
    f.tube([(0.045, 0, 0.35), (0.055, 0, 0.435)], [0.012, 0.009], IRON, 6)


def table(k):
    boards(k, 1.60, 0.85, 0.034, (0, 0, 0.743), DOCK, 5, rot=(PI / 2, 0, 0), upright=False, gap=0.003)
    for x in (-0.71, 0.71):
        for y in (-0.345, 0.345):
            leg(k, x, y, 0.725, 0.072, SEA, 0.66)
    for sg in (-1, 1):
        k.box((1.36, 0.022, 0.110), (0, sg * 0.350, 0.668), SEA)
        k.box((0.022, 0.63, 0.110), (sg * 0.715, 0, 0.668), SEA)
    drawer(k, 0.42, 0.088, (0.25, 0.356, 0.668), dye(SEA, 0.92), 1, 0.02)


def kitchen_chair_w(k):
    chair(k, DOCK, 0.44, 0.44, 0.88, back="spindle")


def kitchen_chair_e(k):
    chair(k, SEA, 0.44, 0.44, 0.84, rush=True)


def plate(k, at, r, style, rot=(0, 0, 0), rim=None):
    hue = (lambda p: 1.0)
    f = k.under(at, rot)
    f.lathe([(0, 0), (r * 0.58, 0), (r * 0.66, 0.006), (r * 0.99, 0.017), (r, 0.020), (r * 0.97, 0.021), (r * 0.64, 0.011), (r * 0.56, 0.006), (0, 0.006)], style, sides=16)
    if rim:
        f.lathe([(r * 0.86, 0.0165), (r * 0.94, 0.0195), (r * 0.94, 0.0208), (r * 0.86, 0.0178)], rim, sides=16)


def dresser(k):
    s, r = k.soft, k.r
    k.box((1.40, 0.45, 0.034), (0, 0, 0.863), DOCK, bevel=0.007)
    k.box((1.36, 0.030, 0.80), (0, -0.205, 0.45), SEA)
    for x in (-0.665, 0.0, 0.665):
        k.box((0.030, 0.41, 0.80), (x, 0, 0.45), SEA)
    k.box((1.36, 0.40, 0.024), (0, 0, 0.09), SEA)
    k.box((1.36, 0.024, 0.09), (0, 0.185, 0.045), dye(SEA, 0.7))
    for sg in (-1, 1):
        drawer(k, 0.625, 0.150, (sg * 0.332, 0.200, 0.758), SEA, 2, 0.012 if sg > 0 else 0)
        door(k, 0.632, 0.555, (sg * 0.332, 0.196, 0.390), SEA, 4, sg)
    # The rack is thin, so nobody walks into it: soft.
    boards(s, 1.32, 1.05, 0.016, (0, -0.212, 1.405), dye(SEA, 0.82), 9)
    for x in (-0.665, 0.665):
        s.box((0.026, 0.20, 1.06), (x, -0.120, 1.410), SEA)
    s.box((1.40, 0.235, 0.030), (0, -0.108, 1.935), SEA, bevel=0.010)
    s.strap([(-0.66, -0.022, 1.888), (0, -0.022, 1.900), (0.66, -0.022, 1.888)], 0.012, 0.075, SEA)
    shelves = (1.170, 1.445, 1.700)
    for z in shelves:
        s.box((1.31, 0.175, 0.022), (0, -0.120, z), SEA)
        s.tube([(-0.65, -0.050, z + 0.034), (0.65, -0.050, z + 0.034)], 0.006, SEA, 6)
    lots = [(0.118, ENAMEL, glaze("#4F6E78")), (0.105, dye(CLAY, 1.1), None), (0.112, ENAMEL, None), (0.100, glaze("#8FA5A2"), ENAMEL), (0.116, ENAMEL, glaze("#7A5A66")), (0.108, dye(ENAMEL, 0.85), glaze("#96603F"))]
    for shelf, xs in ((0, (-0.50, -0.23, 0.05, 0.34)), (1, (-0.52, -0.27, -0.01, 0.50)), (2, (0.34,))):
        for x in xs:
            q, st, rim = lots[r.randrange(6)]
            q = 0.094 if shelf == 2 else q
            plate(s, (x, -0.180, shelves[shelf] + 0.012 + q), q, st, (-PI / 2 + 0.20, 0, 0), rim)
    for x, z, st in ((0.25, 1, ENAMEL), (-0.50, 2, CLAY), (-0.30, 2, glaze("#8FA5A2")), (-0.08, 2, ENAMEL)):
        s.lathe([(0, 0), (0.035, 0), (0.038, 0.008), (0.070, 0.045), (0.076, 0.062), (0.071, 0.062), (0.058, 0.040), (0, 0.016)], st, (x, -0.115, shelves[z] + 0.012), 16)
    for i, x in enumerate((-0.45, -0.27, -0.09, 0.09, 0.27, 0.45)):  # six hooks, four cups
        s.tube([(x, -0.040, 1.158), (x, -0.036, 1.128), (x, -0.024, 1.122), (x, -0.018, 1.134)], 0.0025, BRASS, 5)
        if i not in (2, 5):
            st = (ENAMEL, CLAY, 0, glaze("#6F8A8C"), dye(ENAMEL, 0.8))[i]
            f = s.under((x - 0.035, -0.045, 1.062), (0, 0.5, r.uniform(-0.3, 0.3)))
            f.lathe([(0, 0), (0.024, 0), (0.036, 0.030), (0.040, 0.062), (0.036, 0.062), (0.030, 0.030), (0, 0.008)], st, sides=14)
            f.tube([(0.036, 0, 0.052), (0.056, 0, 0.048), (0.056, 0, 0.026), (0.034, 0, 0.018)], 0.004, st, 5)
    crock(s, (0.50, -0.03, 0.880), 0.075, 0.17)
    s.lathe([(0, 0), (0.060, 0), (0.075, 0.06), (0.070, 0.12), (0.045, 0.17), (0.052, 0.21), (0.046, 0.21), (0.038, 0.17), (0, 0.15)], ENAMEL, (-0.46, -0.02, 0.880), 16)
    s.tube([(-0.51, -0.02, 1.070), (-0.555, -0.02, 1.05), (-0.565, -0.02, 0.99), (-0.533, -0.02, 0.950)], 0.007, ENAMEL, 6)


def runner(k):
    s = k.soft
    def at(u, v):
        x, y = (u - 0.5) * 1.90, (v - 0.5) * 0.65
        curl = max(0, x - 0.86) * max(0, y - 0.20) * 3.2
        return x - curl * 0.5, y + 0.004 * math.sin(x * 6), 0.007 + 0.0015 * math.sin(x * 23) + curl
    bands = [PLUM[1], CREAM[1], PLUM[1], dye(PLUM, 1.6)[1], TEAL[1], CREAM[1], dye(PLUM, 0.8)[1]]
    s.sheet(at, 76, 4, 0.009, PLUM, lambda p: bands[int((p[0] + 1) * 9.5) * 3 % 7], one=True)
    for x in (-0.955, 0.955):
        for i in range(16):
            y = -0.31 + i * 0.0413
            s.slab((0.035, 0.008, 0.004), (x, y, 0.005 + (0.02 if x > 0 and i > 13 else 0)), CREAM, rot=(0, 0, k.r.uniform(-0.3, 0.3)))


def peg(k, at, style=DOCK, out=0.075):
    k.tube([at, (at[0], at[1] + out * 0.7, at[2] + 0.008), (at[0], at[1] + out * 0.72, at[2] + 0.008), (at[0], at[1] + out, at[2] + 0.016)], [0.008, 0.007, 0.012, 0.010], style, 8)


def hall_pegs(k):
    s = k.soft
    s.box((0.60, 0.018, 0.090), (0, -0.030, 0.100), DOCK, bevel=0.007)
    for x in (-0.25, -0.06, 0.25):
        peg(s, (x, -0.022, 0.100), out=0.062)
    # The lantern's own hook, long enough to hold it clear of the wall.
    s.tube([(0.12, -0.022, 0.095), (0.12, 0.030, 0.088), (0.12, 0.100, 0.076), (0.12, 0.118, 0.080), (0.12, 0.124, 0.098)], 0.0055, IRON, 7)
    # The tower key, on an iron ring; the house key, on amber wool.
    f = s.under((-0.06, 0.022, 0.045))
    f.tube(ring(0.034, 16, (0, 0, 0.030), turn=Matrix.Rotation(PI / 2, 4, "X")), 0.0032, IRON, 6, closed=True)
    f.tube(ring(0.013, 10, (0, 0, -0.018), turn=Matrix.Rotation(PI / 2, 4, "X")), 0.0035, IRON, 6, closed=True)
    f.tube([(0, 0, -0.031), (0, 0, -0.125)], 0.0042, IRON, 6)
    f.slab((0.026, 0.004, 0.026), (0.013, 0, -0.110), IRON)
    f = s.under((-0.25, 0.022, 0.060))
    f.tube([(0, 0, 0.055), (-0.012, 0, 0.0), (-0.004, 0, -0.050), (0.006, 0, -0.050), (0.012, 0, 0.0)], 0.0028, AMBER, 5, closed=True)
    f.tube(ring(0.010, 10, (0, 0, -0.060), turn=Matrix.Rotation(PI / 2, 4, "X")), 0.0026, BRASS, 5, closed=True)
    f.tube([(0, 0, -0.070), (0, 0, -0.112)], 0.003, BRASS, 5)
    f.slab((0.013, 0.003, 0.014), (0.007, 0, -0.105), BRASS)


def bath(k):
    outer = [(0, 0.115), (0.60, 0.120), (0.82, 0.20), (0.93, 0.40), (0.975, 0.555), (0.975, 0.560)]
    inner = [(0.93, 0.560), (0.93, 0.555), (0.875, 0.40), (0.76, 0.215), (0.52, 0.155), (0, 0.150)]
    out = dye(DEEP, 1.0)
    k.lathe(outer + [(0.950, 0.556), (0.900, 0.40), (0.775, 0.206), (0.51, 0.134), (0, 0.131)], ("Indoor_Paint", out[1]), oval=(0.80, 0.350), square=2.7, sides=40)
    k.lathe([(0.0, 0.139), (0.51, 0.142), (0.775, 0.211), (0.893, 0.40), (0.940, 0.562)] + inner, ENAMEL, oval=(0.80, 0.350), square=2.7, sides=40, vary=0.0, color=lambda p: 0.80 if p[2] < 0.20 and abs(p[0] - 0.05) < 0.05 and abs(p[1]) < 0.05 else 1.0)
    rim = [((abs(math.cos(a)) ** 2.7 + abs(math.sin(a)) ** 2.7) ** (-1 / 2.7), a) for a in np.linspace(0, TAU, 44, endpoint=False)]
    k.tube([(math.cos(a) * q * 0.775, math.sin(a) * q * 0.338, 0.572) for q, a in rim], 0.024, ENAMEL, 10, closed=True, vary=0)
    for sx in (-1, 1):
        for sy in (-1, 1):
            k.tube([(sx * 0.50, sy * 0.21, 0.150), (sx * 0.555, sy * 0.265, 0.115), (sx * 0.565, sy * 0.275, 0.055), (sx * 0.590, sy * 0.292, 0.018), (sx * 0.612, sy * 0.306, 0.020)], [0.034, 0.030, 0.018, 0.022, 0.012], IRON, 8)
    k.soft.lathe([(0, 0), (0.024, 0), (0.024, 0.004), (0, 0.005)], BRASS, (0.30, 0, 0.158), 12)


def basin(k):
    s = k.soft
    s.box((0.55, 0.030, 0.20), (0, -0.208, 0.150), ENAMEL, bevel=0.010, vary=0)
    f = [(0.0, -0.02), (0.5, -0.015), (0.86, 0.04), (1.0, 0.120), (1.0, 0.150), (0.97, 0.158), (0.90, 0.152), (0.78, 0.075), (0.45, 0.022), (0, 0.016)]
    s.lathe(f, ENAMEL, (0, 0, 0), 32, oval=(0.272, 0.222), square=3.6, vary=0)
    for x in (-0.17, 0.17):
        s.tube([(x, -0.215, -0.16), (x, -0.205, -0.08), (x, -0.06, -0.018), (x, 0.10, 0.010)], [0.009, 0.011, 0.011, 0.007], IRON, 7)
        g = s.under((x * 0.62, -0.165, 0.158))
        g.lathe([(0, 0), (0.017, 0), (0.017, 0.008), (0.010, 0.014), (0.010, 0.060), (0, 0.062)], BRASS, sides=10)
        g.tube([(0, 0, 0.042), (0, 0.045, 0.046), (0, 0.075, 0.036), (0, 0.078, 0.018)], [0.010, 0.009, 0.008, 0.009], BRASS, 8)
        for t in (0, PI / 2):
            g.tube([(math.cos(t) * 0.024, math.sin(t) * 0.024, 0.070), (-math.cos(t) * 0.024, -math.sin(t) * 0.024, 0.070)], 0.0055, BRASS, 6)
    s.tube([(0, 0, -0.01), (0, 0, -0.14), (0, -0.03, -0.20), (0, -0.085, -0.20), (0, -0.11, -0.14), (0, -0.20, -0.12)], 0.018, dye(BRASS, 0.7), 9)
    # Two brushes in one glass: one worn flat, one still in its paper.
    g = s.under((0.185, -0.120, 0.158))
    g.lathe([(0, 0), (0.024, 0), (0.029, 0.085), (0.026, 0.085), (0.022, 0.006), (0, 0.006)], dye(GLASS, 1.35), sides=14)
    g.tube([(0.012, 0, 0.010), (-0.018, 0.004, 0.150)], 0.0035, BONE, 5)
    for i in range(3):
        g.slab((0.010, 0.012, 0.011), (-0.022 + 0.004 * (i - 1), 0.012 + 0.004 * abs(i - 1), 0.142 + 0.010 * (i - 1)), CREAM, rot=(0.5 * (i - 1), 0, 0))
    g.box((0.018, 0.008, 0.150), (0.014, -0.004, 0.095), PAPER, rot=(0, 0.16, 0), bevel=0.003)
    s.box((0.06, 0.04, 0.018), (-0.19, -0.13, 0.168), CREAM, bevel=0.008)


def wc(k):
    g = ENAMEL
    k.lathe([(0, 0), (0.62, 0), (0.64, 0.02), (0.52, 0.07), (0.50, 0.16), (0.66, 0.26), (0.94, 0.35), (1.0, 0.385), (0.96, 0.395), (0, 0.39)], g, (0, 0.055, 0), 28, oval=(0.185, 0.245), square=2.3, vary=0)
    k.box((0.20, 0.22, 0.17), (0, -0.215, 0.27), g, bevel=0.03, vary=0)
    seat = [(math.cos(a) * 0.150, math.sin(a) * 0.205 + 0.055, 0.404) for a in np.linspace(0, TAU, 28, endpoint=False)]
    k.sweep(seat, [(-0.036, -0.008), (0.034, -0.008), (0.040, 0.002), (0.026, 0.013), (-0.026, 0.013), (-0.040, 0.0)], DARK, closed=True)
    k.sheet(lambda u, v: ((u * 2 - 1) * 0.170 * (1 - 0.25 * v**3), -0.170 - 0.060 * v, 0.425 + v * 0.40), 8, 8, 0.018, DARK)


def mattress(k, wide, long, low, high, y=0.0, style=LINEN):
    k.puff((wide, long, high - low), (0, y, low), style, n=(10, 12), soft=9, flat=0.4, crumple=0.02)


def pillow(k, at, size=(0.60, 0.40, 0.15), rot=(0.25, 0, 0), dent=True, style=LINEN):
    k.puff(size, at, style, rot, (10, 8), 2.6, ((0.03, 0.0, 0.12, 0.055),) if dent else (), crumple=0.10, flat=0.42)


def mara_bed(k):
    s, h = k.soft, k.part("head")
    boards(h, 1.36, 0.80, 0.030, (0, -0.985, 0.66), DARK, 7)
    for sg in (-1, 1):
        h.box((0.062, 0.062, 1.10), (sg * 0.672, -0.985, 0.55), DARK, bevel=0.010)
        k.box((0.062, 0.062, 0.55), (sg * 0.672, 0.985, 0.275), DARK, bevel=0.010)
        k.box((0.028, 1.94, 0.150), (sg * 0.665, 0, 0.285), DARK)
    h.strap([(-0.70, -0.985, 1.085), (0, -0.985, 1.105), (0.70, -0.985, 1.085)], 0.075, 0.035, DARK)
    boards(k, 1.30, 0.26, 0.026, (0, 0.985, 0.38), DARK, 7)
    k.box((1.36, 0.050, 0.035), (0, 0.985, 0.525), DARK, bevel=0.010)
    mattress(k, 1.31, 1.90, 0.32, 0.535, 0.0)
    pillow(s, (-0.33, -0.74, 0.545), rot=(0.30, 0, 0.05))
    pillow(s, (0.33, -0.76, 0.545), rot=(0.42, 0, -0.07), dent=False)
    # Pushed down to one side, as by somebody getting up in a hurry.
    away = lambda x, y: 0.055 * math.exp(-((y + 0.36) / 0.13) ** 2) * (0.5 + 0.5 * math.sin(x * 14)) + 0.018
    blanket(s, 1.385, 0, 0.535, 0.27, CREAM, -0.42, 0.945, 26, 24, 0.010, lambda p: 0.55 if 0.70 < p[1] < 0.735 or 0.80 < p[1] < 0.88 or 0.93 < p[1] else 0.95, slope=away)
    def throw(u, v):  # knitted amber, dragged half off
        x0, y0 = -0.30 + u * 1.16, 0.18 + v * 0.62 + 0.16 * (1 - u) * math.sin(v * 3)
        over = max(0, x0 - 0.680)
        z = 0.590 + 0.016 * math.sin(u * 11 + v * 5) + 0.030 * math.exp(-(u / 0.09) ** 2) * (1 + math.sin(v * 17)) - over * 1.0
        return min(x0, 0.680) + min(over, 0.05) * 0.8 + 0.016 * math.sin(v * 15) * min(1, over * 9), y0, z - (0.02 if over else 0)
    s.sheet(throw, 26, 22, 0.018, AMBER, lambda p: 0.72 + 0.42 * (0.5 + 0.5 * math.sin(p[1] * 105)), one=True)


def mara_nightstand(k):
    for sg in (-1, 1):
        boards(k, 0.40, 0.50, 0.016, (sg * 0.192, 0, 0.25), DOCK, 3, rot=(0, 0, PI / 2))
    boards(k, 0.40, 0.50, 0.012, (0, -0.196, 0.25), DOCK, 3)
    for z in (0.012, 0.262, 0.488):
        boards(k, 0.392, 0.40, 0.020, (0, 0.002, z), DOCK, 3, rot=(PI / 2, 0, 0), upright=False)
    k.soft.box((0.22, 0.15, 0.030), (-0.03, 0.05, 0.289), PLUM, rot=(0, 0, 0.12))
    k.soft.box((0.20, 0.14, 0.024), (-0.02, 0.05, 0.317), DEEP, rot=(0, 0, -0.10))
    k.soft.lathe([(0, 0), (0.045, 0), (0.045, 0.05), (0.047, 0.051), (0.047, 0.066), (0, 0.068)], BRASS, (0.12, 0.05, 0.272), 16)


def mara_wardrobe(k):
    k.box((1.16, 0.50, 0.08), (0, 0, 0.04), DARK)
    for sg in (-1, 1):
        k.box((0.030, 0.50, 1.80), (sg * 0.570, 0, 0.97), DARK)
    boards(k, 1.12, 1.78, 0.014, (0, -0.240, 0.97), DARK, 6)
    k.box((1.12, 0.48, 0.025), (0, 0, 1.855), DARK)
    k.box((1.12, 0.48, 0.025), (0, 0, 0.10), DARK)
    k.box((0.055, 0.024, 1.76), (0, 0.232, 0.97), DARK)
    k.sweep([(-0.585, 0.255, 1.885), (0.585, 0.255, 1.885)], [(-0.030, -0.03), (0.0, -0.03), (0.022, 0.012), (0.022, 0.03), (-0.03, 0.03)], DARK)
    k.box((1.17, 0.50, 0.030), (0, 0.0, 1.893), DARK)
    k.box((1.10, 0.035, 0.055), (0, 0.235, 0.105), DARK)
    door(k, 0.525, 1.690, (-0.292, 0.246, 0.985), DARK, 4, -1)
    door(k, 0.525, 1.690, (0.292, 0.246, 0.985), DARK, 4, 1, swing=0.09)
    s = k.soft
    s.sheet(lambda u, v: (0.030 + 0.012 * math.sin(v * 9), 0.235 + u * 0.075, 0.42 + v * 0.20 + 0.01 * math.sin(u * 8)), 5, 8, 0.007, CREAM)
    s.lathe([(0, 0), (0.165, 0), (0.168, 0.02), (0.166, 0.125), (0.174, 0.126), (0.174, 0.165), (0.166, 0.172), (0, 0.174)], PAPER, (-0.24, -0.02, 1.908), 24, oval=(1, 0.88), color=lambda p: 0.7 if 2.030 < p[2] < 2.05 else 1)
    folded(s, (0.42, 0.32, 0.12), (0.27, -0.04, 1.908), TEAL, 2)


def chest(k, wide, deep, tall, style, open_=(0, 0, 0), knobs=2):
    for sg in (-1, 1):
        k.box((0.026, deep - 0.03, tall - 0.03), (sg * (wide / 2 - 0.025), -0.005, tall / 2 - 0.012), style)
        for y in (-1, 1):
            leg(k, sg * (wide / 2 - 0.035), y * (deep / 2 - 0.045), 0.10, 0.046, style)
    k.box((wide, deep, 0.026), (0, 0, tall - 0.013), style, bevel=0.009)
    k.box((wide - 0.06, 0.014, tall - 0.12), (0, -deep / 2 + 0.02, tall / 2 + 0.03), style)
    front, base = deep / 2 - 0.030, 0.095
    each = (tall - 0.035 - base) / 3
    for i in range(3):
        z = base + each * (i + 0.5)
        k.box((wide - 0.06, 0.020, 0.018), (0, front - 0.008, z - each / 2 + 0.002), dye(style, 0.85))
        drawer(k, wide - 0.075, each - 0.024, (0, front, z + 0.004), style, knobs, open_[i])
    k.box((wide - 0.06, deep - 0.05, 0.012), (0, 0, base), style)
    k.box((wide - 0.08, 0.012, tall - 0.16), (0, front - 0.05, tall / 2 + 0.01), dye(style, 0.25))


def mara_drawers(k):
    chest(k, 0.95, 0.45, 0.82, SEA, (0.022, 0, 0))
    s = k.soft
    s.lathe([(0, 0), (0.075, 0), (0.080, 0.012), (0.150, 0.075), (0.172, 0.105), (0.166, 0.107), (0.140, 0.078), (0, 0.028)], ENAMEL, (-0.18, 0.0, 0.822), 26)
    f = s.under((-0.17, 0.0, 0.850), (0, 0, 2.5))
    f.lathe([(0, 0), (0.055, 0), (0.082, 0.05), (0.084, 0.09), (0.058, 0.155), (0.048, 0.19), (0.062, 0.235), (0.056, 0.235), (0.042, 0.19), (0, 0.17)], ENAMEL, sides=20)
    f.tube([(-0.055, 0, 0.215), (-0.105, 0, 0.215), (-0.118, 0, 0.155), (-0.080, 0, 0.090)], 0.009, ENAMEL, 7)
    f.sheet(lambda u, v: (0.050 + 0.040 * v, (u - 0.5) * 0.060 * (1 - 0.6 * v), 0.205 + 0.034 * v + 0.10 * (u - 0.5) ** 2), 4, 3, 0.006, ENAMEL)
    folded(s, (0.24, 0.16, 0.05), (0.26, 0.02, 0.820), LINEN, 2, (0, 0, 0.1))


def mara_window_chair(k):
    w = 0.29
    k.lathe([(0, 0.385), (0.90, 0.388), (1.0, 0.402), (0.98, 0.420), (0, 0.412)], DOCK, (0, 0.01, 0), 24, oval=(0.265, 0.255), square=2.5)
    for sx in (-1, 1):
        for sy in (-1, 1):
            k.tube([(sx * 0.225, 0.01 + sy * 0.225, 0), (sx * 0.200, 0.01 + sy * 0.195, 0.16), (sx * 0.165, 0.01 + sy * 0.155, 0.395)], [0.011, 0.019, 0.013], DOCK, 8)
        k.tube([(sx * 0.202, -0.185, 0.17), (sx * 0.202, 0.205, 0.17)], [0.009, 0.009], DOCK, 6)
    k.tube([(-0.2, 0.01, 0.17), (0, 0.01, 0.17), (0.2, 0.01, 0.17)], [0.008, 0.013, 0.008], DOCK, 6)
    hoop = [(math.cos(t) * 0.255, -0.185 - 0.085 * math.sin(t), 0.415 + 0.365 * math.sin(t) ** 0.8) for t in np.linspace(0.0, PI, 21)]
    k.tube(hoop, 0.013, DOCK, 8)
    for i in range(7):
        x = (i - 3) * 0.062
        t = math.acos(max(-1, min(1, x * 1.12 / 0.255)))
        k.tube([(x * 0.82, -0.190, 0.41), (x * 1.0, -0.228, 0.60), (x * 1.12, -0.185 - 0.085 * math.sin(t), 0.415 + 0.365 * math.sin(t) ** 0.8)], [0.006, 0.009, 0.005], DOCK, 6)
    k.soft.lathe([(0, 0.412), (0.90, 0.412), (1.0, 0.424), (0.90, 0.438), (0.45, 0.442), (0, 0.436)], TEAL, (0, 0.015, 0), 24, oval=(0.215, 0.205), square=2.5, color=lambda p: 0.75 + 0.45 * (int(math.hypot(p[0], p[1]) * 60) % 2))


def visitor_bed(k):
    s, h = k.soft, k.part("head")
    w = 0.575
    def end(q, y, tall, n):
        """Bent iron tube with thin uprights and nothing on top."""
        c = 0.11
        q.tube([(-w, y, 0), (-w, y, tall - c), (-w + c * 0.3, y, tall - c * 0.3), (-w + c, y, tall), (0, y, tall + 0.005), (w - c, y, tall), (w - c * 0.3, y, tall - c * 0.3), (w, y, tall - c), (w, y, 0)], 0.0165, BONE, 10)
        q.tube([(-w, y, 0.36), (w, y, 0.36)], 0.011, BONE, 8)
        q.tube([(-w, y, tall - 0.17), (w, y, tall - 0.17)], 0.010, BONE, 8)
        for i in range(n):
            x = (i - (n - 1) / 2) * 2 * w / (n + 1)
            q.tube([(x, y, 0.36), (x, y, tall - 0.003)], 0.007, BONE, 6)
            q.lathe([(0, -0.014), (0.012, -0.008), (0.012, 0.008), (0, 0.014)], BONE, (x, y, tall - 0.17), 8)
    end(h, -1.005, 1.05, 7)
    end(s, 1.005, 0.80, 5)
    for sg in (-1, 1):
        k.box((0.012, 1.98, 0.045), (sg * w, 0, 0.32), BONE)
        s.lathe([(0, 0), (0.020, 0), (0.022, 0.012), (0, 0.030)], IRON, (sg * w, 1.005, 0), 10)
    mattress(k, 1.13, 1.94, 0.335, 0.540, 0.0)
    pillow(s, (0, -0.76, 0.548), (0.72, 0.44, 0.16), (0.22, 0, 0), dent=False)
    blanket(s, 1.13, 0, 0.538, 0.02, LINEN, -0.60, 0.90, 18, 10, 0.004)
    # The quilt: every patch its own piece, and one of them amber.
    cols = [TEAL, CREAM, cloth("#7E8684"), PLUM, dye(TEAL, 1.7), dye(CREAM, 0.72), cloth("#A79C8A"), dye(PLUM, 1.5)]
    hang, side, r = 0.200, 0.585, 0.05
    nx, ny, y0, y1 = 8, 9, -0.44, 0.955
    def over(sx, y):
        a, sg = abs(sx), math.copysign(1, sx)
        z = 0.566 + 0.006 * math.sin(sx * 9 + y * 5)
        # The corner on the window side of the pillow is turned down.
        if a <= side - r:
            return sx, y, z
        t = min((a - side + r) / (r * 1.57), 1) * PI / 2
        down = max(0, a - side - r * 0.57)
        return sg * (side - r + r * math.sin(t) + 0.012 * min(1, down * 9) * (1 + math.sin(y * 15))), y, z - r + r * math.cos(t) - down
    total = side + hang
    for i in range(nx):
        for j in range(ny):
            if i == nx - 1 and j == 0 or i == 0 and j == 0:
                pass
            c = AMBER if (i, j) == (5, 6) else dye(cols[(i * 3 + j * 5 + (i * j) % 3) % 8], k.r.uniform(0.85, 1.12))
            u0, u1 = -total + 2 * total * i / nx, -total + 2 * total * (i + 1) / nx
            v0, v1 = y0 + (y1 - y0) * j / ny, y0 + (y1 - y0) * (j + 1) / ny
            n = 3
            pts = []
            for a in range(n + 1):
                for b in range(n + 1):
                    p = Vector(over(u0 + (u1 - u0) * a / n, v0 + (v1 - v0) * b / n))
                    q = Vector(over((u0 + (u1 - u0) * a / n) * 0.96, v0 + (v1 - v0) * b / n)) - Vector((0, 0, 0.05))
                    out = (p - q).normalized()
                    pts.append(p + out * (0.011 if 0 < a < n and 0 < b < n else 0.0))
            low = [p - Vector((0, 0, 0.006)) if abs(p.x) < side - r else Vector((p.x - math.copysign(0.007, p.x), p.y, p.z)) for p in pts]
            m = n + 1
            faces = []
            for a in range(n):
                for b in range(n):
                    q = [a * m + b, (a + 1) * m + b, (a + 1) * m + b + 1, a * m + b + 1]
                    faces.append(q)
            edge = [a * m for a in range(n)] + [n * m + b for b in range(n)] + [a * m + n for a in range(n, 0, -1)] + [b for b in range(n, 0, -1)]
            rim = {e: len(pts) + g for g, e in enumerate(edge)}
            for a, b in zip(edge, edge[1:] + edge[:1]):
                faces.append([b, a, rim[a], rim[b]])
            s.add(pts + [low[e] for e in edge], faces, c, vary=0.04)
    # Turned back at the head: linen, the full width, deeper at one side.
    s.sheet(lambda u, v: (over((u * 2 - 1) * (side + 0.12), 0)[0], -0.60 + v * (0.20 + 0.14 * max(0, -(u * 2 - 1))), over((u * 2 - 1) * (side + 0.12), 0)[2] + 0.018 + 0.010 * math.sin(v * PI)), 18, 5, 0.012, dye(LINEN, 1.08))


def visitor_nightstand(k):
    k.box((0.38, 0.40, 0.024), (0, 0, 0.548), SEA, bevel=0.008)
    for x in (-0.155, 0.155):
        for y in (-0.165, 0.165):
            leg(k, x, y, 0.54, 0.036, SEA)
        k.box((0.014, 0.30, 0.10), (x, 0, 0.485), SEA)
    k.box((0.30, 0.014, 0.10), (0, -0.165, 0.485), SEA)
    drawer(k, 0.285, 0.085, (0, 0.160, 0.485), SEA, 1)
    k.box((0.31, 0.33, 0.016), (0, 0, 0.18), SEA)


def visitor_desk(k):
    s = k.soft
    boards(k, 0.88, 0.46, 0.026, (0, 0, 0.737), DOCK, 3, rot=(PI / 2, 0, 0), upright=False)
    for x in (-0.38, 0.38):
        for y in (-0.18, 0.18):
            leg(k, x, y, 0.725, 0.046, DOCK, 0.62)
    for sg in (-1, 1):
        k.box((0.74, 0.018, 0.075), (0, sg * 0.185, 0.686), DOCK)
        k.box((0.018, 0.34, 0.075), (sg * 0.385, 0, 0.686), DOCK)
    for i in range(3):
        s.slab((0.21, 0.297, 0.0014), (-0.06 + 0.003 * i, 0.02, 0.7515 + i * 0.0016), dye(PAPER, 1.25), rot=(0, 0, 0.05 + 0.05 * i))
    s.tube([(0.10, -0.07, 0.754), (0.125, 0.085, 0.754), (0.127, 0.097, 0.754)], [0.0035, 0.0035, 0.0008], AMBER if False else DEEP, 6)


def visitor_chair(k):
    chair(k, SEA, 0.42, 0.42, 0.86, rush=True)


def visitor_drawers(k):
    chest(k, 0.90, 0.44, 0.84, BONE, (0, 0, 0.12))
    folded(k.soft, (0.34, 0.085, 0.030), (0.17, 0.255, 0.700), LINEN, 1)


# loose things: k alone, its origin in the middle of its foot.

def stool(k):
    k.lathe([(0, 0.310), (0.94, 0.312), (1.0, 0.326), (0.99, 0.346), (0.93, 0.356), (0, 0.352)], DOCK, sides=22, oval=(0.188, 0.165), square=2.3)
    k.box((0.090, 0.024, 0.004), (0, 0, 0.3545), CHAR, bevel=0.001)
    for t in (PI / 2, PI / 2 + TAU / 3, PI / 2 - TAU / 3):
        c, q = math.cos(t), math.sin(t)
        k.tube([(c * 0.165, q * 0.150, 0), (c * 0.145, q * 0.132, 0.13), (c * 0.105, q * 0.095, 0.32)], [0.013, 0.019, 0.015], DOCK, 8)


def kettle(k):
    black = lambda p: 1.0 if p[2] > 0.085 else 0.16 + 0.55 * max(0, p[2] - 0.05) / 0.035
    k.lathe([(0, 0), (0.088, 0), (0.097, 0.010), (0.102, 0.045), (0.102, 0.060), (0.098, 0.088), (0.082, 0.122), (0.052, 0.142), (0.046, 0.148), (0.048, 0.152), (0, 0.153)], COPPER, sides=24, color=black)
    k.lathe([(0, 0.150), (0.043, 0.151), (0.040, 0.160), (0.012, 0.168), (0.008, 0.176), (0.014, 0.186), (0, 0.194)], COPPER, sides=16)
    k.tube([(0.078, 0, 0.050), (0.112, 0, 0.066), (0.132, 0, 0.100), (0.146, 0, 0.138), (0.160, 0, 0.144)], [0.026, 0.021, 0.015, 0.011, 0.010], COPPER, 10, color=black)
    k.tube([(math.cos(t) * 0.076, 0, 0.128 + math.sin(t) * 0.105) for t in np.linspace(0.02, PI - 0.02, 15)], 0.0055, COPPER, 7)
    k.tube([(math.cos(t) * 0.076, 0, 0.128 + math.sin(t) * 0.105) for t in np.linspace(1.05, 2.1, 7)], 0.0105, DARK, 8)


# -------------------------------------------------------------- lamps, finds

def table_chain(k):
    """From the ceiling to the lantern over the kitchen table, in the great room's frame."""
    top, low = 2.60, 1.955
    k.lathe([(0, 0), (0.030, 0), (0.028, -0.010), (0.010, -0.016), (0, -0.016)], IRON, (0, 0, top), 12)
    n = 15
    step = (top - 0.012 - low) / n
    for i in range(n):
        turn = Matrix.Rotation(PI / 2 * (i % 2), 4, "Z") @ Matrix.Rotation(PI / 2, 4, "X")
        k.tube([turn @ Vector((math.cos(a) * 0.010, math.sin(a) * step * 0.62, 0)) + Vector((0, 0, low + step * (i + 0.5))) for a in np.linspace(0, TAU, 8, endpoint=False)], 0.0026, IRON, 5, closed=True)


# -------------------------------------------------------------------- pass 2

def bracket(k, x, y0, z, out, style=IRON):
    """A forged shelf bracket, the wall at y0, holding something at z."""
    k.tube([(x, y0 + 0.006, z - out * 0.85), (x, y0 + 0.006, z - 0.006), (x, y0 + out, z - 0.006)], 0.0055, style, 6)
    k.tube(arc((x, y0 + 0.008, z - out * 0.75), (x, y0 + out * 0.85, z - 0.010), 0.012, 6, (0, 1, -1)), 0.0045, style, 5)


def keepsake_shelf(k):
    s = k.soft
    s.box((0.95, 0.18, 0.030), (0, 0, 0.015), DARK, bevel=0.006)
    for x in (-0.34, 0.34):
        bracket(s, x, -0.09, 0, 0.14)


def keepsake_bottles(k):
    """At the south end only: the rest of the shelf is for stories to come."""
    s = k.soft
    s.lathe([(0, 0), (0.036, 0), (0.040, 0.008), (0.040, 0.120), (0.034, 0.142), (0.015, 0.160), (0.013, 0.205), (0.018, 0.207), (0.018, 0.218), (0, 0.218)], GLASS, (0.005, 0.055, 0), 18)
    s.lathe([(0, 0), (0.031, 0), (0.033, 0.005), (0.033, 0.098), (0.013, 0.108), (0.012, 0.136), (0.016, 0.138), (0.016, 0.150), (0, 0.150)], blend(GLASS, glaze("#5B7E92"), 0.7), (0.0, -0.055, 0), 16, square=5)


def bookcase(k):
    s, r = k.soft, k.r
    for x in (-0.535, 0.535):
        k.box((0.028, 0.29, 1.68), (x, 0, 0.84), SEA)
    k.box((1.10, 0.30, 0.030), (0, 0, 1.685), SEA, bevel=0.009)
    boards(k, 1.06, 1.60, 0.012, (0, -0.138, 0.86), dye(SEA, 0.8), 8)
    levels = (0.080, 0.400, 0.735, 1.050, 1.350)
    for i, z in enumerate(levels):
        k.box((1.045, 0.262, 0.022), (0, 0.004, z), SEA)
    k.box((1.045, 0.020, 0.07), (0, 0.115, 0.035), dye(SEA, 0.7))
    books(s, 0.44, (-0.51, 0.105, 1.361)); books(s, 0.26, (0.13, 0.100, 1.361), 0.19)
    books(s, 0.62, (-0.10, 0.105, 1.061), 0.225)
    books(s, 0.30, (-0.51, 0.100, 0.746), 0.23); books(s, 0.24, (0.27, 0.105, 0.746), 0.20)
    for i in range(3):  # a flat pile, and a stone to hold it
        s.box((0.21 - i * 0.02, 0.15, 0.028), (-0.33, 0.02, 1.076 + i * 0.030), paint(("#6B5A3A", "#40585C", "#5B4A3C")[i]), rot=(0, 0, r.uniform(-0.15, 0.15)), bevel=0.003)
    s.puff((0.10, 0.075, 0.042), (-0.33, 0.02, 1.150), STONE, soft=2.2, n=(6, 6), flat=0.5)
    for x, y, z, q, c in ((-0.42, 0.02, 0.411, 0.062, CREAM), (-0.28, 0.03, 0.411, 0.068, TEAL), (-0.14, 0.02, 0.411, 0.058, PLUM), (-0.35, 0.02, 0.515, 0.060, cloth("#7E8684")), (0.02, 0.03, 0.411, 0.064, CREAM), (-0.44, 0.02, 0.091, 0.066, cloth("#7E8684")), (-0.29, 0.03, 0.091, 0.060, TEAL)):
        yarn(s, (x, y, z + q), q, c)
    folded(s, (0.36, 0.22, 0.15), (0.29, 0.0, 0.411), CREAM, 3)
    folded(s, (0.42, 0.23, 0.18), (0.18, 0.0, 0.091), TEAL, 3)
    # Knitting laid over the edge of the wool shelf, its needles still in.
    s.sheet(lambda u, v: (0.16 + u * 0.17, 0.10 + 0.045 * math.sin(min(v * 2, 1) * PI / 2), 0.575 - 0.24 * max(0, v - 0.3) + 0.005 * math.sin(u * 13)), 6, 8, 0.008, TEAL, lambda p: 0.8 + 0.4 * (int(p[2] * 160) % 2))
    for a in (-0.06, 0.05):
        s.tube([(0.10, 0.09 + a * 0.3, 0.578), (0.38, 0.11 + a, 0.590)], 0.0030, BONE, 5)


def yarn(k, at, q, style):
    """A ball of wool: a core with a few turns wound proud of it."""
    f = k.under(at, (k.r.random() * 3, k.r.random() * 3, 0))
    f.lathe([(q * math.sin(a), -q * math.cos(a)) for a in np.linspace(0, PI, 7)], style, sides=10, color=lambda p: 0.88)
    for i in range(3):
        m = Matrix.Rotation(i * 1.1, 4, "X") @ Matrix.Rotation(i * 0.5, 4, "Y")
        f.tube(ring(q * 1.0, 11, turn=m), q * 0.085, style, 4, closed=True, vary=0.12)


def side_table(k):
    k.lathe([(0, 0.530), (0.200, 0.530), (0.218, 0.538), (0.220, 0.552), (0.214, 0.560), (0, 0.560)], DARK, sides=26)
    k.lathe([(0, 0.13), (0.030, 0.13), (0.034, 0.17), (0.022, 0.20), (0.030, 0.28), (0.034, 0.36), (0.020, 0.43), (0.026, 0.49), (0.050, 0.532), (0, 0.532)], DARK, sides=14)
    for i in range(3):
        t = PI / 2 + i * TAU / 3
        c, q = math.cos(t), math.sin(t)
        k.tube([(c * 0.02, q * 0.02, 0.20), (c * 0.075, q * 0.075, 0.185), (c * 0.13, q * 0.13, 0.100), (c * 0.185, q * 0.185, 0.026), (c * 0.215, q * 0.215, 0.016)], [0.022, 0.020, 0.016, 0.015, 0.018], DARK, 8)
    for x, y in ((0.07, 0.10), (-0.10, 0.02)):  # rings left by a mug
        k.soft.sweep(ring(0.038, 20, (x, y, 0.5604)), [(-0.0022, -0.0004), (0.0022, -0.0004), (0.0022, 0.0006), (-0.0022, 0.0006)], paint("#2B1E16"), closed=True)


def coat_pegs(k):
    s = k.soft
    s.box((1.10, 0.020, 0.10), (0, -0.058, 0.75), DOCK, bevel=0.007)
    for i in range(5):
        peg(s, ((i - 2) * 0.23, -0.050, 0.75), out=0.085)
    # The oilskin: hangs by its loop, so it is narrow at the top and folds down.
    def coat(u, v):
        t = u * TAU
        wide = 0.062 + 0.128 * min(1, v * 4.0) ** 0.6 + 0.050 * v
        deep = 0.030 + 0.030 * min(1, v * 4) + 0.018 * v
        fold = 1 + 0.12 * v * math.sin(t * 7 + 1.0) + 0.07 * v * math.sin(t * 11)
        y = math.sin(t) * deep * fold
        return -0.46 + math.cos(t) * wide * fold, max(-0.050, y + 0.014), 0.775 - v * 0.815 + 0.018 * math.sin(t * 3) * v
    s.sheet(coat, 34, 11, 0.007, AMBER, lambda p: (0.78 + 0.22 * min(1, max(0, p[1] + 0.03) / 0.06)) * (1.12 if p[2] > 0.70 else 1) * (0.7 if p[2] < 0.0 else 1))
    for sg in (-1, 1):  # sleeves, with a turned cuff
        s.tube([(-0.46 + sg * 0.060, 0.008, 0.738), (-0.46 + sg * 0.120, 0.014, 0.706), (-0.46 + sg * 0.182, 0.026, 0.625), (-0.46 + sg * 0.222, 0.045, 0.46), (-0.46 + sg * 0.226, 0.062, 0.30), (-0.46 + sg * 0.205, 0.070, 0.150)], [0.020, 0.040, 0.052, 0.051, 0.046, 0.047], AMBER, 9, color=lambda p: 1.0 if p[2] > 0.19 else 0.72)
        s.sheet(lambda u, v: (-0.46 + sg * (0.006 + v * 0.062), 0.060 - 0.030 * v + 0.006 * u, 0.775 - 0.062 * u - 0.030 * v * u + 0.012 * v), 2, 3, 0.008, dye(AMBER, 0.75))
    for z in (0.64, 0.50, 0.36, 0.22):
        y = 0.066 + 0.030 * min(1, (0.70 - z) / 0.45)
        s.lathe([(0, 0), (0.010, 0.001), (0.009, 0.006), (0, 0.006)], INK, (-0.449, y, z), 8, (-PI / 2, 0, 0))
    def scarf(u, v):
        a = v * 2 - 1.1
        x = 0.0 + (u - 0.5) * (0.10 + 0.05 * abs(a))
        return x + 0.02 * a, 0.012 + 0.018 * math.copysign(1, a) + 0.004 * math.sin(u * 12), 0.770 - abs(a) * 0.46 + (0 if abs(a) > 0.05 else 0.008)
    s.sheet(scarf, 6, 26, 0.012, CREAM, lambda p: 0.60 if 0.36 < p[2] < 0.385 or 0.41 < p[2] < 0.425 else 0.86 + 0.18 * (int(p[2] * 90) % 2))


def library_case(k):
    s = k.soft
    for x in (-0.29, 0.29):
        for y in (-0.11, 0.11):
            leg(k, x, y, 0.28, 0.044, DARK, 0.8)
    k.box((0.66, 0.27, 0.030), (0, 0, 0.285), DARK)
    for sg in (-1, 1):
        k.box((0.022, 0.255, 0.75), (sg * 0.334, -0.018, 0.675), DARK)
        s.tube([(sg * 0.348, -0.07, 0.86), (sg * 0.366, -0.065, 0.80), (sg * 0.368, -0.01, 0.775), (sg * 0.366, 0.045, 0.80), (sg * 0.348, 0.05, 0.86)], 0.009, STRAW, 7)
        for z in (0.33, 1.02):
            for y in (-0.135, 0.10):
                s.box((0.030, 0.030, 0.030), (sg * 0.336, y, z), BRASS, bevel=0.004)
    for z in (0.311, 0.68, 1.039):
        k.box((0.65, 0.255, 0.022), (0, -0.018, z), DARK)
    boards(k, 0.65, 0.72, 0.012, (0, -0.138, 0.675), DARK, 4)
    books(s, 0.40, (-0.31, 0.075, 0.691), 0.24, 0.16); books(s, 0.50, (-0.31, 0.075, 0.322), 0.25, 0.16)
    door(k, 0.325, 0.715, (0.165, 0.110, 0.675), DARK, 2, 1)
    door(k, 0.325, 0.715, (-0.165, 0.110, 0.675), DARK, 2, -1, swing=0.35)
    s.box((0.10, 0.004, 0.055), (0.165, 0.132, 0.86), PAPER, bevel=0.002)


def wall_clock(k):
    s = k.soft
    s.lathe([(0, -0.055), (0.150, -0.055), (0.150, 0.010), (0.128, 0.026), (0.115, 0.020), (0, 0.020)], DARK, (0, 0, 0.470), 8, (-PI / 2, 0, 0), sag=0)
    s.lathe([(0, 0.018), (0.112, 0.018), (0.112, 0.023), (0, 0.023)], BONE, (0, 0, 0.470), 28, (-PI / 2, 0, 0))
    s.tube(ring(0.114, 28, (0, 0.025, 0.470), turn=Matrix.Rotation(PI / 2, 4, "X")), 0.005, BRASS, 6, closed=True)
    for i in range(12):
        t = i * TAU / 12
        s.slab((0.004, 0.002, 0.017), (math.sin(t) * 0.094, 0.0238, 0.470 + math.cos(t) * 0.094), INK, rot=(0, t, 0))
    # Ten past seven. Seen from the front, +x is on the left.
    for t, long, w in ((TAU * (7 + 1 / 6) / 12, 0.058, 0.0075), (TAU * 10 / 60, 0.086, 0.005)):
        s.slab((w, 0.002, long), (-math.sin(t) * long * 0.42, 0.0262, 0.470 + math.cos(t) * long * 0.42), INK, rot=(0, -t, 0))
    s.lathe([(0, 0), (0.006, 0), (0.005, 0.004), (0, 0.005)], BRASS, (0, 0.026, 0.470), 8, (-PI / 2, 0, 0))
    s.box((0.185, 0.080, 0.30), (0, -0.018, 0.190), DARK, bevel=0.007)
    s.box((0.125, 0.004, 0.215), (0, 0.0235, 0.190), CHAR if False else INK, bevel=0.001)
    s.tube([(0, 0.028, 0.310), (0.010, 0.028, 0.150)], 0.002, BRASS, 5)
    s.lathe([(0, -0.003), (0.030, -0.002), (0.030, 0.002), (0, 0.004)], BRASS, (0.011, 0.029, 0.138), 16, (-PI / 2, 0, 0))
    s.box((0.215, 0.092, 0.024), (0, -0.014, 0.036), DARK, bevel=0.006)


def reflector(k):
    """A lamp's old reflector. The dent is where somebody dropped it."""
    s = k.soft
    r = 0.270
    n = 10
    dish = [(r * t, 0.095 * t * t) for t in np.linspace(0, 1, n)]
    back = [(q * 1.0, z - 0.004) for q, z in reversed(dish)]
    dull = lambda p: (0.60 + 0.42 * (0.5 + 0.5 * math.sin(math.atan2(p[2] - 0.28, p[0]) * 3 + math.hypot(p[0], p[2] - 0.28) * 14))) * (0.62 if math.hypot(p[0], p[2] - 0.28) > 0.255 else 1)
    f = s.under((0, -0.010, 0.280), (-PI / 2 + 0.06, 0, 0))
    f.lathe(dish + [(r + 0.007, 0.097), (r + 0.007, 0.091)] + back[:-1] + [(0, -0.004)], BRASS, sides=40, color=lambda p: 0.72 + 0.40 * (0.5 + 0.5 * math.sin(math.atan2(p[1], p[0]) * 3 + math.hypot(p[0], p[1]) * 16)) - (0.30 if math.hypot(p[0], p[1]) > 0.262 else 0))
    f.lathe([(0, 0.001), (0.030, 0.002), (0.030, 0.010), (0.024, 0.010), (0.022, 0.003), (0, 0.003)], dye(BRASS, 0.55), sides=14)
    f.lathe([(0, 0.0035), (0.020, 0.0035), (0.020, 0.0045), (0, 0.0045)], INK, sides=12)
    s.tube([(0, -0.052, 0.575), (0, -0.004, 0.565)], 0.006, IRON, 6)


def fire_irons(k):
    k.lathe([(0, 0), (0.075, 0), (0.078, 0.010), (0.040, 0.022), (0.012, 0.032), (0, 0.032)], IRON, sides=16)
    k.tube([(0, 0, 0.03), (0, 0, 0.60)], 0.008, IRON, 8)
    k.tube(ring(0.020, 10, (0, 0, 0.622), turn=Matrix.Rotation(PI / 2, 4, "X")), 0.006, IRON, 6, closed=True)
    k.tube([(-0.062, 0.012, 0.535), (0, 0, 0.54), (0.062, 0.012, 0.535)], 0.006, IRON, 6)
    for sg in (-1, 1):
        x = sg * 0.058
        k.tube([(x, 0.018, 0.09), (x, 0.018, 0.50), (x, 0.016, 0.56)], [0.0055, 0.006, 0.009], IRON, 6)
        k.lathe([(0, -0.012), (0.012, -0.004), (0.010, 0.012), (0, 0.016)], BRASS, (x, 0.016, 0.572), 8)
    k.sheet(lambda u, v: (0.058 + (u - 0.5) * 0.074, 0.022 + 0.018 * (2 * u - 1) ** 2, 0.045 + v * 0.10), 6, 3, 0.004, IRON)
    k.tube([(-0.058, 0.018, 0.09), (-0.058, 0.018, 0.06), (-0.040, 0.020, 0.050)], 0.0055, IRON, 6)


def wool_basket(k):
    for i in range(8):
        t = i / 7
        a, b = 0.125 + 0.050 * math.sin(t * 1.9), 0.105 + 0.040 * math.sin(t * 1.9)
        k.tube([(math.cos(q) * a, math.sin(q) * b, 0.014 + i * 0.024 + 0.004 * math.sin(q * 9 + i * PI)) for q in np.linspace(0, TAU, 18, endpoint=False)], 0.0145, STRAW, 5, closed=True, vary=0.14)
    k.lathe([(0, 0.004), (0.115, 0.004), (0.115, 0.014), (0, 0.014)], STRAW, sides=16, oval=(1, 0.84))
    s = k.soft
    yarn(s, (-0.06, 0.02, 0.165), 0.066, CREAM); yarn(s, (0.065, -0.03, 0.160), 0.060, cloth("#7E8684")); yarn(s, (0.02, 0.07, 0.175), 0.050, TEAL)
    s.sheet(lambda u, v: (-0.02 + u * 0.13, -0.05 - v * 0.115, 0.235 - 0.16 * max(0, v - 0.55) + 0.008 * math.sin(u * 9 + v * 4)), 6, 9, 0.009, TEAL, lambda p: 0.8 + 0.4 * (int(p[1] * 170 + 200) % 2))
    for d in (0, 1):
        s.tube([(-0.10, -0.02 - d * 0.03, 0.222 + d * 0.02), (0.16, -0.055 + d * 0.05, 0.262)], 0.0028, BONE, 5)


def desk_things(k):
    """In a frame that faces north; the chair is to the south. West third left clear."""
    s = k.soft
    for i, (w, d, h, c) in enumerate(((0.24, 0.17, 0.034, "#40585C"), (0.22, 0.16, 0.026, "#5B4A3C"), (0.20, 0.145, 0.022, "#6B5A3A"))):
        z = sum((0.034, 0.026, 0.022)[:i]) + i * 0.001
        turn = (0.04, -0.06, 0.12)[i]
        s.box((w, d, h), (0.18, 0.02, z + h / 2), paint(c), rot=(0, 0, turn), bevel=0.003)
        s.slab((w * 0.97, d + 0.001, h * 0.66), (0.183, 0.02, z + h / 2), PAPER, rot=(0, 0, turn))
    s.lathe([(0, 0), (0.026, 0), (0.028, 0.006), (0.028, 0.034), (0.012, 0.044), (0.012, 0.054), (0.015, 0.055), (0, 0.055)], ("Indoor_Glaze", rgb("#23323A")), (-0.04, 0.05, 0), 12, square=4)
    s.lathe([(0, 0), (0.034, 0), (0.037, 0.045), (0.037, 0.095), (0.033, 0.095), (0.032, 0.02), (0, 0.02)], CLAY, (0.02, -0.02, 0), 14)
    for i, c in enumerate((DEEP, PLUM, DARK, paint("#A98B45"))):
        a = i * 1.6
        s.tube([(0.02 + math.cos(a) * 0.010, -0.02 + math.sin(a) * 0.010, 0.02), (0.02 + math.cos(a) * 0.030, -0.02 + math.sin(a) * 0.030, 0.165 + 0.012 * (i % 3))], 0.0038, c, 6)
    # Spare round spectacles, folded on the pile of books.
    f = s.under((0.17, 0.02, 0.086), (0, 0, 2.9))
    for x in (-0.030, 0.030):
        f.tube(ring(0.020, 16, (x, 0, 0.021), turn=Matrix.Rotation(PI / 2, 4, "X")), 0.0014, BRASS, 5, closed=True)
        f.tube([(x * 1.7, 0, 0.026), (x * 1.75, -0.02, 0.026), (-x * 0.4, -0.012, 0.018)], 0.0012, BRASS, 5)
    f.tube([(-0.010, 0, 0.024), (0, 0.002, 0.030), (0.010, 0, 0.024)], 0.0014, BRASS, 5)


def kitchen_bench(k):
    k.box((1.35, 0.28, 0.042), (0, 0, 0.428), DOCK, bevel=0.009)
    for sg in (-1, 1):
        for y in (-0.074, 0.074):  # each end is two boards, with the V cut between their feet
            k.box((0.034, 0.120, 0.405), (sg * 0.535, y, 0.203), DOCK, taper=(1, 1.12), rot=(0, sg * 0.05, 0))
    k.box((1.06, 0.026, 0.080), (0, 0, 0.30), DOCK)
    for x in (-0.24, 0.47):
        k.soft.lathe([(0, 0), (0.013, 0), (0.013, 0.0012), (0, 0.0012)], DARK, (x, 0.03, 0.449), 10)


def food_safe(k):
    s = k.soft
    for x in (-0.37, 0.37):
        for y in (-0.22, 0.22):
            k.box((0.050, 0.050, 1.36), (x, y, 0.68), BONE)
    for z in (0.30, 1.34):
        k.box((0.72, 0.44, 0.040), (0, 0, z), BONE)
    k.box((0.80, 0.50, 0.030), (0, 0, 1.375), BONE, bevel=0.010)
    boards(k, 0.70, 1.03, 0.014, (0, -0.222, 0.82), BONE, 5)
    tin = ("Indoor_Iron", rgb("#5E6467"))
    for sg in (-1, 1):
        k.box((0.012, 0.40, 1.00), (sg * 0.372, 0, 0.82), tin)
        k.box((0.020, 0.40, 0.055), (sg * 0.376, 0, 0.82), BONE)
        f = k.under((sg * 0.172, 0.238, 0.82))
        for z in (-0.475, 0.0, 0.475):
            f.box((0.335, 0.022, 0.060), (0, 0, z), BONE)
        for x in (-0.142, 0.142):
            f.box((0.052, 0.024, 1.010), (x, 0, 0), BONE)
        for z in (-0.237, 0.237):
            f.box((0.24, 0.006, 0.42), (0, 0, z), tin, bevel=0.001)
            # Holes punched in rings, to keep flies out and let air in.
            for q, n in ((0.030, 6), (0.062, 12), (0.094, 18)):
                for i in range(n):
                    a = i * TAU / n
                    c, e, w = math.cos(a) * q, z + math.sin(a) * q, 0.006
                    f.add([(c - w, 0.0036, e), (c, 0.0036, e + w), (c + w, 0.0036, e), (c, 0.0036, e - w)], [(0, 1, 2, 3)], INK, vary=0)
        knob(k, (sg * 0.030, 0.250, 0.86), 0.013)
    crock(s, (-0.20, 0.02, 1.390), 0.095, 0.21)
    s.puff((0.30, 0.17, 0.13), (0.17, 0.0, 1.392), LINEN, n=(9, 7), soft=2.4, crumple=0.16, flat=0.3)
    s.tube([(0.17, 0.086, 1.400), (0.17, 0.060, 1.480), (0.17, 0.0, 1.522), (0.17, -0.060, 1.480), (0.17, -0.086, 1.400)], 0.003, STRAW, 5)


def coal_box(k):
    k.mesh(props["crate"](7, (0.55, 0.40, 0.36)))
    s, r = k.soft, k.r
    for i in range(17):
        a = r.uniform(-0.5, 0.5) + (PI / 2 if i % 4 == 0 else 0)
        x, y, z, l = r.uniform(-0.05, 0.05), -0.13 + 0.26 * (i % 6) / 5, 0.17 + 0.030 * (i // 3) + r.uniform(0, 0.02), r.uniform(0.15, 0.21) * (0.7 if i % 4 == 0 else 1)
        d = Vector((math.cos(a) * l, math.sin(a) * l * 0.7, r.uniform(-0.03, 0.03)))
        s.tube([Vector((x, y, z)) - d, Vector((x, y, z + 0.006)), Vector((x, y, z)) + d], [r.uniform(0.007, 0.013), 0.011, r.uniform(0.005, 0.009)], DOCK, 6)
    for x, y in ((-0.13, 0.06), (0.10, -0.05), (0.02, 0.10)):
        cone(s, (x, y, 0.365), 0.042, (r.uniform(0.9, 1.6), 0, r.random() * 6))


def cone(k, at, q, rot=(0, 0, 0)):
    """A pine cone: scales in a spiral."""
    f = k.under(at, rot)
    for i in range(26):
        t = i / 25
        a, rad = i * 2.39996, q * 0.62 * math.sin(PI * (0.14 + 0.80 * t)) ** 0.8
        z = (t - 0.5) * q * 2
        f.slab((q * 0.40, q * 0.34, q * 0.12), (math.cos(a) * rad * 0.75, math.sin(a) * rad * 0.75, z), paint("#5A4330"), rot=(0, 0.5 - t, a), vary=0.2)


def drying_rail(k):
    """Over the range. It faces west here, so +y is the wall side."""
    s = k.soft
    for y in (-0.15, 0.10):
        s.tube([(-0.55, y, 0.04), (0.55, y, 0.04)], 0.011, DOCK, 8)
    for x in (-0.50, 0.50):
        s.tube([(x, 0.485, 0.052), (x, -0.17, 0.052)], 0.007, IRON, 6)
        s.tube([(x, 0.485, -0.16), (x, 0.485, 0.052)], 0.007, IRON, 6)
        s.tube([(x, 0.485, -0.14), (x, 0.20, 0.048)], 0.006, IRON, 6)
    def hung(x0, w, y, drop, style, hue=None):
        def at(u, v):
            a = (v * 2 - 1) * drop
            return x0 + (u - 0.5) * w + 0.008 * math.sin(v * 5), y + 0.014 * math.copysign(1, a) * min(1, abs(a) / 0.02) + 0.009 * math.sin(u * 11) * abs(a) / drop, 0.054 - abs(a) * (1 + 0.06 * math.sin(u * 5))
        s.sheet(at, 10, 14, 0.005, style, hue)
    hung(-0.30, 0.34, -0.15, 0.24, LINEN, lambda p: 0.55 if p[2] < -0.155 and p[2] > -0.168 else 1)
    hung(0.26, 0.28, 0.10, 0.22, dye(LINEN, 0.88))
    for x in (0.12, 0.24):  # a pair of socks
        s.tube([(x, -0.150, 0.056), (x + 0.004, -0.158, -0.05), (x + 0.002, -0.160, -0.150), (x - 0.010, -0.162, -0.190), (x - 0.055, -0.165, -0.222), (x - 0.085, -0.165, -0.226)], [0.030, 0.031, 0.027, 0.032, 0.030, 0.018], CREAM, 9, color=lambda p: 0.65 if p[0] < 0.045 or 0.165 < p[0] < 0.170 else 1)


def barometer(k):
    s = k.soft
    s.box((0.070, 0.034, 0.50), (0, -0.016, 0.275), DARK, bevel=0.010)
    s.box((0.092, 0.042, 0.105), (0, -0.012, 0.485), DARK, bevel=0.010)
    s.lathe([(0, 0), (0.046, 0), (0.050, 0.010), (0.036, 0.034), (0.012, 0.050), (0, 0.052)], DARK, (0, -0.010, 0.535), 14, oval=(1, 0.42))
    s.box((0.066, 0.003, 0.082), (0, 0.0105, 0.485), BONE, bevel=0.001)
    for i in range(8):
        s.slab((0.014 if i % 2 else 0.022, 0.001, 0.0012), (0.016, 0.0125, 0.452 + i * 0.0095), INK)
    s.tube([(-0.008, 0.013, 0.448), (-0.008, 0.013, 0.523)], 0.0028, ("Indoor_Glaze", rgb("#AEB4B4")), 6)
    s.slab((0.030, 0.0014, 0.0022), (0.004, 0.0150, 0.497), BRASS)  # stands at Fair
    s.lathe([(0, 0.0), (0.030, 0.004), (0.036, 0.020), (0.036, 0.046), (0.024, 0.058), (0, 0.060)], BRASS, (0, -0.002, 0.005), 16)
    s.box((0.036, 0.003, 0.070), (0.0, 0.0025, 0.375), paint("#8A6A4C"), bevel=0.001)  # where she taps it


def cove_map(k):
    """Her drawing: dock, path, tower and house in ink; past the bay, nothing."""
    s = k.soft
    for x in (-0.288, 0.288):
        s.box((0.024, 0.022, 0.42), (x, 0, 0.21), DARK)
    for z in (0.012, 0.408):
        s.box((0.552, 0.022, 0.024), (0, 0, z), DARK)
    wash = [rgb("#CDBE9C"), rgb("#B9AFA0")]
    s.sheet(lambda u, v: (0.276 - 0.552 * u, 0.001, 0.024 + 0.372 * v), 12, 8, 0.004, PAPER, lambda p: blend(PAPER, ("", wash[1]), min(1, max(0, (0.06 - p[0]) / 0.20)))[1], vary=0)
    y = 0.0040
    def line(points, w=0.0016):  # drawn as seen: left to right, so x is turned over
        s.sweep([(-x, y, z) for x, z in points], [(-w, -0.0003), (w, -0.0003), (w, 0.0005), (-w, 0.0005)], INK, up=(0, 1, 0), vary=0)
    line([(-0.25, 0.12), (-0.21, 0.150), (-0.17, 0.142), (-0.13, 0.170), (-0.10, 0.215), (-0.12, 0.262), (-0.10, 0.310), (-0.050, 0.335), (-0.005, 0.318), (0.018, 0.280), (0.012, 0.236)], 0.0022)
    line([(0.012, 0.236), (0.020, 0.205), (0.036, 0.185)], 0.0012)  # and there it stops
    for x in (-0.160, -0.152):
        line([(x, 0.148), (x + 0.004, 0.068)])
    for i in range(6):
        line([(-0.163, 0.080 + i * 0.012), (-0.146, 0.081 + i * 0.012)], 0.0009)
    line([(-0.158, 0.150), (-0.150, 0.190), (-0.118, 0.205), (-0.105, 0.235), (-0.070, 0.250)], 0.0009)
    line([(-0.066, 0.250), (-0.060, 0.312), (-0.046, 0.312), (-0.040, 0.250), (-0.066, 0.250)])  # tower
    line([(-0.062, 0.312), (-0.053, 0.326), (-0.044, 0.312)])
    line([(-0.030, 0.262), (-0.030, 0.276), (-0.017, 0.286), (-0.004, 0.276), (-0.004, 0.262), (-0.030, 0.262)])  # house
    for x, z in ((-0.20, 0.215), (-0.185, 0.235), (-0.215, 0.245), (-0.17, 0.262), (-0.195, 0.280), (-0.225, 0.275)):  # pines, leaning
        line([(x, z), (x + 0.004, z + 0.016)], 0.0008); line([(x - 0.007, z + 0.014), (x + 0.004, z + 0.022), (x + 0.013, z + 0.015)], 0.0010)
    for x, z in ((-0.225, 0.095), (-0.11, 0.110), (-0.09, 0.075), (-0.045, 0.150)):
        line([(x, z), (x + 0.012, z + 0.003), (x + 0.024, z)], 0.0007)
    line([(0.205, 0.060), (0.222, 0.061)], 0.0006)  # a pencil word, too small to read from here


def bath_heater(k):
    k.lathe([(0, 0), (0.165, 0), (0.168, 0.02), (0.160, 0.035), (0.160, 0.34), (0.172, 0.345), (0.172, 0.365), (0, 0.365)], IRON, sides=20)
    k.lathe([(0, 0.360), (0.158, 0.362), (0.160, 0.37), (0.160, 0.72), (0.165, 0.725), (0.165, 0.745), (0.160, 0.75), (0.160, 1.32), (0.168, 1.33), (0.168, 1.35), (0.130, 1.42), (0.055, 1.455), (0, 1.455)], COPPER, sides=22, color=lambda p: 0.72 + 0.28 * min(1, max(0, (p[2] - 0.36) / 0.35)))
    s = k.soft
    f = s.under((0.0, 0.158, 0.19))
    f.box((0.17, 0.026, 0.17), (0, 0, 0), dye(IRON, 1.3), bevel=0.008)
    f.tube([(0.055, 0.012, 0.0), (0.055, 0.035, 0.0), (0.02, 0.038, -0.01)], 0.006, BRASS, 6)
    for i in range(3):
        f.slab((0.09, 0.002, 0.006), (-0.01, 0.0135, -0.045 + i * 0.016), INK)
    s.lathe([(0, 1.450), (0.050, 1.452), (0.050, 1.50), (0, 1.50)], IRON, sides=14)
    # The flue: up, an elbow, and out through the south wall at 2.20.
    s.tube([(0, 0, 1.48), (0, 0, 2.08), (0, -0.018, 2.150), (0, -0.065, 2.192), (0, -0.13, 2.20), (0, -0.30, 2.20)], 0.050, IRON, 14)
    s.lathe([(0, 0), (0.085, 0), (0.085, 0.008), (0, 0.010)], IRON, (0, -0.268, 2.20), 16, (-PI / 2, 0, 0))
    # Swan neck over the tub, and its tap.
    s.tube([(0.15, 0.02, 0.86), (0.20, 0.03, 0.87), (0.25, 0.04, 0.90), (0.31, 0.055, 0.905), (0.355, 0.065, 0.87), (0.365, 0.068, 0.80)], [0.016, 0.015, 0.014, 0.014, 0.014, 0.017], BRASS, 10)
    s.tube([(0.195, 0.03, 0.875), (0.195, 0.03, 0.925)], 0.007, BRASS, 6)
    s.tube([(0.168, 0.03, 0.928), (0.222, 0.03, 0.928)], 0.0075, BRASS, 7)


def basin_mirror(k):
    wide, tall = 0.40, 0.52
    s = k.soft
    for x in (-1, 1):
        s.box((0.034, 0.026, tall), (x * (wide / 2 - 0.017), 0, tall / 2), DARK, bevel=0.007)
    for z in (0.017, tall - 0.017):
        s.box((wide - 0.066, 0.026, 0.034), (0, 0, z), DARK, bevel=0.007)
    glass_pane(s, wide - 0.06, tall - 0.06, tall / 2)


def glass_pane(s, wide, tall, z):
    """Old mirror glass: pale, going dark round the edge."""
    n = s.r.random() * 20
    def hue(p):
        e = min(wide / 2 - abs(p[0]), tall / 2 - abs(p[2] - z))
        return 1 - 0.55 * math.exp(-max(e, 0) / 0.018) * (0.6 + 0.4 * math.sin(p[0] * 60 + p[2] * 45 + n))
    s.sheet(lambda u, v: ((0.5 - u) * wide, 0.0, z + (v - 0.5) * tall), 14, 16, 0.006, ("Indoor_Mirror", rgb("#A9B4B8")), hue, vary=0)


def wc_cistern(k):
    s = k.soft
    s.box((0.46, 0.20, 0.30), (0, 0, 0.165), BONE, bevel=0.018)
    s.box((0.48, 0.22, 0.026), (0, 0, 0.325), BONE, bevel=0.010)
    for x in (-0.15, 0.15):
        bracket(s, x, -0.11, 0.012, 0.19)
    s.tube([(0, -0.075, 0.02), (0, -0.075, -1.20), (0, -0.068, -1.34), (0, -0.045, -1.42)], 0.016, dye(IRON, 1.6), 9)
    for z in (-0.35, -0.90):
        s.lathe([(0, -0.012), (0.024, -0.012), (0.024, 0.012), (0, 0.012)], IRON, (0, -0.078, z), 10)
    s.tube([(0.20, 0.0, 0.28), (0.262, 0.045, 0.285)], 0.006, IRON, 6)
    s.tube([(0.262, 0.045, 0.285), (0.264, 0.047, -0.30), (0.262, 0.046, -0.66)], 0.0022, BRASS, 5)
    s.puff((0.050, 0.038, 0.066), (0.262, 0.046, -0.725), STONE, n=(6, 6), soft=2.1, flat=0.5)


def towel_shelf(k):
    s = k.soft
    for x in (-0.335, 0.335):
        k.box((0.026, 0.35, 1.18), (x, 0, 0.59), SEA)
    for z in (0.10, 0.45, 0.80, 1.185):
        k.box((0.70 if z > 1 else 0.65, 0.35, 0.024), (0, 0, z), SEA)
    boards(k, 0.65, 1.10, 0.010, (0, -0.168, 0.62), dye(SEA, 0.82), 5)
    folded(s, (0.27, 0.26, 0.15), (-0.16, 0.0, 0.813), LINEN, 3)
    folded(s, (0.27, 0.25, 0.10), (0.16, 0.0, 0.813), dye(LINEN, 0.86), 2)
    folded(s, (0.28, 0.27, 0.055), (0.16, 0.0, 0.913), TEAL, 1)
    folded(s, (0.30, 0.26, 0.12), (-0.14, 0.0, 0.463), dye(LINEN, 0.92), 2)
    for i in range(3):  # rolled flannels
        s.tube([(0.10 + i * 0.075, -0.09, 0.498), (0.10 + i * 0.075, 0.09, 0.498)], 0.034, dye(LINEN, 0.85 + 0.1 * i), 10)
    s.lathe([(0, 0), (0.050, 0), (0.054, 0.01), (0.054, 0.10), (0.042, 0.115), (0.044, 0.13), (0, 0.13)], dye(GLASS, 1.4), (-0.20, 0.0, 1.198), 16)
    s.box((0.055, 0.038, 0.022), (0.10, 0.03, 1.209), CREAM, bevel=0.009)
    s.box((0.30, 0.22, 0.16), (0.0, 0.02, 0.195), STRAW, bevel=0.02)


def bath_mat(k):
    s = k.soft
    for y in (-0.15, 0.15):
        s.box((0.76, 0.035, 0.014), (0, y, 0.007), DOCK)
    for i in range(7):
        s.box((0.088, 0.45, 0.014), ((i - 3) * 0.116, 0, 0.022), DOCK, rot=(0, 0, k.r.uniform(-0.01, 0.01)))


def mara_trunk(k):
    s = k.soft
    w, d = 0.95, 0.44
    for sg in (-1, 1):
        boards(k, w, 0.30, 0.020, (0, sg * (d / 2 - 0.012), 0.165), DARK, 2, upright=False)
        boards(k, d - 0.04, 0.30, 0.020, (sg * (w / 2 - 0.012), 0, 0.165), DARK, 2, rot=(0, 0, PI / 2), upright=False)
    top = lambda y: 0.325 + 0.085 * math.cos(y / (d / 2) * PI / 2) ** 0.7
    for i in range(5):
        y = (i - 2) * d / 5
        slope = -math.atan2(top(y + 0.04) - top(y - 0.04), 0.08) if abs(i - 2) < 2 else (-0.62 if y > 0 else 0.62) * -1
        k.box((w, d / 5 + 0.008, 0.020), (0, y * 0.98, top(y) + 0.006 - (0.012 if abs(i - 2) == 2 else 0)), DARK, rot=(-slope if abs(i - 2) < 2 else slope, 0, 0))
    k.box((w - 0.03, d - 0.03, 0.02), (0, 0, 0.02), DARK)
    for x in (-0.30, 0.30):
        s.strap([(x, d / 2 + 0.004, 0.02), (x, d / 2 + 0.006, 0.330), (x, d / 2 - 0.045, 0.395), (x, 0, 0.428), (x, -d / 2 + 0.045, 0.395), (x, -d / 2 - 0.006, 0.330), (x, -d / 2 - 0.004, 0.02)], 0.042, 0.005, paint("#5A3B26"), up=(1, 0, 0))
        s.box((0.055, 0.008, 0.045), (x, d / 2 + 0.010, 0.270), BRASS, bevel=0.004)
    s.box((0.075, 0.008, 0.085), (0, d / 2 + 0.005, 0.300), BRASS, bevel=0.006)
    for sx in (-1, 1):
        for sy in (-1, 1):
            s.box((0.050, 0.050, 0.050), (sx * (w / 2 - 0.020), sy * (d / 2 - 0.020), 0.030), BRASS, bevel=0.010)


def mara_rug(k):
    """A sheepskin: the outline of the animal, and locks that lie every way."""
    s = k.soft
    def rim(t):
        return 0.235 - 0.035 * math.cos(2 * t) + 0.050 * max(0, math.sin(2 * t + 0.15)) ** 3 + 0.050 * max(0, -math.sin(2 * t - 0.15)) ** 3 + 0.020 * math.sin(t)
    rings, n = 8, 40
    points, faces = [(0, 0, 0.026)], []
    for i in range(1, rings + 1):
        q = i / rings
        for j in range(n):
            t = j * TAU / n
            h = 0.004 if i == rings else 0.026 + 0.011 * math.sin(math.cos(t) * q * 14 + 3 * math.sin(t * 2)) * math.sin(math.sin(t) * q * 19 + 1) + k.r.uniform(-0.005, 0.005)
            t, q = t + k.r.uniform(-0.05, 0.05), q * k.r.uniform(0.95, 1.05)
            points.append((math.cos(t) * rim(t) * q * 1.0, math.sin(t) * rim(t) * q * 1.62, h))
    ix = lambda i, j: 1 + (i - 1) * n + j % n
    faces += [[0, ix(1, j), ix(1, j + 1)] for j in range(n)]
    for i in range(1, rings):
        faces += [[ix(i, j), ix(i + 1, j), ix(i + 1, j + 1), ix(i, j + 1)] for j in range(n)]
    faces.append([ix(rings, j) for j in range(n)][::-1])
    s.add(points, faces, LINEN, lambda p: 0.66 + 14 * (p[2] - 0.010))


def mara_bench(k):
    """Where she mends the lamps."""
    s = k.soft
    boards(k, 0.90, 0.50, 0.030, (0, 0, 0.725), DOCK, 3, rot=(PI / 2, 0, 0), upright=False)
    for x in (-0.39, 0.39):
        for y in (-0.19, 0.19):
            leg(k, x, y, 0.71, 0.056, DOCK, 0.85)
    for sg in (-1, 1):
        k.box((0.74, 0.022, 0.085), (0, sg * 0.195, 0.665), DOCK)
        k.box((0.022, 0.34, 0.085), (sg * 0.395, 0, 0.665), DOCK)
    boards(k, 0.78, 0.40, 0.020, (0, 0, 0.200), DOCK, 3, rot=(PI / 2, 0, 0), upright=False)
    top = 0.741
    # An apron of canvas to work on, a lantern's burner in pieces, tools in a roll.
    s.sheet(lambda u, v: (-0.05 + u * 0.44, -0.16 + v * 0.36, top + 0.002 + 0.002 * math.sin(u * 13 + v * 7)), 8, 7, 0.003, dye(LINEN, 0.62))
    s.lathe([(0, 0), (0.046, 0), (0.049, 0.012), (0.040, 0.030), (0.022, 0.036), (0.022, 0.048), (0, 0.048)], BRASS, (0.05, 0.10, top + 0.004), 18)
    s.tube(ring(0.040, 18, (0.17, 0.10, top + 0.009)), 0.005, BRASS, 6, closed=True)
    s.lathe([(0, 0), (0.020, 0), (0.020, 0.030), (0.012, 0.034), (0, 0.034)], BRASS, (0.24, 0.05, top + 0.025), 12, (PI / 2, 0, 0.6))
    s.sheet(lambda u, v: (0.115 + u * 0.018, 0.02 + v * 0.10, top + 0.007 + 0.004 * math.sin(v * 9)), 2, 8, 0.002, LINEN)  # a new wick
    f = s.under((0.10, -0.095, top + 0.004), (0, 0, 0.05))
    f.sheet(lambda u, v: ((u - 0.5) * 0.30, (v - 0.5) * 0.125, 0.002 + 0.03 * max(0, u - 0.86)), 14, 3, 0.004, DEEP)
    for i in range(5):
        x = -0.11 + i * 0.045
        f.tube([(x, -0.045, 0.010), (x, 0.005, 0.010)], [0.0065, 0.0055], DARK if i % 2 else paint("#8A5A2E"), 7)
        f.tube([(x, 0.005, 0.010), (x, 0.058 + 0.008 * (i % 3), 0.008)], 0.0022, IRON, 5)
    s.lathe([(0, 0), (0.040, 0), (0.040, 0.044), (0.042, 0.045), (0.042, 0.058), (0, 0.059)], BRASS, (0.38, 0.13, top), 18)
    s.puff((0.15, 0.12, 0.045), (0.36, -0.08, top), dye(CREAM, 0.62), rot=(0, 0, 0.5), n=(7, 7), crumple=0.5, flat=0.15)
    # Below: a broken lantern waiting its turn, and a box of bits.
    props_lantern = props["lantern"](0.30)
    m = props_lantern
    keep_glass(m)
    s.mesh(m, None, (-0.17, 0.0, 0.512), (0, 0, 0.4))
    s.mesh(props["crate"](8, (0.32, 0.24, 0.13)), None, (0.20, 0.0, 0.211), (0, 0, 0.06))
    for i in range(6):
        s.lathe([(0, 0), (0.018, 0), (0.018, 0.05), (0, 0.05)], (BRASS, IRON, COPPER)[i % 3], (0.12 + 0.06 * (i % 4), -0.04 + 0.07 * (i % 2), 0.26), 9, (k.r.random() * 3, k.r.random() * 3, 0))


def keep_glass(me):
    """Take the see-through globe out of a lantern: this one is broken."""
    slot = [m.name for m in me.materials].index("Lantern_Glass")
    bm = bmesh.new()
    bm.from_mesh(me)
    bmesh.ops.delete(bm, geom=[f for f in bm.faces if f.material_index == slot], context="FACES")
    bmesh.ops.dissolve_limit(bm, angle_limit=math.radians(16), verts=bm.verts, edges=bm.edges)
    bmesh.ops.triangulate(bm, faces=bm.faces)
    bm.to_mesh(me)
    bm.free()


def visitor_easy_chair(k):
    def shape(s):
        seat = rbox(s, (0, 0.045, 0.315), (0.300, 0.285, 0.090), 0.065)
        seat = cut(seat, s.ball((0, 0.06, 0.47), (0.22, 0.20, 0.080)), 0.05)
        back = rbox(s, (0, -0.255, 0.545), (0.275, 0.068, 0.255), 0.066, 0.20)
        back = cut(back, s.ball((0, -0.13, 0.55), (0.19, 0.060, 0.17)), 0.06)
        return melt(seat, back, 0.05) + 0.002 * s.noise(0.10, 5)
    fz = fuzz(0.05, 0.08, 2)
    def hue(p, n):
        c = fz(p) * (1 - 0.30 * np.clip((0.27 - p[:, 2]) / 0.06, 0, 1))
        for x, y, z in ((0, -0.21, 0.62), (-0.10, -0.20, 0.52), (0.10, -0.20, 0.52)):  # buttons pull it in
            c = c * (1 - 0.5 * np.exp(-((p[:, 0] - x) ** 2 + (p[:, 2] - z) ** 2) / 0.0006) * (n[:, 1] > 0))
        return c
    k.clay((-0.36, -0.44, 0.18), (0.36, 0.38, 0.86), 0.0125, shape, CREAM, 2400, hue)
    for x, y in ((-0.24, 0.27), (0.24, 0.27), (-0.22, -0.20), (0.22, -0.20)):
        k.lathe([(0, 0), (0.013, 0), (0.017, 0.02), (0.024, 0.07), (0.015, 0.10), (0.022, 0.13), (0.026, 0.25), (0, 0.25)], DARK, (x, y, 0), 10)
    k.soft.sheet(lambda u, v: (0.10 + u * 0.10, 0.12 + v * 0.09, 0.405 + 0.012 * math.hypot(u * 0.8, v) + 0.004), 4, 4, 0.003, dye(CREAM, 0.66), lambda p: 0.8 + 0.4 * ((int(p[0] * 220) + int(p[1] * 220)) % 2))


def visitor_rug(k):
    rag_rug(k, 1.40, 0.70, 8, (TEAL, CREAM, dye(TEAL, 1.6), dye(CREAM, 0.75)))


def visitor_pegs(k):
    s = k.soft
    s.box((0.60, 0.018, 0.085), (0, -0.040, 0.055), DOCK, bevel=0.007)
    for i in range(4):
        peg(s, ((i - 1.5) * 0.15, -0.032, 0.055), out=0.070)
    f = s.under((0.225, 0.020, 0.060))  # a sprig of cedar on the last of them
    f.tube([(0, 0, 0.02), (0.004, 0.004, -0.06), (-0.004, 0.006, -0.17)], [0.003, 0.0025, 0.0012], paint("#5A4330"), 5)
    for i in range(12):
        z, sg = 0.0 - i * 0.014, (-1) ** i
        f.strap([(0, 0.004, z), (sg * (0.030 - i * 0.0012), 0.008, z - 0.022), (sg * (0.044 - i * 0.002), 0.008, z - 0.045)], 0.011, 0.002, cloth("#56664A"), up=(0, 1, 0), vary=0.15)


def log_a(k):
    k.log(431, 0.42, 0.062, 0.15, (0, 0, 0.050))


def log_b(k):
    k.log(432, 0.38, 0.056, 0.40, (0, 0, 0.048))


def mug_mara(k):
    mug(k, (0, 0, 0), glaze("#2F5257"), chip=True)


def mug_friend(k):
    mug(k, (0, 0, 0), ENAMEL, glaze("#5C4358"))


def teapot(k):
    k.lathe([(0, 0), (0.044, 0), (0.048, 0.006), (0.068, 0.036), (0.072, 0.062), (0.060, 0.092), (0.036, 0.106), (0, 0.108)], CLAY, sides=20)
    k.lathe([(0, 0.105), (0.033, 0.105), (0.026, 0.117), (0.008, 0.122), (0.012, 0.134), (0, 0.140)], CLAY, sides=14)
    k.tube([(0.060, 0, 0.040), (0.092, 0, 0.056), (0.108, 0, 0.088), (0.124, 0, 0.106)], [0.017, 0.013, 0.010, 0.008], CLAY, 9)
    k.tube([(-0.062, 0, 0.082), (-0.100, 0, 0.092), (-0.114, 0, 0.066), (-0.098, 0, 0.038), (-0.064, 0, 0.032)], 0.0070, CLAY, 7)
    # Its cosy: knitted ribs, short of the foot.
    ribs = [(0.0755 + 0.0, 0.030), (0.0800, 0.045), (0.0800, 0.066), (0.0690, 0.092), (0.0440, 0.110), (0.0400, 0.111), (0.0640, 0.090), (0.0745, 0.066), (0.0745, 0.045), (0.0700, 0.032)]
    k.lathe(ribs + ribs[:1], dye(CREAM, 0.95), sides=36, color=lambda p: 1.12 if round(math.atan2(p[1], p[0]) * 36 / TAU) % 2 else 0.72)
    k.puff((0.030, 0.030, 0.026), (0, 0, 0.134), AMBER, n=(4, 4), soft=2.1, flat=0.5)


def bucket(k):
    k.mesh(props["bucket"]())


# -------------------------------------------------------------------- pass 3

def mullein(k, foot, tip, style=STRAW):
    """A dried spike from the meadow: rough all the way up, a few leaves below."""
    a, b = Vector(foot), Vector(tip)
    long = (b - a).length
    n = 9
    line = [a.lerp(b, i / n) + Vector((0.003 * math.sin(i * 0.9 + long * 40), 0.003 * math.cos(i * 0.8), 0)) for i in range(n + 1)]
    k.tube(line, [0.0030, 0.0030, 0.0030, 0.0030] + [0.0105 - 0.0011 * i + 0.0018 * (i % 2) for i in range(n - 3)], style, 5, vary=0.12)


def grasses(k, foot, tips, style):
    for i, tip in enumerate(tips):
        a, b = Vector(foot), Vector(tip)
        k.tube([a, a.lerp(b, 0.5) + Vector((0, 0, 0.02)), b], [0.0016, 0.0018, 0.0005], style, 4, vary=0.15)
        k.tube([a.lerp(b, 0.82), b], [0.0040, 0.0010], dye(style, 1.25), 5, vary=0.15)


def mantel_things(k):
    s, r = k.soft, k.r
    s.lathe([(0, 0), (0.034, 0), (0.042, 0.03), (0.042, 0.07), (0.034, 0.10), (0.037, 0.106), (0.032, 0.106), (0.030, 0.09), (0, 0.08)], CLAY, (0.16, 0, 0), 16)
    for i in range(11):
        a = i * 2.4
        s.tube([(0.16 + math.cos(a) * 0.010, math.sin(a) * 0.010, 0.082), (0.16 + math.cos(a) * 0.036, math.sin(a) * 0.030, 0.158 + r.uniform(-0.012, 0.012))], 0.0017, DOCK, 4)
    z = 0
    for w, h, c in ((0.076, 0.021, "#6E6E72"), (0.060, 0.018, "#8A7A6C"), (0.042, 0.016, "#7A4A3A")):
        s.puff((w, w * 0.78, h), (-0.03, 0.005, z), ("Indoor_Stone", rgb(c)), rot=(0, 0, z * 50), n=(6, 6), soft=2.2, flat=0.5)
        z += h * 0.88
    s.box((0.056, 0.036, 0.017), (-0.17, 0.02, 0.0085), paint("#6B5A3A"), rot=(0, 0, 0.3))
    s.slab((0.050, 0.030, 0.0012), (-0.17, 0.02, 0.0178), PAPER, rot=(0, 0, 0.3))


def doormat(k):
    """Old rope laid in a flat plait."""
    s = k.soft
    n, wide, deep = 7, 0.84, 0.48
    for i in range(n):
        for way in (-1, 1):
            line = []
            for t in np.linspace(0, 1, 17):
                q = (i / n + t * way * 0.5) * 2 % 2
                y = (q if q < 1 else 2 - q) - 0.5
                line.append(((t - 0.5) * wide, y * deep, 0.010 + 0.0045 * way * math.cos(t * PI * n)))
            s.sweep(line, [(-0.017, -0.006), (0.017, -0.006), (0.012, 0.007), (-0.012, 0.007)], STRAW, vary=0.12, skip=(0,))
    edge = [((abs(math.cos(a)) ** 6 + abs(math.sin(a)) ** 6) ** (-1 / 6), a) for a in np.linspace(0, TAU, 36, endpoint=False)]
    s.sweep([(math.cos(a) * q * 0.435, math.sin(a) * q * 0.255, 0.009) for q, a in edge], [(-0.016, -0.007), (0.016, -0.007), (0.011, 0.008), (-0.011, 0.008)], dye(STRAW, 0.8), closed=True)


def blanket_(k):
    """Over the settle's back, in the settle's own frame: that is y -0.30, z 0.95."""
    s = k.soft
    def at(u, v):
        a = (v - 0.42) * 0.96
        over = min(1, abs(a) / 0.045)
        y = -0.300 + math.copysign(1, a) * (0.036 * math.sin(over * PI / 2)) + (0.085 * max(0, a - 0.05) if a > 0 else 0)
        z = 0.958 - max(0, abs(a) - 0.03) + 0.004 * math.sin(u * 8)
        return -0.0 + (u - 0.5) * 0.46 + 0.012 * math.sin(v * 6), y + 0.008 * math.sin(u * 15) * min(1, abs(a) * 5), z
    f = s.under((0.45, 0, 0))
    f.sheet(at, 12, 20, 0.014, CREAM, lambda p: 0.58 if int((p[2] + 1) * 28) % 9 in (0, 2) else 0.88 + 0.2 * (int(p[0] * 120 + 90) % 2))
    for v, sg in ((0, -1), (1, 1)):
        for i in range(12):
            p = Vector(at((i + 0.5) / 12, v))
            f.tube([p, p + Vector((k.r.uniform(-0.006, 0.006), 0, -0.045))], [0.0045, 0.0025], CREAM, 4)


def plate_shelf(k):
    s = k.soft
    s.box((0.60, 0.18, 0.028), (0, 0, 0.014), DOCK, bevel=0.006)
    for x in (-0.20, 0.22):
        bracket(s, x, -0.09, 0, 0.14)
    crock(s, (-0.225, 0.0, 0.028), 0.062, 0.135); crock(s, (0.115, -0.005, 0.028), 0.052, 0.110, dye(ENAMEL, 0.82)); crock(s, (0.232, 0.0, 0.028), 0.056, 0.155)
    # The visitor's tea: a tin with a paper label, in the middle of the shelf.
    f = s.under((0.0, 0.012, 0.028), (0, 0, 0.12))
    f.box((0.092, 0.068, 0.108), (0, 0, 0.054), PLUM if False else paint("#4B3A46"), bevel=0.006)
    f.box((0.096, 0.072, 0.024), (0, 0, 0.118), paint("#5C4A56"), bevel=0.006)
    f.slab((0.066, 0.001, 0.052), (0, 0.0346, 0.055), dye(PAPER, 1.2))
    for i in range(3):
        f.slab((0.044 - 0.010 * i, 0.0008, 0.0022), (0.003 * i, 0.0354, 0.066 - i * 0.011), INK)


def herb_bunches(k):
    s, r = k.soft, k.r
    s.tube([(-0.45, 0, 0.53), (0.45, 0, 0.53)], 0.010, DOCK, 8)
    for x in (-0.38, 0.38):
        s.tube([(x, -0.088, 0.53), (x, -0.004, 0.53)], 0.007, IRON, 6)
    green = cloth("#6C6E48")
    for i, x in enumerate((-0.35, -0.18, 0.0, 0.17, 0.34)):
        tie = Vector((x, 0, 0.455))
        s.tube([(x, 0, 0.545), (x + 0.006, 0.012, 0.50), tie], 0.002, STRAW, 4)
        s.tube(ring(0.013, 8, tie), 0.0035, STRAW, 5, closed=True)
        for j in range(6 if i % 2 else 7):
            a, out = j * 2.4 + i, r.uniform(0.02, 0.065)
            low = tie + Vector((math.cos(a) * out, math.sin(a) * out * 0.7, -r.uniform(0.20, 0.36)))
            top = tie + Vector((math.cos(a) * -0.008, math.sin(a) * -0.008, r.uniform(0.03, 0.055)))
            if i in (1, 4):
                mullein(s, top, low, dye(STRAW, r.uniform(0.75, 1.05)))
            elif i == 2:
                grasses(s, top, [low], dye(STRAW, 1.1))
            else:  # mallow: a round leaf, gone limp, at each stalk's end
                s.tube([top, tie, low], [0.0018, 0.0022, 0.0016], green, 4)
                q = r.uniform(0.022, 0.034)
                m = Matrix.Translation(low) @ Euler((r.uniform(-0.6, 0.6) + PI / 2, 0, a)).to_matrix().to_4x4()
                f = s.under()
                f.frame = f.frame @ m
                f.sheet(lambda u, v: ((u - 0.5) * 2 * q * (1 - 0.35 * (2 * v - 1) ** 2), (v - 0.5) * 2 * q, 0.010 * math.sin(u * 9) + 0.012 * (2 * u - 1) ** 2), 4, 3, 0.0016, green, vary=0.2)


def counter_things(k):
    s = k.soft
    s.box((0.36, 0.22, 0.022), (-0.03, 0.03, 0.011), DOCK, rot=(0, 0, 0.12), bevel=0.007)
    crust = lambda p: 1.0 + 0.35 * math.sin(p[0] * 90) * (p[2] > 0.085)
    bread = paint("#8E5E34")
    s.puff((0.19, 0.115, 0.105), (-0.08, 0.035, 0.018), bread, rot=(0, 0, 0.12), n=(10, 8), soft=3.2, flat=0.18, color=crust)
    s.puff((0.018, 0.108, 0.098), (0.045, 0.046, 0.020), dye(paint("#D9BE8E"), 1.0), rot=(0, 0, 0.12), n=(3, 8), soft=5, flat=0.18)
    s.puff((0.105, 0.098, 0.018), (0.092, 0.045, 0.022), dye(paint("#D9BE8E"), 1.0), rot=(0, 0, 0.4), n=(6, 6), soft=4, flat=0.5)
    f = s.under((0.06, -0.045, 0.0245), (0, 0, 0.3))
    f.box((0.10, 0.022, 0.014), (0.085, 0, 0.005), DARK)
    f.sheet(lambda u, v: (-0.13 + u * 0.17, (v - 0.5) * 0.026 * min(1, u * 4 + 0.1), 0.003), 6, 2, 0.0022, ("Indoor_Iron", rgb("#8A9094")))
    g = s.under((0.165, -0.09, 0))
    g.lathe([(0, 0), (0.042, 0), (0.050, 0.02), (0.052, 0.09), (0.046, 0.125), (0.049, 0.132), (0.044, 0.132), (0.042, 0.02), (0, 0.018)], CLAY, sides=16, color=lambda p: 1.3 if p[2] > 0.08 else 1)
    for i in range(5):
        a = i * 1.26 + 0.4
        tip = Vector((math.cos(a) * 0.050, math.sin(a) * 0.040, 0.235 + 0.02 * (i % 3)))
        g.tube([(math.cos(a) * -0.01, math.sin(a) * -0.01, 0.022), tip], [0.0052, 0.0045], DOCK, 6)
        g.lathe([(0, -0.030), (0.5, -0.024), (1.0, 0.0), (0.7, 0.024), (0, 0.032)], DOCK, tip + Vector((0, 0, 0.018)), 10, (0, 0, a), oval=(0.021, 0.007))


def table_things(k):
    s = k.soft
    jug = s.under((0.04, -0.03, 0))
    jug.lathe([(0, 0), (0.046, 0), (0.066, 0.035), (0.070, 0.070), (0.050, 0.120), (0.042, 0.145), (0.050, 0.168), (0.045, 0.168), (0.036, 0.145), (0.034, 0.10), (0, 0.09)], CLAY, sides=18, color=lambda p: 1.55 if p[2] > 0.085 else 1.0)
    jug.tube([(0.046, 0, 0.155), (0.090, 0, 0.150), (0.098, 0, 0.105), (0.064, 0, 0.060)], 0.0075, CLAY, 7)
    for i, (x, y, z) in enumerate(((-0.09, 0.03, 0.44), (0.03, -0.05, 0.50), (0.085, 0.06, 0.40))):
        mullein(jug, (x * 0.1, y * 0.1, 0.095), (x, y, z), dye(STRAW, 0.95))
    grasses(jug, (0, 0, 0.095), [(-0.15, -0.06, 0.36), (0.14, -0.03, 0.38), (-0.05, 0.13, 0.35), (0.06, 0.14, 0.33), (-0.02, -0.14, 0.37)], STRAW)
    # Two places laid, and neither plate like the other.
    plate(s, (-0.19, 0.08, 0), 0.105, ENAMEL, rim=glaze("#4F6E78"))
    plate(s, (0.23, 0.10, 0), 0.108, dye(CLAY, 1.5))
    for x in (-0.315, 0.355 - 0.03):
        s.sheet(lambda u, v: (min(0.295, x) + (v - 0.5) * 0.010 * (1.6 if u > 0.6 else 1), 0.0 + u * 0.16, 0.002 + 0.002 * math.sin(u * 6)), 6, 1, 0.0018, ("Indoor_Iron", rgb("#8A9094")))
    f = s.under((-0.13, -0.11, 0))
    f.lathe([(0, 0), (0.040, 0), (0.044, 0.008), (0.080, 0.040), (0.088, 0.058), (0.082, 0.058), (0.066, 0.034), (0, 0.014)], DARK, sides=18)
    for x, y, z in ((-0.03, 0.01, 0.045), (0.032, 0.022, 0.047), (0.004, -0.035, 0.046)):
        cone(f, (x, y, z), 0.027, (1.3, x * 20, y * 60))


def bath_tray(k):
    s = k.soft
    s.box((0.20, 0.76, 0.024), (0, 0, 0.012), DOCK, bevel=0.007)
    s.box((0.075, 0.048, 0.024), (0.02, -0.04, 0.036), CREAM, bevel=0.010)
    f = s.under((-0.02, 0.09, 0.024), (0, 0, 1.35))
    f.box((0.17, 0.042, 0.018), (0, 0, 0.026), DOCK, bevel=0.008)
    f.box((0.10, 0.034, 0.018), (-0.03, 0, 0.009), STRAW, bevel=0.003)
    s.sheet(lambda u, v: (-0.055 + u * 0.13, 0.20 + min(v, 0.6) * 0.34 - 0.04 + 0.006 * math.sin(u * 8), 0.030 + 0.004 * math.sin(u * 9 + v * 7)), 7, 7, 0.007, AMBER)
    s.sheet(lambda u, v: (0.070 + 0.040 * math.sin(min(v * 4, 1) * PI / 2), 0.18 + u * 0.16 + 0.010 * math.sin(v * 5), 0.032 - 0.17 * max(0, v - 0.18)), 7, 9, 0.007, AMBER, lambda p: 0.8 if p[2] < -0.085 and p[2] > -0.098 else 1)


def mara_drawings(k):
    """Five sheets, pinned askew. One is the dock from high up in the tower,
    with somebody very small just stepping off the boat."""
    s, r = k.soft, k.r
    y = -0.006
    def page(x, z, w, h, turn, marks):
        f = s.under((x, y, z), (0, turn, 0))
        f.sheet(lambda u, v: ((0.5 - u) * w, 0.003 * math.sin(u * 3 + v * 5) + 0.010 * max(0, 0.25 - v) * u, (v - 0.5) * h), 5, 5, 0.0016, dye(PAPER, r.uniform(1.05, 1.25)))
        f.lathe([(0, 0), (0.0045, 0.001), (0.0045, 0.003), (0, 0.004)], BRASS, (0, 0.004, h * 0.46), 7, (-PI / 2, 0, 0))
        for line, t in marks:  # as one sees it: x to the right
            f.sweep([(-a * w, 0.0052, b * h) for a, b in line], [(-t, -0.0003), (t, -0.0003), (t, 0.0004), (-t, 0.0004)], ("Indoor_Paint", rgb("#4A4640")), up=(0, 1, 0), vary=0)
    gull = [([(-0.34, 0.02), (-0.20, 0.14), (-0.05, 0.04), (0.08, 0.15), (0.32, 0.06)], 0.0011), ([(-0.05, 0.04), (0.0, -0.04), (0.06, 0.03)], 0.0009), ([(-0.05, 0.04), (-0.12, -0.01)], 0.0009)]
    boat = [([(-0.32, 0.02), (-0.24, -0.12), (0.18, -0.13), (0.34, 0.05), (-0.32, 0.02)], 0.0010), ([(-0.26, -0.03), (0.28, -0.02)], 0.0007), ([(-0.05, 0.0), (0.12, 0.17)], 0.0008), ([(-0.36, -0.19), (0.38, -0.18)], 0.0006)]
    pines = [q for x in (-0.28, -0.08, 0.15) for q in (([(x, -0.26), (x + 0.03, 0.0), (x + 0.10, 0.14)], 0.0009), ([(x - 0.05, 0.10), (x + 0.10, 0.22), (x + 0.24, 0.17), (x + 0.12, 0.12), (x - 0.05, 0.10)], 0.0010))]
    moons = [([(cx + math.cos(a) * q, cz + math.sin(a) * q) for a in np.linspace(0, TAU, 13)], 0.0009) for cx, cz, q in ((-0.10, -0.02, 0.17), (0.20, 0.20, 0.09))]
    page(0.300, 0.30, 0.17, 0.13, 0.06, gull)
    page(0.110, 0.20, 0.19, 0.14, -0.05, boat)
    page(0.115, 0.40, 0.13, 0.13, 0.03, moons)
    page(-0.320, 0.19, 0.14, 0.15, 0.09, pines)
    dock = [([(-0.06, -0.42), (0.02, 0.22)], 0.0010), ([(0.10, -0.42), (0.07, 0.22)], 0.0010), ([(0.02, 0.22), (0.07, 0.22)], 0.0008)]
    dock += [([(-0.05 + 0.012 * i, -0.36 + i * 0.075), (0.098 - 0.004 * i, -0.355 + i * 0.075)], 0.0005) for i in range(8)]
    dock += [([(0.105, 0.16), (0.135, 0.27), (0.165, 0.16), (0.135, 0.06), (0.105, 0.16)], 0.0009), ([(-0.44, -0.30), (-0.25, -0.24), (-0.06, -0.33)], 0.0008), ([(0.10, -0.33), (0.28, -0.22), (0.44, -0.28)], 0.0008)]
    dock += [([(0.088, 0.135), (0.089, 0.175)], 0.0012), ([(0.0885, 0.186), (0.0895, 0.192)], 0.0016)]
    page(-0.110, 0.315, 0.20, 0.27, -0.02, dock)


def mara_slippers(k):
    def shape(c):
        sole = c.limb([(0, -0.080, 0.022), (0.004, 0.0, 0.020), (0, 0.072, 0.022)], [0.034, 0.033, 0.041])
        toe = melt(sole, c.ball((0, 0.052, 0.040), (0.044, 0.062, 0.034)), 0.03)
        toe = cut(np.maximum(toe, 0.003 - c.z), c.limb([(0, -0.085, 0.066), (0, 0.020, 0.062)], [0.030, 0.030]), 0.008)
        return toe
    hue = lambda p, n: np.where(p[:, 2] < 0.014, 0.45, 1.0) * np.where((n[:, 2] > 0.6) & (p[:, 1] < 0.03) & (p[:, 2] < 0.05), 1.7, 1.0)
    for at, turn in (((-0.055, 0.0, 0), 0.05), ((0.062, 0.015, 0), -0.55)):
        k.soft.clay((-0.065, -0.135, -0.01), (0.065, 0.135, 0.095), 0.0075, shape, TEAL, 420, hue, at, (0, 0, turn))


def visitor_mirror(k):
    """The frame is driftwood, as found."""
    s, r = k.soft, k.r
    glass_pane(s, 0.33, 0.45, 0.275)
    for i in range(3):
        for sg in (-1, 1):
            j = lambda q=0.012: r.uniform(-q, q)
            a = sg * (0.160 + 0.014 * i)
            s.tube([(a + j(), 0.012 + 0.004 * i, 0.005 + i * 0.012), (a + j(), 0.014, 0.18), (a + j(), 0.014, 0.37), (a + j(), 0.012, 0.54 - i * 0.010)], [0.006, 0.0105, 0.010, 0.005], DOCK, 7, vary=0.15)
            z = 0.275 + sg * (0.220 + 0.014 * i)
            s.tube([(-0.205 + i * 0.01, 0.018, z + j()), (-0.07, 0.020, z + j()), (0.08, 0.020, z + j()), (0.205 - i * 0.008, 0.018, z + j())], [0.005, 0.010, 0.0105, 0.006], DOCK, 7, vary=0.15)


def book_loose(k):
    k.box((0.150, 0.210, 0.005), (0, 0, 0.0025), PLUM, bevel=0.002)
    k.box((0.150, 0.210, 0.005), (0, 0, 0.0325), PLUM, bevel=0.002)
    k.box((0.010, 0.210, 0.033), (-0.072, 0, 0.0175), PLUM, bevel=0.004)
    k.box((0.138, 0.198, 0.026), (0.003, 0, 0.0175), PAPER, bevel=0.001)
    k.tube([(0.02, -0.095, 0.020), (0.022, -0.115, 0.018), (0.028, -0.135, 0.006), (0.022, -0.150, 0.003)], 0.0016, CREAM, 5)


def mara_book(k):
    """Open, face down, to keep the place."""
    k.sheet(lambda u, v: ((u - 0.5) * 0.24, (v - 0.5) * 0.19, 0.005 + 0.024 * (1 - abs(2 * u - 1)) ** 0.7), 12, 2, 0.004, DEEP)
    k.sheet(lambda u, v: ((u - 0.5) * 0.225, (v - 0.5) * 0.178, 0.002 + 0.018 * (1 - abs(2 * u - 1)) ** 0.7), 12, 2, 0.005, PAPER)


def visitor_flask(k):
    k.lathe([(0, 0), (0.050, 0.002), (0.060, 0.016), (0.060, 0.180), (0.050, 0.205), (0.020, 0.222), (0.018, 0.240), (0, 0.240)], dye(CREAM, 0.95), (-0.12, 0, 0.060), 20, (0, PI / 2, 0), color=lambda p: 0.80 + 0.30 * (round(math.atan2(p[1], p[2] - 0.06) * 20 / TAU) % 2))
    k.lathe([(0, 0.218), (0.021, 0.220), (0.022, 0.244), (0.026, 0.246), (0.026, 0.262), (0, 0.264)], CLAY, (-0.12, 0, 0.060), 12, (0, PI / 2, 0))


def visitor_jar(k):
    r = k.r
    k.lathe([(0, 0), (0.046, 0), (0.049, 0.006), (0.049, 0.012), (0, 0.012)], dye(GLASS, 0.9), sides=16)
    k.tube(ring(0.043, 18, (0, 0, 0.142)), 0.0055, dye(GLASS, 1.3), 6, closed=True)
    for t in range(6):  # ribs of thick glass stand in for the clear wall
        a = t * TAU / 6
        k.tube([(math.cos(a) * 0.049, math.sin(a) * 0.049, 0.008), (math.cos(a) * 0.050, math.sin(a) * 0.050, 0.10), (math.cos(a) * 0.043, math.sin(a) * 0.043, 0.142)], 0.0028, dye(GLASS, 1.3), 5)
    tones = ("#6E6E72", "#8A7A6C", "#54585F", "#9A948A", "#7C7672")
    for i in range(17):
        a, q, z = i * 2.4, 0.030 * math.sqrt((i * 7 % 17) / 17) + 0.004, 0.014 + 0.0050 * i
        c = "#8A3E28" if i == 15 else tones[i % 5]
        k.puff((0.036, 0.029, 0.022), (math.cos(a) * q, math.sin(a) * q, z), ("Indoor_Stone", rgb(c)), rot=(r.random(), r.random(), a), n=(4, 4), soft=2.1, flat=0.5, vary=0.15)


# ---------------------------------------------------------------- to be found

def finds(rooms, upto):
    """The lamp book, the pencil marks and the note. The rest hang on pieces above."""
    s = rooms["great"].under((3.65, 8.35, 0.762), (0, 0, 0.10))
    s.r = random.Random(11)
    s.box((0.36, 0.250, 0.006), (0, 0, 0.003), DEEP, bevel=0.002)
    for sg in (-1, 1):  # open: two leaves of pages, rising to the fold
        s.sheet(lambda u, v: (sg * (0.004 + u * 0.165), (v - 0.5) * 0.232, 0.008 + 0.017 * math.sin(min(1, (1 - u) * 1.05) * PI / 2) ** 0.8 * (1 if sg < 0 else 0.7)), 8, 2, 0.006, dye(PAPER, 1.2), vary=0)
        for i in range(11 if sg < 0 else 6):  # a day to a line, and today's is short
            z = lambda u: 0.0125 + 0.017 * math.sin(min(1, (1 - u) * 1.05) * PI / 2) ** 0.8 * (1 if sg < 0 else 0.7)
            a, b = (0.90, 0.12 + 0.3 * s.r.random()) if sg < 0 else (0.10, 0.60 + 0.3 * s.r.random())
            s.sweep([(sg * (0.004 + u * 0.165), 0.092 - i * 0.0165, z(u)) for u in np.linspace(a, b, 5)], [(-0.0010, -0.0004), (0.0010, -0.0004), (0.0010, 0.0004), (-0.0010, 0.0004)], INK, vary=0)
    s.tube([(0.10, -0.06, 0.020), (0.17, 0.05, 0.014)], [0.0022, 0.0042], DARK, 6)  # her pen
    # Pencil marks for height, on the casing beside the way to the hall.
    s = rooms["hall"].under((7.1802, 5.118, 0))
    pencil = paint("#4C4A48")
    for z, w in ((1.655, 0.055), (1.680, 0.055), (1.790, 0.045)):
        s.slab((0.0016, w, 0.0024), (0, 0, z), pencil if z < 1.7 else paint("#8A8A84"), rot=(0.03, 0, 0))
    for z, n, c in ((1.640, 4, pencil), (1.692, 5, pencil), (1.804, 3, paint("#8A8A84"))):
        for i in range(n * 2):  # words, too small to make out from any distance
            s.slab((0.0012, 0.0014, 0.0060 + 0.003 * (i % 3 == 0)), (0, 0.024 - i * 0.0052 - 0.002 * (i // 3), z), c, rot=(0.45 * (-1) ** i, 0, 0))
    # A folded note where the bed is turned down.
    s = rooms["visitor"].under((10.50, 3.10, 0.592), (0, 0, 0.5))
    s.sheet(lambda u, v: ((u - 0.5) * 0.115, (v - 0.5) * 0.085, 0.002 + 0.026 * u * v), 5, 3, 0.0018, dye(PAPER, 1.3), vary=0)
    s.sheet(lambda u, v: ((u - 0.5) * 0.115, (v - 0.5) * 0.085, 0.0005), 2, 2, 0.0014, dye(PAPER, 1.3), vary=0)


# --------------------------------------------------------------------- where
# name: pass, room, x, y, z, turn in degrees, how solid. House metres, from the
# south-west outside corner. Turn 0 faces north, 90 west, 180 south, -90 east.
PLACE = {
    "fireplace": (1, "great", .55, 6.20, 0, -90, "hull"), "hearth": (1, "great", 1.00, 6.20, 0, -90, "hull"), "mantel": (1, "great", .81, 6.20, 1.28, -90, None),
    "settle": (1, "great", 3.90, 6.00, 0, 90, "hull"), "mara_chair": (1, "great", 2.40, 7.50, 0, 130, "hull"), "friend_chair": (1, "great", 2.30, 4.85, 0, 50, "hull"),
    "rug": (1, "great", 2.35, 6.20, 0, 0, None), "desk": (1, "great", 4.00, 8.375, 0, 180, "hull"), "desk_chair": (1, "great", 4.00, 7.84, 0, 0, "hull"),
    "woodbox": (1, "great", .60, 4.62, 0, -90, "hull"), "boot_bench": (1, "great", 6.99, 6.75, 0, 90, "hull"),
    "range_": (1, "kitchen", .76, 2.30, 0, -90, "hull"), "range_flue": (1, "kitchen", .55, 2.30, .86, 0, None), "counter": (1, "kitchen", 2.65, .65, 0, 0, "hull"),
    "sink": (1, "kitchen", 2.20, .67, .66, 0, None), "table": (1, "kitchen", 3.90, 2.45, 0, 0, "hull"), "kitchen_chair_w": (1, "kitchen", 2.82, 2.45, 0, -90, "hull"),
    "kitchen_chair_e": (1, "kitchen", 4.98, 2.45, 0, 90, "hull"), "dresser": (1, "kitchen", 6.975, 1.95, 0, 90, "hull"),
    "runner": (1, "hall", 8.45, 4.53, 0, 0, None), "hall_pegs": (1, "hall", 9.17, 5.04, 1.55, 180, None),
    "bath": (1, "bath", 8.62, .75, 0, 0, "hull"), "basin": (1, "bath", 7.545, 2.20, .62, -90, None), "wc": (1, "bath", 9.25, 2.20, 0, 90, "hull"),
    "mara_bed": (1, "mara", 10.90, 6.23, 0, 0, "hull"), "mara_nightstand": (1, "mara", 9.92, 5.42, 0, 0, "hull"), "mara_wardrobe": (1, "mara", 7.60, 7.55, 0, -90, "hull"),
    "mara_drawers": (1, "mara", 9.10, 8.42, 0, 180, "hull"), "mara_window_chair": (1, "mara", 12.55, 8.08, 0, -150, "hull"),
    "visitor_bed": (1, "visitor", 10.74, 2.75, 0, -90, "hull"), "visitor_nightstand": (1, "visitor", 9.90, 3.57, 0, -90, "hull"), "visitor_desk": (1, "visitor", 11.35, .60, 0, 0, "hull"),
    "visitor_chair": (1, "visitor", 11.35, 1.08, 0, 180, "hull"), "visitor_drawers": (1, "visitor", 12.81, 1.57, 0, 90, "hull"),

    "keepsake_shelf": (2, "great", .44, 4.62, 1.25, -90, None), "keepsake_bottles": (2, "great", .44, 4.33, 1.28, 0, None), "bookcase": (2, "great", .50, 7.95, 0, -90, "hull"),
    "side_table": (2, "great", 2.38, 8.33, 0, 0, "hull"), "coat_pegs": (2, "great", 7.13, 6.75, .95, 90, None), "library_case": (2, "great", 7.03, 5.52, 0, 90, "hull"),
    "wall_clock": (2, "great", 7.14, 5.52, 1.45, 90, None), "reflector": (2, "great", .81, 6.20, 1.62, -90, None), "fire_irons": (2, "great", .86, 7.27, 0, 0, "hull"),
    "wool_basket": (2, "great", 2.98, 8.22, 0, 20, "hull"), "desk_things": (2, "great", 4.18, 8.47, .762, 0, None),
    "kitchen_bench": (2, "kitchen", 3.90, 3.08, 0, 180, "hull"), "food_safe": (2, "kitchen", 6.25, .60, 0, 0, "hull"), "coal_box": (2, "kitchen", .63, 1.28, 0, -90, "hull"),
    "drying_rail": (2, "kitchen", .86, 2.30, 2.10, 90, None), "barometer": (2, "hall", 9.00, 4.015, 1.35, 0, None), "cove_map": (2, "hall", 9.17, 5.065, 1.85, 180, None),
    "bath_heater": (2, "bath", 7.56, .62, 0, 0, "hull"), "basin_mirror": (2, "bath", 7.335, 2.20, 1.35, -90, None), "wc_cistern": (2, "bath", 9.47, 2.20, 1.75, 90, None),
    "towel_shelf": (2, "bath", 9.40, 3.35, 0, 90, "hull"), "bath_mat": (2, "bath", 8.62, 1.42, 0, 0, None), "mara_trunk": (2, "mara", 10.90, 7.50, 0, 0, "hull"),
    "mara_rug": (2, "mara", 12.05, 6.10, 0, 0, None), "mara_bench": (2, "mara", 12.75, 5.75, 0, 90, "hull"), "visitor_easy_chair": (2, "visitor", 12.50, 4.35, 0, 135, "hull"),
    "visitor_rug": (2, "visitor", 11.10, 3.80, 0, 0, None), "visitor_pegs": (2, "visitor", 9.76, 1.25, 1.60, -90, None),

    "mantel_things": (3, "great", .81, 5.65, 1.40, -90, None), "doormat": (3, "great", 6.00, 8.02, 0, 0, None), "blanket_": (3, "great", 3.90, 6.00, 0, 90, None),
    "plate_shelf": (3, "kitchen", 3.25, .44, 1.45, 0, None), "herb_bunches": (3, "kitchen", 4.15, .44, 1.75, 0, None), "counter_things": (3, "kitchen", 3.52, .62, .88, 0, None),
    "table_things": (3, "kitchen", 3.44, 2.55, .76, 0, None), "bath_tray": (3, "bath", 8.75, .75, .596, 0, None), "mara_drawings": (3, "mara", 9.10, 8.638, 1.20, 180, None),
    "mara_slippers": (3, "mara", 10.02, 6.55, 0, 0, None), "visitor_mirror": (3, "visitor", 13.035, 1.57, 1.25, 90, None),
}
# Things to pick up: pass, the name the game knows it by, x, y, z, turn, density.
LOOSE = {
    "stool": (1, "Prop_stool_house", 3.92, 4.97, 0, 8, 420), "kettle": (1, "House_kettle", .80, 2.50, .861, -60, 900),
    "log_a": (2, "stick_house_a", .95, 5.60, .032, 85, 520), "log_b": (2, "stick_house_b", 1.11, 5.60, .032, 95, 520), "mug_mara": (2, "House_mug_mara", 2.44, 8.28, .562, 30, 1400),
    "mug_friend": (2, "House_mug_visitor", 4.45, 2.35, .762, 0, 1400), "teapot": (2, "House_teapot", 4.18, 2.62, .762, -25, 1300), "bucket": (2, "Prop_bucket_house", 1.24, .62, 0, 0, 260),
    "book_loose": (3, "House_book_settle", 3.86, 5.62, .505, 20, 600), "mara_book": (3, "House_book_mara", 9.92, 5.40, .50, 15, 600),
    "visitor_flask": (3, "House_flask", 11.52, 3.02, .55, 80, 1500), "visitor_jar": (3, "House_jar", 9.82, 3.67, .562, 0, 1700),
}
# Where one can sit: the piece, then x, y, height in its frame, and how wide.
SEATS = {
    "settle": (0, .02, .50, 1.1), "mara_chair": (0, .05, .48, .3), "friend_chair": (0, .03, .46, .3), "boot_bench": (0, .05, .46, .7),
    "kitchen_chair_w": (0, 0, .46, .2), "kitchen_chair_e": (0, 0, .46, .2), "kitchen_bench": (0, 0, .46, 1.0), "mara_window_chair": (0, 0, .44, .2),
    "visitor_chair": (0, 0, .46, .2), "visitor_easy_chair": (0, .03, .42, .25),
}
# Light: name, x, y, height, colour, watts, flicker.
LAMPS = [
    ("house_table", 3.90, 2.45, 1.72, (1.0, .68, .28), 75, .4), ("house_visitor", 9.85, 3.46, .86, (1.0, .70, .32), 40, .2),
    ("house_hall", 9.05, 4.93, 1.42, (1.0, .65, .25), 30, .5), ("house_mara", 12.80, 5.45, 1.05, (1.0, .68, .28), 40, .5),
    ("house_bath", 9.40, 3.58, 1.50, (1.0, .70, .32), 26, .2),
]
SHARES = {}  # a lamp stands on a piece that comes in a later pass


# A shell round back and ends would fill the seat between them, and whatever lies there was pushed out of it.
AS_DRAWN = ("House_settle_back",)
# Solid as high as the cushion on it, in the piece's own frame.
PADDED = {"House_settle": .50}


def padded(o, high):
    """A plain box round a piece, up to `high`: what it is solid as. The file keeps it for that alone."""
    name = "Plain_" + o.name.removeprefix("House_").capitalize()
    if name in bpy.data.meshes:
        bpy.data.meshes.remove(bpy.data.meshes[name])
    at = [[f(c[i] for c in o.bound_box) for f in (min, max)] for i in range(3)]
    at[2][1] = high
    me = bpy.data.meshes.new(name)
    me.from_pydata([(at[0][i], at[1][j], at[2][k]) for i in (0, 1) for j in (0, 1) for k in (0, 1)], [],
                   [(0, 1, 3, 2), (4, 6, 7, 5), (0, 4, 5, 1), (2, 3, 7, 6), (0, 2, 6, 4), (1, 5, 7, 3)])
    me.use_fake_user = True
    return name


def spot(x, y, z, turn):
    return Matrix.Translation((x, y, z)) @ Matrix.Rotation(math.radians(turn), 4, "Z")


def clear():
    gone = [o for o in bpy.data.objects if o.get("made_by") == TAG]
    datas = {o.data for o in gone if o.data}
    for o in gone:
        bpy.data.objects.remove(o)
    for d in datas:
        if not d.users:
            (bpy.data.meshes if isinstance(d, bpy.types.Mesh) else bpy.data.lights).remove(d)
    print(f"cleared {len(gone)} objects of an earlier run")


def put(name, data, at, col, **tags):
    o = bpy.data.objects.new(name, data)
    o.matrix_world = HOUSE @ at
    o["made_by"] = TAG
    for key, value in tags.items():
        o[key] = value
    col.objects.link(o)
    return o


def main():
    args = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    upto = int(args[0]) if args else 3
    world, things = bpy.data.collections["World"], bpy.data.collections["Things"]
    clear()
    lantern_glass = props["lantern"](0.36)  # also makes its three materials
    made, count, rooms = [], {}, {}

    for name, (when, room, x, y, z, turn, solid) in PLACE.items():
        if when > upto:
            continue
        at = spot(x, y, z, turn)
        if room not in rooms:
            rooms[room] = Kit(room)
        k = Kit(name)
        k.soft = rooms[room].under()
        k.soft.r, k.soft.frame = k.r, at.copy()
        parts = {}
        k.part = lambda which, parts=parts, k=k: parts.setdefault(which, share(k))
        before = rooms[room].count()
        globals()[name](k)
        total = rooms[room].count() - before
        for which, q in {"": k, **parts}.items():
            if q.faces:
                label = "House_" + name.strip("_") + ("_" + which if which else "")
                made.append(put(label, q.build(label), at, world, solid="mesh" if label in AS_DRAWN else solid or "none"))
                if label in PADDED:
                    made[-1]["solid_as"] = padded(made[-1], PADDED[label])
                total += q.count()
        count[name] = total
    for name, (when, label, x, y, z, turn, density) in LOOSE.items():
        if when <= upto:
            k = Kit(name)
            globals()[name](k)
            made.append(put(label, k.build(label), spot(x, y, z, turn), world, solid="loose", density=density))
            count[name] = k.count()

    # Lamps. The two lanterns hang; the two on tables stand on their feet.
    chain = rooms["kitchen"].under((3.90, 2.45, 0))
    table_chain(chain)
    for name, me, x, y, z in (("House_lamp_table", lantern_glass, 3.90, 2.45, 1.72 + 0.70 * 0.36), ("House_lamp_hall", props["lantern"](0.30), 9.05, 4.93, 1.42 + 0.70 * 0.30)):
        made.append(put(name, me, spot(x, y, z, 0 if "table" in name else 90), world, solid="none"))
        count[name] = sum(len(p.vertices) - 2 for p in me.polygons)
    for room, x, y, z in (("visitor", 9.85, 3.46, 0.56), ("mara", 12.80, 5.45, 0.75), ("bath", 9.40, 3.58, 1.197)):
        oil_lamp(rooms[room].under((x, y, z)))
        made.append(put(f"House_lampglass_{room}", chimney_glass(), spot(x, y, z, 0), world, solid="none"))
        count["lamp_" + room] = 560
    for name, x, y, z, color, watts, flicker in LAMPS:
        light = bpy.data.lights.new(name, "POINT")
        light.color, light.energy, light.shadow_soft_size = color, watts, 0.03
        put(name, light, spot(x, y, z, 0), things, kind="light", flicker=flicker)

    if "finds" in globals():
        finds(rooms, upto)
    for room, k in rooms.items():
        label = f"House_{room}_things"
        middle = Vector([sum(p[i] for p in k.points) / len(k.points) for i in range(3)])
        k.points = [p - middle for p in k.points]
        made.append(put(label, k.build(label), Matrix.Translation(middle), world, solid="none"))

    seats = 0
    for name, (sx, sy, sz, wide) in SEATS.items():
        if name in PLACE and PLACE[name][0] <= upto:
            _, _, x, y, z, turn, _ = PLACE[name]
            put(f"House_seat_{name}", None, spot(x, y, z, turn) @ Matrix.Translation((sx, sy, sz)), things, kind="seat", wide=wide).empty_display_size = 0.3
            seats += 1

    bpy.context.view_layer.update()
    wood = {"PBR_DockPlanks", "PBR_DarkTimber"}
    planks = sum(grain(o.data, wood) for o in made)
    house = [o for o in bpy.data.objects if o.type == "MESH" and (o.get("made_by") in (TAG, "station") or o.name == "Ground") and not o.hide_render]
    print(f"shaded {shade(house)} shapes, grain on {planks} boards")

    tris = sum(sum(len(p.vertices) - 2 for p in o.data.polygons) for o in made)
    for name, n in sorted(count.items(), key=lambda q: -q[1])[:60]:
        print(f"  {name:22}{n:7}")
    print(f"FURNITURE pass {upto}: {tris} triangles, {len(made)} objects, {len(count)} pieces, {seats} seats")
    bpy.context.preferences.filepaths.save_version = 0
    bpy.ops.wm.save_mainfile(compress=True)


def share(k):
    """A second solid part of the same piece."""
    q = Kit("part")
    q.r = k.r
    return q


try:
    main()
except Exception:
    traceback.print_exc()
    print("PROBLEM: the furniture was not finished, and nothing was saved")
    sys.stdout.flush()
    os._exit(1)
