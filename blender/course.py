"""Note 60: the pieces of the course in the clearing, of pine trunks, rock and rope. Measures: docs/plans/course.txt.

    scripts/rhea-blender blender/course.py --name "Course" --to <folder> --with blender/lib --look blender/course_look.py --as NAME -- [quick]

Each piece is an object of its own, named as in src/world/course.rs. Its origin is on the ground at the first point of its
line; x along the runner's way, z up, and +y is the runner's left (in the game y is up and +z the runner's right).
The outlines are those of the plain blocks, which stay as what one bumps into: only bark and roughness stand out of them.
Bark's colours are no colours: red how stout, blue which bark (0 pine), alpha how far it sways (0)."""
import math, pathlib, sys
import bpy
import numpy as np
from mathutils import Matrix, Vector, noise

HERE = pathlib.Path(__file__).resolve().parent
sys.path[:0] = [str(HERE / "lib"), str(pathlib.Path.cwd() / "lib")]
import shade as shading
from grain import grain
from slim import slim

words = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else ["out"]
OUT, QUICK = pathlib.Path(words[0]).resolve(), "quick" in words
OUT.mkdir(parents=True, exist_ok=True)
bpy.ops.wm.read_factory_settings(use_empty=True)
scene = bpy.context.scene
SIDES, STEP = 14, 0.16  # twice as fine showed nothing and cost 150,000 triangles
FINE = 0.13 if QUICK else 0.10  # how close the points of rock lie


def material(name, rgb, rough=0.9, metal=0.0):
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    b = next(n for n in m.node_tree.nodes if n.type == "BSDF_PRINCIPLED")
    b.inputs["Base Color"].default_value = (*rgb, 1)
    b.inputs["Roughness"].default_value, b.inputs["Metallic"].default_value = rough, metal
    return m


MADE = {"Bark": material("Bark", (0.17, 0.115, 0.08)), "Paint": material("Paint", (1, 1, 1), 0.85), "Rock": material("Rock", (0.24, 0.23, 0.21)),
        "PBR_DockPlanks": material("PBR_DockPlanks", (0.225, 0.17, 0.122), 0.88), "Course_Brass": material("Course_Brass", (1, 1, 1), 0.36, 1.0)}
smooth = lambda a, b, x: (lambda t: t * t * (3 - 2 * t))(np.clip((np.asarray(x, float) - a) / (b - a), 0, 1))


def rough(p, size, seed=0.0, octaves=3):
    """Between -1 and 1, at every point."""
    off = Vector((seed * 7.31, seed * 3.17 + 11, seed * 1.93 + 5))
    return np.array([sum(noise.noise(Vector(q) / size * 2**k + off * (k + 1)) * 0.5**k for k in range(octaves)) for q in np.asarray(p, float)])


class Piece:
    def __init__(self, name):
        self.name, self.p, self.f, self.uv, self.c, self.m, self.slots, self.n = name, [], [], [], [], [], [], 0

    def add(self, points, faces, kind, colour=(1, 1, 1), uv=None, alpha=1.0):
        points = np.asarray(points, float)
        k = len(points)
        if kind not in self.slots:
            self.slots.append(kind)
        self.p.append(points)
        self.f += [tuple(int(i) + self.n for i in f) for f in faces]
        self.m += [self.slots.index(kind)] * len(faces)
        self.uv.append(np.zeros((k, 2)) if uv is None else np.asarray(uv, float))
        self.c.append(np.concatenate([np.asarray(colour, float).reshape(-1, 3) * np.ones((k, 1)), np.full((k, 1), alpha)], 1))
        self.n += k

    def done(self):
        me = bpy.data.meshes.new(self.name)
        me.from_pydata(np.concatenate(self.p).tolist(), [], self.f)
        for s in self.slots:
            me.materials.append(MADE[s])
        me.polygons.foreach_set("material_index", self.m)
        me.polygons.foreach_set("use_smooth", [True] * len(me.polygons))
        at = np.zeros(len(me.loops), np.int32)
        me.loops.foreach_get("vertex_index", at)
        me.uv_layers.new(name="UVMap").data.foreach_set("uv", np.concatenate(self.uv)[at].astype(np.float32).ravel())
        me.color_attributes.new("Color", "FLOAT_COLOR", "POINT").data.foreach_set("color", np.concatenate(self.c).astype(np.float32).ravel())
        me.color_attributes.active_color = me.color_attributes[0]
        me.validate()
        o = bpy.data.objects.new(self.name, me)
        scene.collection.objects.link(o)
        return o


def net(rows, cols):
    a = np.arange(rows * cols).reshape(rows, cols)
    return np.stack([a[:-1, :-1], a[:-1, 1:], a[1:, 1:], a[1:, :-1]], -1).reshape(-1, 4)


def frame(a, b):
    way = (b - a) / np.linalg.norm(b - a)
    side = np.cross(way, (0, 0, 1) if abs(way[2]) < 0.9 else (1, 0, 0))
    side /= np.linalg.norm(side)
    return way, side, np.cross(way, side)


PALE, GREY = np.array([0.36, 0.245, 0.135]), np.array([0.25, 0.205, 0.155])


def sawn(piece, middle, way, side, up, reach, seed):
    """An end cut with a saw: rings, a crack or two from the heart, darker where the weather gets in."""
    rings, sides = (5 if QUICK else 9), len(reach)
    r = np.random.default_rng(seed)
    a = np.arange(sides) / sides * 2 * np.pi
    points, tint = [middle], [PALE * 0.55]
    crack = r.uniform(0, 6.28)
    for k in range(1, rings + 1):
        t = k / rings
        d = reach * t
        points += list(middle + np.outer(np.cos(a) * d, side) + np.outer(np.sin(a) * d, up) - way * 0.004 * t**6)
        ring = 0.86 + 0.14 * (k % 2)
        split = np.exp(-((np.angle(np.exp(1j * (a - crack)))) / 0.17) ** 2) * smooth(1.05, 0.2, t)
        tint += [(PALE * (1 - 0.35 * t) + GREY * 0.35 * t) * ring * (1 - 0.6 * s) * (0.7 if k == rings else 1) for s in split]
    faces = [(0, 1 + i, 1 + (i + 1) % sides) for i in range(sides)]
    for k in range(rings - 1):
        o = 1 + k * sides
        faces += [(o + i, o + sides + i, o + sides + (i + 1) % sides, o + (i + 1) % sides) for i in range(sides)]
    piece.add(points, faces, "Paint", tint)


def trunk(piece, a, b, r0, r1=None, seed=0, bare=None, ends=(True, True), sides=None, bow=0.012, step=None):
    """A pine trunk. `bare`: where the bark is off, a function of (how far along in metres, upwards -1 to 1) from 0 to 1."""
    a, b, r1, sides = np.array(a, float), np.array(b, float), r1 or r0, sides or (SIDES if bare is None else 2 * SIDES)
    step = step or (STEP if bare is None else 0.035)  # the edge of the bark is torn, and needs the points for it
    long = np.linalg.norm(b - a)
    way, side, up = frame(a, b)
    rows = max(4, int(long / step) + 1)
    k = np.linspace(0, 1, rows)
    ang = np.arange(sides + 1) / sides * 2 * np.pi
    line = a + np.outer(k, b - a) + np.outer(np.sin(np.pi * k) * bow * np.sin(k * 4.3 + seed), side)
    base = r0 + (r1 - r0) * k
    knobs = np.random.default_rng(seed + 100)
    knots = [(knobs.uniform(0.08, 0.92) * long, knobs.uniform(0, 6.28), knobs.uniform(0.6, 1.0)) for _ in range(int(long * 1.7) + 1)]
    g, h = np.meshgrid(np.arange(rows), ang, indexing="ij")
    spot = np.stack([np.cos(h) * 1.0, np.sin(h) * 1.0, k[g] * long * 1.4], -1).reshape(-1, 3)
    lumps = rough(spot, 0.9, seed).reshape(rows, -1)
    plate = np.abs(rough(spot * (3.2, 3.2, 1.6), 1.0, seed + 3)).reshape(rows, -1)
    grow = lumps * 0.045 - plate * 0.055
    for at, w, big in knots:
        grow += 0.11 * big * np.exp(-(((k[g] * long - at) / 0.05) ** 2) - (np.angle(np.exp(1j * (h - w))) * base[g] / 0.045) ** 2)
    off = np.zeros_like(grow)
    if bare is not None:
        facing = np.cos(h)[..., None] * side + np.sin(h)[..., None] * up
        off = np.clip(bare(k[g] * long, facing[..., 2]) + rough(spot * (2.2, 2.2, 1.3), 1.0, seed + 5).reshape(rows, -1) * 0.55 + rough(spot * (6, 6, 3.0), 1.0, seed + 6).reshape(rows, -1) * 0.35, 0, 1) if bare is not None else off
    out = base[g] * (0.985 + grow * (1 - 0.75 * off)) - 0.009 * smooth(0.35, 0.65, off)
    points = (line[g] + (np.cos(h) * out)[..., None] * side + (np.sin(h) * out)[..., None] * up).reshape(-1, 3)
    points = points.reshape(rows, sides + 1, 3)
    points[:, -1] = points[:, 0]
    points = points.reshape(-1, 3)
    uv = np.stack([h / (2 * np.pi) * round(2 * np.pi * r0 * 11) / 11 + seed * 1.7, k[g] * long + seed * 0.61], -1).reshape(-1, 2)
    faces = net(rows, sides + 1)
    if bare is not None:  # in halves, or the torn edge goes in square steps
        faces = np.concatenate([faces[:, [0, 1, 2]], faces[:, [0, 2, 3]]])
    stout = np.zeros((len(points), 3)); stout[:, 0] = 0.62
    if bare is None:
        piece.add(points, faces, "Bark", stout, uv, 0.0)
    else:
        grainy = rough(spot * (9, 9, 0.55), 1.0, seed + 8)
        wood = GREY * (1.05 + 0.32 * grainy[:, None]) + (PALE - GREY) * smooth(0.6, 1.0, off.reshape(-1))[:, None] * 0.55
        for at, w, big in knots:
            wood *= 1 - 0.55 * np.exp(-(((k[g] * long - at) / 0.03) ** 2) - (np.angle(np.exp(1j * (h - w))) * base[g] / 0.03) ** 2).reshape(-1)[:, None]
        # Cut along the line where the bark is torn, through the faces.
        have, level, cut, sides_ = np.concatenate([points, uv, wood], 1), off.reshape(-1) - 0.5, {}, ([], [])
        more = []

        def between(i, j):
            key = (min(i, j), max(i, j))
            if key not in cut:
                t = level[key[0]] / (level[key[0]] - level[key[1]])
                cut[key] = len(have) + len(more); more.append(have[key[0]] * (1 - t) + have[key[1]] * t)
            return cut[key]

        for f in faces:
            for which, inside in ((0, level[f] <= 0), (1, level[f] > 0)):
                ring = []
                for q in range(3):
                    i, j = f[q], f[(q + 1) % 3]
                    if inside[q]:
                        ring.append(i)
                    if inside[q] != inside[(q + 1) % 3]:
                        ring.append(between(i, j))
                if len(ring) > 2:
                    sides_[which].append(ring)
        if more:
            have = np.concatenate([have, more])
        stout = np.zeros((len(have), 3)); stout[:, 0] = 0.62
        piece.add(have[:, :3], sides_[0], "Bark", stout, have[:, 3:5], 0.0)
        piece.add(have[:, :3], sides_[1], "Paint", have[:, 5:])
    for end, here, sign in ((ends[0], 0, -1), (ends[1], rows - 1, 1)):
        if end:
            sawn(piece, line[here] + way * sign * 0.002, way * sign, side, up, out[here, :-1] * 1.0, seed + here)
    return line


def rope(piece, line, r=0.014, tint=(0.33, 0.255, 0.155), every=None):
    """Laid of three strands."""
    line = np.asarray(line, float)
    far = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(line, axis=0), axis=1))])
    n, sides = max(4, int(far[-1] / (every or (0.05 if QUICK else 0.035)))), 7 if every else 9
    even = np.linspace(0, far[-1], n)
    line = np.stack([np.interp(even, far, line[:, i]) for i in range(3)], -1)
    ahead = np.gradient(line, axis=0)
    ahead /= np.linalg.norm(ahead, axis=1, keepdims=True) + 1e-9
    side = np.cross(ahead[0], (0, 0, 1) if abs(ahead[0][2]) < 0.9 else (1, 0, 0))
    a = np.arange(sides + 1) / sides * 2 * np.pi
    points, dark = [], []
    for k in range(n):
        side = side - ahead[k] * side.dot(ahead[k])
        side /= np.linalg.norm(side) + 1e-9
        wave = np.abs(np.cos((a * 3 + even[k] / (r * 11) * 2 * np.pi) / 2))
        d = r * (0.80 + 0.26 * wave)
        points.append(line[k] + np.outer(np.cos(a) * d, side) + np.outer(np.sin(a) * d, np.cross(ahead[k], side)))
        dark.append(0.45 + 0.65 * wave)
    piece.add(np.concatenate(points), net(n, sides + 1), "Paint", np.concatenate(dark)[:, None] * np.array(tint))


def wound(piece, middle, way, radius, turns, r=0.012, start=0.0):
    way = np.array(way, float) / np.linalg.norm(way)
    _, side, up = frame(np.zeros(3), way)
    t = np.linspace(0, turns, int(turns * 22))
    rope(piece, np.array(middle) + np.outer(np.cos(t * 6.283 + start) * (radius + r * 0.7), side) + np.outer(np.sin(t * 6.283 + start) * (radius + r * 0.7), up) + np.outer((t - turns / 2) * r * 2.05, way), r)


def lashed(piece, at, one, two, r, seed=0):
    """A trunk tied to its post: turns over it on both slants, and round between."""
    one, two = (np.array(v, float) / np.linalg.norm(v) for v in (one, two))
    for sign in (1, -1):
        wound(piece, at, one + two * 0.42 * sign, r * 1.05, 3.6, 0.011, seed)


def rock(piece, size, foot, seed, flat=0.0, round_=0.18, lumps=0.10, joints=0.05, fine=None, at=(0, 0, 0)):
    """A stone filling the box `size` from `foot` up: worn round at its edges, broken along its beds. `flat`: how even the long sides stay."""
    size, fine = np.array(size, float), fine or FINE
    half, points, faces, first = size / 2, [], [], 0
    for axis in range(3):
        u, v = [i for i in range(3) if i != axis]
        nu, nv = (max(5, int(size[i] / fine)) for i in (u, v))
        for sign in (-1, 1):
            if axis == 2 and sign < 0:
                continue  # its underside is in the ground
            a, b = np.meshgrid(np.linspace(-1, 1, nu), np.linspace(-1, 1, nv), indexing="ij")
            q = np.zeros((nu * nv, 3))
            q[:, axis], q[:, u], q[:, v] = sign, a.ravel(), b.ravel()
            points.append(q)
            f = net(nu, nv)
            faces.append((f if (sign > 0) != (axis == 1) else f[:, ::-1]) + first)
            first += nu * nv
    q, faces = np.concatenate(points), np.concatenate(faces)
    p = q * half
    # Rounded: from the nearest point of a smaller box outwards.
    r = min(round_, half.min() * 0.98)
    inner = np.clip(p, -(half - r), half - r)
    d = p - inner
    far = np.linalg.norm(d, axis=1, keepdims=True)
    n = d / np.maximum(far, 1e-6)
    p = inner + n * r
    low = np.abs(p[:, 2] + half[2]) / size[2]
    world = p + np.array([0, 0, seed * 3.0])
    push = lumps * rough(world, 1.1, seed) + lumps * 0.35 * rough(world, 0.33, seed + 1)
    bed = world[:, 2] + 0.10 * world[:, 0] + 0.13 * rough(world, 1.4, seed + 2)
    shelf = np.array([noise.cell(Vector((math.floor(z * 1.9), seed, math.floor(x * 0.55 + 0.4 * math.floor(z * 1.9))))) for z, x in zip(bed, world[:, 0])])
    seam = np.minimum(np.mod(bed * 1.9, 1), 1 - np.mod(bed * 1.9, 1))
    push += joints * (shelf * 0.6 - 1.1 * np.exp(-((seam / 0.055) ** 2)))
    face = smooth(0.75, 0.98, np.abs(n[:, 1])) * flat  # the sides one runs along
    push = push * (1 - face * 0.80) - 0.015
    p = p + n * push[:, None]
    p[:, 2] += half[2] + foot
    piece.add(p + np.array(at), faces, "Rock", (0.5, 0.5, 1.0))  # blue: painted.wesl gives them one grey, no blots


def weld(o, near=0.002):
    import bmesh
    b = bmesh.new(); b.from_mesh(o.data)
    bmesh.ops.remove_doubles(b, verts=b.verts, dist=near)
    bmesh.ops.recalc_face_normals(b, faces=b.faces)
    b.to_mesh(o.data); b.free()


all_ = {}


def piece(name):
    all_[name] = Piece(name)
    return all_[name]


worn_top = lambda a, b: (lambda s, z: smooth(0.05, 0.6, z) * smooth(a - 0.35, a, s) * smooth(b + 0.35, b, s) * 1.15)
IN = -0.35  # how deep posts go
print("STEP 1 of 5: trunks", flush=True)
for k in (1, 2):
    q = piece(f"Course_Start_{k}")
    trunk(q, (0, 0, IN), (0, 0, 2.6), 0.13, 0.11, 10 + k, lambda s, z: smooth(2.45, 2.7, s) * 1.2, (False, True))
    wound(q, (0, 0, 2.28 if k == 1 else 1.96 + 0.32 - 0.32), (0, 0, 1), 0.114, 4.5, 0.013)
q = piece("Course_Rope")  # from the first post to the second, which stands 32 cm higher
t = np.linspace(0, 1, 60)
rope(q, np.stack([0.118 * np.ones(60), -3.10 * t, 2.28 + (1.96 + 0.32 - 2.28) * t - 0.20 * 4 * t * (1 - t)], -1), 0.013)

q = piece("Course_Vault")
trunk(q, (0, 0, 0.70), (0, -3.2, 0.70), 0.222, 0.215, 21, worn_top(0.75, 2.45))
for k, y in enumerate((-0.4, -2.8)):
    trunk(q, (0, y, IN), (0, y, 0.52), 0.115, 0.11, 23 + k, None, (False, False))
    lashed(q, (0, y, 0.62), (0, 1, 0), (0, 0, 1), 0.232, k)

q = piece("Course_Low")
trunk(q, (0, 0.12, 1.43), (0, -3.32, 1.43), 0.182, 0.172, 31)
for k, y in enumerate((0, -3.2)):
    trunk(q, (0, y, IN), (0, y, 1.30), 0.115, 0.105, 33 + k, None, (False, False))
    lashed(q, (0, y, 1.40), (0, 1, 0), (0, 0, 1), 0.190, k)

# On the level ground below the hill, where one still runs after the leap: claude-7's walk of 27 December. Its ends lie at
# x z -113.82 71.10 and -114.54 67.16; the ground is 0.49 m lower on the right, the trunk 0.36.
q = piece("Course_Slide")
trunk(q, (0, 0.12, 1.49 + 0.011), (0, -4.12, 1.13 - 0.011), 0.205, 0.193, 41)
for k, (y, ground_, axis_) in enumerate(((0, 0, 1.49), (-4.0, -0.49, 1.13))):
    trunk(q, (0, y, IN - 0.2 + ground_), (0, y, axis_ - 0.15), 0.115, 0.105, 43 + k, None, (False, False))
    lashed(q, (0, y, axis_ - 0.03), (0, 1, -0.09), (0, 0, 1), 0.211, k)


def fence(q, x0, x1, y0, y1, top, foot, seed, tops=False, r=0.118):
    """Upright trunks side by side round a block; their outer sides are its walls."""
    rng, count = np.random.default_rng(seed), 0
    around = []
    for (a, b) in (((x0 + r, y0 + r), (x1 - r, y0 + r)), ((x1 - r, y0 + r), (x1 - r, y1 - r)), ((x1 - r, y1 - r), (x0 + r, y1 - r)), ((x0 + r, y1 - r), (x0 + r, y0 + r))):
        a, b = np.array(a), np.array(b)
        n = max(1, round(np.linalg.norm(b - a) / (2 * r * 0.98)))
        around += [a + (b - a) * i / n for i in range(n)]
    for i, (x, y) in enumerate(around):
        wide = r * rng.uniform(0.93, 1.03)
        high = top - (rng.uniform(0.0, 0.035) if tops else 0)
        trunk(q, (x, y, foot(x) if callable(foot) else foot), (x, y, high), wide * 1.02, wide * 0.96, seed * 100 + i, None, (False, tops), sides=10, bow=0.004, step=0.2)
    return around


def belt(q, x0, x1, y0, y1, z, r=0.016, turns=2):
    """Rope round the whole of it."""
    c = 0.10
    for k in range(turns):
        line = []
        for cx, cy, a0 in ((x1 - c, y1 - c, 0), (x0 + c, y1 - c, 90), (x0 + c, y0 + c, 180), (x1 - c, y0 + c, 270)):
            for a in np.radians(np.linspace(a0, a0 + 90, 7)):
                line.append((cx + math.cos(a) * (c + r * 0.6), cy + math.sin(a) * (c + r * 0.6), z + k * r * 2.1 + 0.006 * math.sin(a * 3 + k)))
        rope(q, line + line[:1], r, every=0.05)


def deck(name, long, top, foot, seed):
    q = piece(name)
    fence(q, 0.02, long - 0.02, -1.68, 1.68, top - 0.075, foot, seed)
    for z in (top - 0.42, top - 1.75):
        belt(q, 0.02, long - 0.02, -1.68, 1.68, z)
    # The floor: split trunks, flat side up, across; the first and last are whole, to hold on to.
    rng, wide = np.random.default_rng(seed + 1), 0.205
    n = round((long - 0.30) / wide)
    for x in (0.085, long - 0.085):
        trunk(q, (x, 1.74, top - 0.086), (x, -1.74, top - 0.086), 0.088, 0.085, seed + int(x * 10) + 60, lambda s, z: smooth(-0.1, 0.5, z) * 1.2)
    for i in range(n):
        x, w = 0.17 + (long - 0.34) * (i + 0.5) / n, (long - 0.34) / n - 0.007
        z, y0, y1 = top - rng.uniform(0.0, 0.009), 1.70 + rng.uniform(-0.03, 0.03), -1.70 + rng.uniform(-0.03, 0.03)
        ring = [(-0.5, -0.004), (-0.46, 0.0), (0.0, 0.002), (0.46, 0.0), (0.5, -0.004), (0.44, -0.05), (0.2, -0.085), (-0.2, -0.085), (-0.44, -0.05)]
        rows = 5 if QUICK else 6
        pts = [(x + a * w * (1 + 0.012 * math.sin(k * 1.9 + i)), y0 + (y1 - y0) * k / (rows - 1), z + b + 0.003 * math.sin(k * 1.3 + i * 2)) for k in range(rows) for a, b in ring]
        m = len(ring)
        f = [(k * m + j, (k + 1) * m + j, (k + 1) * m + (j + 1) % m, k * m + (j + 1) % m) for k in range(rows - 1) for j in range(m)]
        q.add(pts, f + [tuple(range(m)), tuple(range((rows - 1) * m, rows * m))[::-1]], "PBR_DockPlanks", np.full(3, rng.uniform(0.82, 1.08)))


print("STEP 2 of 5: decks and steps", flush=True)
deck("Course_Deck_1", 3.0, 2.60, -0.35, 7)
deck("Course_Deck_2", 2.5, 2.52, lambda x: -0.45 - 0.25 * x, 8)
for k, (long, high) in enumerate(((0.81, 0.65), (0.81, 1.30), (1.12, 1.95)), 1):
    q = piece(f"Course_Step_{k}")
    fence(q, 0.0, long, -0.5, 0.5, high, -0.30, 50 + k, tops=True)
    r = 0.118
    for i, x in enumerate(np.arange(3 * r, long - 2.4 * r, 2 * r)):  # those in the middle: only their tops are seen
        for j, y in enumerate(np.arange(-0.5 + 3 * r, 0.5 - 2.4 * r, 2 * r)):
            trunk(q, (x, y, high - 0.30), (x, y, high - 0.01 * ((i + j) % 3)), r * 1.0, r, 900 + k * 40 + i * 7 + j, None, (False, True), sides=10, bow=0)
    belt(q, 0.0, long, -0.5, 0.5, high - 0.22, 0.011, 2)

print("STEP 3 of 5: rock", flush=True)
rock(piece("Course_Wall_Right"), (6.0, 0.5, 3.75), -0.35, 1, flat=1.0, round_=0.16, lumps=0.13, joints=0.045, at=(3.0, 0, 0))
rock(piece("Course_Wall_Left"), (6.5, 0.5, 3.75), -0.35, 2, flat=1.0, round_=0.16, lumps=0.13, joints=0.045, at=(3.25, 0, 0))
rock(piece("Course_Rock"), (1.62, 1.62, 3.0), -0.40, 3, round_=0.62, lumps=0.20, joints=0.07)
for k, r in enumerate((0.45, 0.50, 0.40, 0.50, 0.42), 1):
    rock(piece(f"Course_Boulder_{k}"), (2.1 * r, 1.95 * r, 1.45 * r), -0.45 * r, 10 + k, round_=0.62 * r, lumps=0.13, joints=0.03, fine=FINE * 0.8)

print("STEP 4 of 5: the bell", flush=True)
q = piece("Course_Bell_Post")
trunk(q, (0, 0, IN), (0, 0, 2.2), 0.095, 0.08, 71, lambda s, z: smooth(2.05, 2.35, s) * 1.2, (False, True))
trunk(q, (0, 0.16, 2.0), (0, -0.62, 2.0), 0.048, 0.042, 72, lambda s, z: np.ones_like(s), sides=12, bow=0)
trunk(q, (0, -0.05, 1.62), (0, -0.40, 1.985), 0.034, 0.032, 73, lambda s, z: np.ones_like(s), (False, False), sides=10, bow=0)
lashed(q, (0, 0, 2.0), (0, 0, 1), (0, 1, 0), 0.090, 1)
wound(q, (0, -0.47, 2.0), (0, 1, 0), 0.046, 3.2, 0.009)
q = piece("Course_Bell")  # origin where it hangs: it can swing about it. In the game at (0, 1.945, 0.47) from the post's foot
prof = [(0.0, -0.030), (0.030, -0.031), (0.055, -0.040), (0.070, -0.060), (0.076, -0.095), (0.080, -0.150), (0.090, -0.200), (0.110, -0.242), (0.132, -0.268), (0.137, -0.278), (0.133, -0.286),
        (0.122, -0.280), (0.100, -0.235), (0.080, -0.195), (0.070, -0.145), (0.064, -0.090), (0.045, -0.055), (0.0, -0.048)]
far = np.concatenate([[0], np.cumsum(np.hypot(*np.diff(np.array(prof), axis=0).T))])
s = np.linspace(0, far[-1], 36 if QUICK else 60)
R, Z = np.interp(s, far, [a for a, _ in prof]), np.interp(s, far, [b for _, b in prof])
R = R + 0.0022 * sum(np.exp(-(((Z + z) / 0.0035) ** 2)) for z in (0.105, 0.113, 0.225)) * (s < far[9])
A = np.arange(49) / 48 * 2 * np.pi
pts = np.stack([np.outer(R, np.cos(A)), np.outer(R, np.sin(A)), np.outer(Z, np.ones(49))], -1).reshape(-1, 3)
green = smooth(0.05, 0.55, rough(pts * (1, 1, 0.5), 0.06, 4) + 0.5 * smooth(-0.10, -0.04, pts[:, 2]))[:, None]
inner = np.repeat(s > far[10], 49)[:, None]
q.add(pts, net(len(s), 49)[:, ::-1], "Course_Brass", (np.array([0.62, 0.42, 0.17]) * (1 - green * 0.6) + np.array([0.12, 0.27, 0.20]) * green * 0.6) * np.where(inner, 0.35, 1.0))
a = np.linspace(-0.6, np.pi + 0.6, 26)
rope(q, np.stack([np.zeros(26), 0.024 * np.cos(a), -0.018 + 0.030 * np.sin(a)], -1), 0.008, (0.20, 0.16, 0.11))
rope(q, [(0, 0, -0.05), (0.004, 0, -0.15), (0, 0, -0.25)], 0.007, (0.10, 0.08, 0.06))
rope(q, np.array([(0, 0, -0.27), (0.004, 0.003, -0.36), (-0.003, 0, -0.46), (0.003, 0, -0.56)]), 0.011)
for z, w in ((-0.265, 0.024), (-0.57, 0.021)):  # the clapper, and the knot one takes hold of
    u, v = np.meshgrid(np.linspace(-np.pi / 2, np.pi / 2, 9), np.arange(13) / 12 * 2 * np.pi, indexing="ij")
    q.add(np.stack([np.cos(u) * np.cos(v) * w, np.cos(u) * np.sin(v) * w, z + np.sin(u) * w * 1.15], -1).reshape(-1, 3), net(9, 13), "Course_Brass" if w > 0.022 else "Paint", (0.20, 0.13, 0.06) if w > 0.022 else (0.27, 0.21, 0.13))

q = piece("Course_Board")  # the frame of the two boards with the times; course_time.rs hangs the screen in it: its middle 1.50 up
for k, y in enumerate((0.655, -0.655)):
    trunk(q, (0.01, y, IN), (0, y * 0.995, 2.02 + 0.05 * k), 0.068, 0.058, 81 + k, lambda s, z: smooth(2.15, 2.40, s) * 1.2, (False, True))
for k, (z, over) in enumerate(((1.852, 0.13), (1.148, 0.10))):
    trunk(q, (-0.012, 0.655 + over, z), (-0.012, -0.655 - over * 0.8, z + 0.012), 0.046, 0.041, 84 + k, lambda s, z: smooth(-0.6, 0.4, z) * 1.1, sides=20, bow=0.004)
    for j, y in enumerate((0.655, -0.655)):
        lashed(q, (-0.004, y, z), (0, 0, 1), (0, 1, 0), 0.068, 2 * k + j)

print("STEP 5 of 5: shade and file", flush=True)
objects = {n: p.done() for n, p in all_.items()}
for n, o in objects.items():
    if "Rock" in all_[n].slots:
        weld(o)
    grain(o.data, {"PBR_DockPlanks"})
# In their places, for shade and pictures; the runner starts at x 0.
PLACE = {"Course_Start_1": (0, 1.55, 0), "Course_Start_2": (0, -1.55, 0.32), "Course_Rope": (0, 1.55, 0), "Course_Vault": (5, 1.6, 0), "Course_Low": (9, 1.6, 0), "Course_Wall_Right": (12, -1.75, 0), "Course_Wall_Left": (16.5, 1.75, 0),
         "Course_Boulder_1": (14, 0.5, 0), "Course_Boulder_2": (16, -0.4, 0), "Course_Boulder_3": (18.2, 0.4, 0), "Course_Boulder_4": (20, -0.5, 0), "Course_Boulder_5": (21.8, 0.3, 0), "Course_Deck_1": (25.5, 0, 0),
         "Course_Step_1": (23.15, -2.4, 0), "Course_Step_2": (23.96, -2.4, 0), "Course_Step_3": (24.78, -2.4, 0), "Course_Rock": (25.3, 3.2, 0), "Course_Deck_2": (33, 0, -0.32), "Course_Slide": (51.0, 2, -4.28), "Course_Bell_Post": (57, 0, -4.61), "Course_Board": (62, 0, -4.61), "Course_Bell": (57, -0.47, -4.61 + 1.945)}
assert set(PLACE) == set(objects), set(PLACE) ^ set(objects)
for n, at in PLACE.items():
    objects[n].location = at
bpy.context.view_layer.update()
shading.FAR = 2.5
print("shaded", shading.shade(list(objects.values())), "shapes")
total = 0
for n, o in objects.items():
    me = o.data
    for i, m in enumerate(me.materials):
        if m.name == "Bark":  # there the fourth number is how far it sways
            own = {v for f in me.polygons if f.material_index == i for v in f.vertices}
            for v in own:
                c = me.color_attributes[0].data[v]
                c.color = (*c.color[:3], 0.0)
    me.calc_loop_triangles()
    P = np.array([v.co for v in me.vertices])
    total += len(me.loop_triangles)
    print(f"{n:20} {len(me.loop_triangles):6} triangles  x {P[:, 0].min():.2f} {P[:, 0].max():.2f}  y {P[:, 1].min():.2f} {P[:, 1].max():.2f}  z {P[:, 2].min():.2f} {P[:, 2].max():.2f}", [m.name for m in me.materials])
print("triangles", total)
for o in objects.values():
    o.location = (0, 0, 0)
    o.select_set(True)
bpy.ops.export_scene.gltf(filepath=str(OUT / "course.glb"), export_format="GLB", use_selection=True, export_yup=True, export_texcoords=True, export_normals=True, export_materials="EXPORT",
                          export_vertex_color="ACTIVE", export_active_vertex_color_when_no_material=True, export_all_vertex_colors=False, export_animations=False)
slim(str(OUT / "course.glb"))
print(f"course.glb {(OUT / 'course.glb').stat().st_size / 1e6:.1f} MB")
for n, at in PLACE.items():
    objects[n].location = at
bpy.ops.wm.save_as_mainfile(filepath=str(OUT / "course.blend"), compress=True)
