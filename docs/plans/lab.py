"""Note 68, a plan and nothing more: three looks for a laboratory beside the redwoods, drawn at its real place. Nothing here goes into the game.
    scripts/rhea-blender docs/plans/lab.py --name "Lab plan" --to <folder> --from kit.blend --with ground.npz --no-pictures --as NAME -- [quick] [1 2 3] [out in]
kit.blend and ground.npz: the island's own ground (0.5 m) and its trees by its own rule (trees_at.py)."""
import math, pathlib, sys
import bpy
import numpy as np
from mathutils import Matrix, Vector, noise

words = sys.argv[sys.argv.index("--") + 1:]
OUT, QUICK = pathlib.Path(words[0]).resolve(), "quick" in words
OUT.mkdir(parents=True, exist_ok=True)
WHICH = [int(w) for w in words if w in "123"] or [1, 2, 3]
VIEWS = ("in",) if "in" in words else ("out", "in")  # "out" is always among the words: the folder
scene = bpy.context.scene
G = np.load(next(p for p in (pathlib.Path.cwd() / "ground.npz", pathlib.Path(__file__).resolve().parent / "ground.npz") if p.exists()))
rng = np.random.default_rng(68)
KIT = {o.name: o for o in scene.objects}
for o in KIT.values():
    o.hide_render = True


def high(x, y):
    i, j = (np.asarray(x) - G["X"][0]) * 2, (-np.asarray(y) - G["Z"][0]) * 2
    a, b = np.clip(i.astype(int), 0, len(G["X"]) - 2), np.clip(j.astype(int), 0, len(G["Z"]) - 2)
    u, v, H = i - a, j - b, G["H"]
    return (H[a, b] * (1 - u) + H[a + 1, b] * u) * (1 - v) + (H[a, b + 1] * (1 - u) + H[a + 1, b + 1] * u) * v


# ---- paints ----
def look(name, rgb, rough=0.8, metal=0.0, glow=0.0, glass=False, grain=None):
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    n, l = m.node_tree.nodes, m.node_tree.links
    s = next(x for x in n if x.type == "BSDF_PRINCIPLED")
    s.inputs["Base Color"].default_value, s.inputs["Roughness"].default_value, s.inputs["Metallic"].default_value = (*rgb, 1), rough, metal
    if glow:
        s.inputs["Emission Color"].default_value, s.inputs["Emission Strength"].default_value = (*rgb, 1), glow
    if glass:
        n.remove(s)
        clear, shine, mix, f = n.new("ShaderNodeBsdfTransparent"), n.new("ShaderNodeBsdfGlossy"), n.new("ShaderNodeMixShader"), n.new("ShaderNodeFresnel")
        clear.inputs[0].default_value, shine.inputs["Roughness"].default_value = (*rgb, 1), 0.02
        l.new(f.outputs[0], mix.inputs[0]); l.new(clear.outputs[0], mix.inputs[1]); l.new(shine.outputs[0], mix.inputs[2])
        l.new(mix.outputs[0], next(x for x in n if x.type == "OUTPUT_MATERIAL").inputs[0])
    if grain:
        at, t, r, b = n.new("ShaderNodeTexCoord"), n.new("ShaderNodeTexNoise"), n.new("ShaderNodeValToRGB"), n.new("ShaderNodeBump")
        t.inputs["Scale"].default_value, t.inputs["Detail"].default_value = grain, 9
        r.color_ramp.elements[0].position, r.color_ramp.elements[1].position = 0.32, 0.70
        r.color_ramp.elements[0].color, r.color_ramp.elements[1].color = (*(q * 0.62 for q in rgb), 1), (*(min(1, q * 1.25) for q in rgb), 1)
        b.inputs["Strength"].default_value, b.inputs["Distance"].default_value = 0.25, 0.03
        l.new(at.outputs["Object"], t.inputs["Vector"]); l.new(t.outputs[0], r.inputs[0]); l.new(r.outputs[0], s.inputs["Base Color"]); l.new(t.outputs[0], b.inputs["Height"]); l.new(b.outputs[0], s.inputs["Normal"])
    return m


STONE, WHITE, DARK, STEEL = look("concrete", (0.36, 0.34, 0.31), 0.85, grain=1.6), look("white", (0.72, 0.73, 0.74), 0.35), look("dark", (0.035, 0.04, 0.045), 0.45), look("steel", (0.42, 0.43, 0.45), 0.32, 1.0)
FLOOR_, CYAN, WARM, AMBER, BLUE, RED = look("floor", (0.16, 0.165, 0.17), 0.30), look("cyan", (0.12, 0.75, 1.0), glow=9), look("warm", (1.0, 0.72, 0.42), glow=6), look("amber", (1.0, 0.36, 0.04), glow=12), look("blue", (0.05, 0.28, 1.0), glow=12), look("red", (1.0, 0.03, 0.02), glow=14)
SOFT, PANE, TILE = look("soft light", (1.0, 0.90, 0.76), glow=3.2), look("pane", (0.80, 0.90, 0.90), glass=True), look("tile", (0.80, 0.81, 0.82), 0.40)
WOOD = look("cedar", (0.30, 0.135, 0.060), 0.6, grain=5)


# ---- shapes ----
class Site:
    """A frame of its own: u to whoever comes up from the steps, v to their left hand... z from the floor."""

    def __init__(self, at, turn, floor):
        self.m = Matrix.Translation((*at, floor)) @ Matrix.Rotation(turn, 4, "Z")
        self.made, self.roof = [], []

    def add(self, points, faces, paint, smooth=False, roof=False, turn=None, at=(0, 0, 0)):
        me = bpy.data.meshes.new("part")
        me.from_pydata([tuple(map(float, p)) for p in points], [], [tuple(map(int, f)) for f in faces])
        me.polygons.foreach_set("use_smooth", [smooth] * len(me.polygons))
        me.materials.append(paint)
        me.validate()
        o = bpy.data.objects.new("part", me)
        o.matrix_world = self.m @ Matrix.Translation(at) @ (turn or Matrix.Identity(4))
        scene.collection.objects.link(o)
        (self.roof if roof else self.made).append(o)
        return o

    def box(self, lo, hi, paint, bevel=0.03, **more):
        (a, b, c), (d, e, f) = lo, hi
        o = self.add([(x, y, z) for x in (a, d) for y in (b, e) for z in (c, f)], [(0, 1, 3, 2), (4, 6, 7, 5), (0, 4, 5, 1), (2, 3, 7, 6), (0, 2, 6, 4), (1, 5, 7, 3)], paint, **more)
        if bevel:
            b_ = o.modifiers.new("edge", "BEVEL")
            b_.width, b_.segments = bevel, 2
        return o

    def spun(self, line, paint, n=96, arc=None, squash=(1, 1), smooth=True, **more):
        """A line of (radius, height) turned about the middle; `arc` leaves a gap."""
        a = np.linspace(*(arc or (0, 2 * np.pi)), n + 1)
        p = [(r * math.cos(t) * squash[0], r * math.sin(t) * squash[1], z) for r, z in line for t in a]
        w = n + 1
        return self.add(p, [(i * w + k, i * w + k + 1, (i + 1) * w + k + 1, (i + 1) * w + k) for i in range(len(line) - 1) for k in range(n)], paint, smooth=smooth, **more)

    def rod(self, a, b, r, paint, r2=None, n=20, **more):
        a, b = Vector(a), Vector(b)
        q = (b - a).to_track_quat("Z", "Y").to_matrix().to_4x4()
        L, r2 = (b - a).length, r if r2 is None else r2
        return self.spun([(0.001, 0), (r, 0), (r2, L), (0.001, L)], paint, n, smooth=n > 8, turn=q, at=a, **more)


def oval(s, at, face, paint, w=0.55, h=1.05):
    """A portal: a glowing rim and a dark, faintly glowing middle. `face`: the way it looks, as an angle."""
    n = 56
    q = Matrix.Rotation(face, 4, "Z")
    a = [(k / n * 2 * math.pi) for k in range(n)]
    ring = [(0.05 + 0.05 * math.sin(b), (w + 0.07 * math.cos(b)) * math.cos(t), (h + 0.07 * math.cos(b)) * math.sin(t)) for b in np.linspace(0, 2 * math.pi, 9)[:-1] for t in a]
    s.add(ring, [(i * n + k, i * n + (k + 1) % n, ((i + 1) % 8) * n + (k + 1) % n, ((i + 1) % 8) * n + k) for i in range(8) for k in range(n)], paint, smooth=True, turn=q, at=at)
    s.add([(0.04, w * math.cos(t), h * math.sin(t)) for t in a], [tuple(range(n))], DARK, turn=q, at=at)


def robot(s, at, face, arm=0.5):
    """Bare metal, a skull of our own, eyes that glow; in a bay with a ring of light over it."""
    q = Matrix.Rotation(face, 4, "Z")
    t = lambda p: tuple(Vector(at) + q @ Vector(p))
    for y in (-0.13, 0.13):
        s.rod(t((0, y, 0.04)), t((0.02, y * 1.1, 0.50)), 0.040, STEEL, 0.055); s.rod(t((0.02, y * 1.1, 0.50)), t((0, y * 0.9, 0.95)), 0.060, STEEL, 0.075)
        s.rod(t((-0.05, y * 1.1, 0.15)), t((-0.05, y, 0.85)), 0.016, DARK)
        s.box((-0.07, -0.05, 0), (0.17, 0.05, 0.06), DARK, 0.01, turn=q, at=t((0, y, 0)))
        sh = 1 if y > 0 else -1
        s.rod(t((0, sh * 0.27, 1.45)), t((0.03, sh * 0.33, 1.14)), 0.055, STEEL, 0.042); s.rod(t((0.03, sh * 0.33, 1.14)), t((0.20 * arm * (1 + sh), sh * 0.31, 0.86 + 0.18 * arm * (1 + sh))), 0.040, STEEL, 0.030)
        s.rod(t((0, sh * 0.20, 1.46)), t((0, sh * 0.32, 1.46)), 0.075, DARK)
        s.rod(t((0.095, sh * 0.035, 1.715)), t((0.112, sh * 0.035, 1.715)), 0.017, RED)
    s.spun([(0.001, 0.92), (0.15, 0.94), (0.12, 1.06), (0.09, 1.16), (0.17, 1.28), (0.21, 1.42), (0.15, 1.52), (0.05, 1.56), (0.05, 1.62)], STEEL, 28, squash=(0.68, 1), at=at, turn=q)
    s.spun([(0.001, 1.58), (0.06, 1.59), (0.085, 1.64), (0.10, 1.70), (0.105, 1.76), (0.085, 1.83), (0.001, 1.86)], STEEL, 26, squash=(1.0, 0.86), at=at, turn=q)
    for z in (1.30, 1.36, 1.42):
        s.box((0.115, -0.11, z), (0.150, 0.11, z + 0.018), DARK, 0.004, turn=q, at=at)


def bay(s, at, face, n=3, gap=1.15):
    q = Matrix.Rotation(face, 4, "Z")
    for k in range(n):
        y = (k - (n - 1) / 2) * gap
        p = Vector(at) + q @ Vector((0, y, 0))
        s.box((-0.45, -gap / 2 + 0.03, 0), (-0.36, gap / 2 - 0.03, 2.25), DARK, turn=q, at=p)
        s.box((-0.45, gap / 2 - 0.045, 0), (0.25, gap / 2 + 0.045, 2.25), WHITE, turn=q, at=p)
        s.spun([(0.36, 0.0), (0.42, 0.0), (0.42, 0.045), (0.36, 0.045)], CYAN, 40, at=p)
        s.box((-0.355, -0.30, 2.0), (-0.34, 0.30, 2.05), CYAN, 0, turn=q, at=p)
        robot(s, p, face, (0.1, 0.8, 0.3)[k % 3])
    p = Vector(at) + q @ Vector((0, -(n / 2) * gap, 0))
    s.box((-0.45, -0.045, 0), (0.25, 0.045, 2.25), WHITE, turn=q, at=p)


def stand(s, at, face, what):
    """A pillar with a light in its top; the thing floats over it under a glass."""
    q = Matrix.Rotation(face, 4, "Z")
    s.spun([(0.30, 0), (0.24, 0.05), (0.20, 0.50), (0.26, 0.92), (0.30, 0.95), (0.001, 0.95)], WHITE, 40, at=at)
    s.spun([(0.24, 0.955), (0.28, 0.955), (0.28, 0.975), (0.24, 0.975)], AMBER if what == "portal" else CYAN, 40, at=at)
    t = lambda p: tuple(Vector(at) + q @ Vector((p[0], p[1], p[2] + 1.22)))
    if what == "portal":
        s.spun([(0.001, -0.22), (0.075, -0.20), (0.115, -0.08), (0.11, 0.06), (0.07, 0.15), (0.001, 0.17)], WHITE, 30, squash=(0.8, 1), at=t((0, 0, 0)), turn=q @ Matrix.Rotation(math.pi / 2, 4, "X"))
        s.rod(t((0, 0.12, 0.0)), t((0, 0.30, 0.0)), 0.060, DARK, 0.045)
        for k in range(3):
            a = k * 2.094 + 0.5
            s.rod(t((0.07 * math.cos(a), 0.18, 0.07 * math.sin(a))), t((0.10 * math.cos(a), 0.37, 0.10 * math.sin(a))), 0.013, DARK, 0.007, n=10)
        s.rod(t((0, 0.29, 0)), t((0, 0.31, 0)), 0.035, BLUE); s.rod(t((0, -0.03, 0.085)), t((0, 0.09, 0.075)), 0.020, AMBER)
    else:
        s.box((-0.035, -0.55, -0.05), (0.035, 0.12, 0.055), DARK, 0.012, turn=q, at=t((0, 0, 0)))
        s.box((-0.03, -0.62, -0.15), (0.03, -0.42, 0.03), STEEL, 0.012, turn=q, at=t((0, 0, 0)))
        s.rod(t((0, 0.10, 0.01)), t((0, 0.72, 0.01)), 0.022, STEEL); s.rod(t((0, 0.16, 0.01)), t((0, 0.60, 0.01)), 0.027, RED, n=10)
        s.rod(t((0, -0.28, 0.11)), t((0, 0.06, 0.11)), 0.032, DARK, 0.040); s.rod(t((0, 0.72, 0.01)), t((0, 0.78, 0.01)), 0.036, DARK)
        s.box((-0.018, -0.16, -0.16), (0.018, -0.09, -0.04), DARK, 0.01, turn=q, at=t((0, 0, 0)))


def bench(s, at, face, wide=2.4):
    q = Matrix.Rotation(face, 4, "Z")
    s.box((-0.38, -wide / 2, 0.84), (0.38, wide / 2, 0.90), WHITE, turn=q, at=at)
    for y in (-wide / 2 + 0.12, wide / 2 - 0.12):
        s.box((-0.32, y - 0.04, 0), (0.32, y + 0.04, 0.84), DARK, turn=q, at=at)
    for y, w in ((-0.55, 0.62), (0.25, 0.80)):
        s.box((-0.20, y - w / 2, 1.05), (-0.17, y + w / 2, 1.05 + w * 0.56), DARK, 0.01, turn=q, at=at)
        s.box((-0.168, y - w / 2 + 0.03, 1.08), (-0.164, y + w / 2 - 0.03, 1.02 + w * 0.56), look("screen", (0.10, 0.55, 0.75), glow=2.2), 0, turn=q, at=at)


def chamber(s, lo, hi, tall, door, roof=True):
    """White tiles, seams, two portals that face each other: blue and orange. `door`: which side is open towards the room (+u, -u, +v, -v)."""
    (a, b), (c, d) = lo, hi
    s.box((a, b, 0.0), (c, d, 0.04), TILE, 0)
    seams = look("seam", (0.10, 0.11, 0.12), 0.6)
    for side, p, q in (("-u", (a, b), (a, d)), ("+u", (c, b), (c, d)), ("-v", (a, b), (c, b)), ("+v", (a, d), (c, d))):
        if side == door:
            continue
        t = 0.08
        s.box((p[0] - (t if side == "-u" else 0), p[1] - (t if side == "-v" else 0), 0), (q[0] + (t if side == "+u" else 0), q[1] + (t if side == "+v" else 0), tall), TILE, 0)
        L = d - b if side[1] == "u" else c - a
        inn = {"-u": (a + 0.004, None), "+u": (c - 0.004, None), "-v": (None, b + 0.004), "+v": (None, d - 0.004)}[side]
        for k in range(1, round(L / 0.9)):
            g = k * L / round(L / 0.9)
            x, y = (inn[0], b + g) if inn[0] is not None else (a + g, inn[1])
            s.box((x - 0.008, y - 0.008, 0.04), (x + 0.008, y + 0.008, tall), seams, 0)
        for k in range(1, round(tall / 0.9)):
            z = k * tall / round(tall / 0.9)
            s.box((inn[0] - 0.008, b, z - 0.008) if inn[0] is not None else (a, inn[1] - 0.008, z - 0.008), (inn[0] + 0.008, d, z + 0.008) if inn[0] is not None else (c, inn[1] + 0.008, z + 0.008), seams, 0)
    if door[1] == "u":
        oval(s, ((a + c) / 2, b + 0.02, 1.25), math.pi / 2, BLUE); oval(s, ((a + c) / 2, d - 0.02, 1.25), -math.pi / 2, AMBER)
    else:
        oval(s, (a + 0.02, (b + d) / 2, 1.25), 0, BLUE); oval(s, (c - 0.02, (b + d) / 2, 1.25), math.pi, AMBER)


# ---- the three ----
def one(s):
    """Half sunk: earth heaped over a concrete vault, turf on top, a round door at the end of a cut. Floor 1.4 m under the meadow."""
    s.box((-6, -9, -0.2), (6, 9, 0), FLOOR_, 0)
    for v in (-9.2, 9.0):
        s.box((-6, v, -0.2), (5.6, v + 0.2, 2.6), STONE, 0)
    s.box((-6.2, -9.2, -0.2), (-6, 9.2, 2.6), STONE, 0)
    # The front: a wall with a round door and two long slits. Wings hold the earth back.
    R, z0 = 1.75, 1.35
    a = np.linspace(-np.pi / 2, 1.5 * np.pi, 97)
    for u in (5.9,):
        n = len(a)
        square = [(np.clip(3.0 * math.cos(t) / max(abs(math.cos(t)), abs(math.sin(t)) * 3.0 / 2.6), -3.0, 3.0), np.clip(2.6 * math.sin(t) / max(abs(math.sin(t)), abs(math.cos(t)) * 2.6 / 3.0), -2.6, 2.6)) for t in a]
        pts = [(u, R * math.cos(t), max(z0 + R * math.sin(t), 0)) for t in a] + [(u, y, max(z0 + z, 0)) for y, z in square]
        pts += [(u + 0.55, p[1], p[2]) for p in pts]
        f = [(k, k + 1, n + k + 1, n + k) for k in range(n - 1)] + [(2 * n + k, 3 * n + k, 3 * n + k + 1, 2 * n + k + 1) for k in range(n - 1)] + [(k, 2 * n + k, 2 * n + k + 1, k + 1) for k in range(n - 1)] + [(n + k, n + k + 1, 3 * n + k + 1, 3 * n + k) for k in range(n - 1)]
        s.add(pts, f, STONE)
    s.add([(6.30 + 0.05 * math.cos(b), (R - 0.06 + 0.05 * math.sin(b)) * math.cos(t), max(z0 + (R - 0.06 + 0.05 * math.sin(b)) * math.sin(t), 0.02)) for b in np.linspace(0, 2 * np.pi, 9) for t in a], [(i * 97 + k, i * 97 + k + 1, (i + 1) * 97 + k + 1, (i + 1) * 97 + k) for i in range(8) for k in range(96)], CYAN, smooth=True)
    for sg in (-1, 1):
        lo, hi = sorted((sg * 3.0, sg * 9.2))
        s.box((5.9, lo, 0), (6.45, hi, 1.75), STONE, 0.04); s.box((5.9, lo, 2.35), (6.45, hi, 3.05), STONE, 0.04)
        s.box((6.1, lo, 1.75), (6.14, hi, 2.35), PANE, 0)
        for k in range(1, 4):
            y = sg * (3.0 + k * 1.55)
            s.box((6.0, y - 0.05, 1.75), (6.3, y + 0.05, 2.35), DARK, 0)
        # Wing walls along the way down, lower as it comes up to the meadow.
        lo, hi = sorted((sg * 2.05, sg * 2.45))
        s.add([(x, y, z) for x, z in ((6.4, 2.2), (12.4, 1.75)) for y in (lo, hi)] + [(x, y, -0.2) for x in (6.4, 12.4) for y in (lo, hi)], [(0, 1, 3, 2), (4, 6, 7, 5), (0, 2, 6, 4), (1, 5, 7, 3), (0, 4, 5, 1), (2, 3, 7, 6)], STONE)
        for k in range(6):
            x = 7.0 + k * 0.95
            s.box((x, sg * 2.02 - 0.03, 0.35 + k * 0.17), (x + 0.45, sg * 2.02 + 0.03, 0.40 + k * 0.17), WARM, 0)
    s.add([(6.4, -2.05, 0.0), (6.4, 2.05, 0.0), (12.4, 2.05, 1.40), (12.4, -2.05, 1.40)], [(0, 1, 2, 3)], STONE)
    # The vault, and three round eyes of glass in the turf.
    s.box((-6.2, -9.2, 2.75), (6.0, 9.2, 3.05), STONE, 0, roof=True)
    for u, v, r in ((-1.5, 0.0, 1.5), (-1.0, 5.2, 1.0), (-1.0, -5.2, 1.0)):
        z = 1.4 + mound(u, v) + 0.02
        s.spun([(r + 0.22, z - 0.7), (r + 0.22, z + 0.16), (r, z + 0.16), (r, z - 0.7)], STONE, 64, at=(u, v, 0), roof=True)
        s.spun([(r * math.cos(t), z + 0.10 + r * 0.38 * math.sin(t)) for t in np.linspace(0, np.pi / 2 - 0.01, 9)], PANE, 64, at=(u, v, 0), roof=True)
        s.spun([(0.001, z - 0.35), (r, z - 0.35)], SOFT, 48, at=(u, v, 0), roof=True)
    ivy(s)
    within(s, 2.7, 1)


def ivy(s):
    """Hangs from the turf over the front and creeps down the wings."""
    r = np.random.default_rng(12)
    p, f = [], []
    for k in range(230):
        v = r.uniform(-9.1, 9.1)
        if abs(v) < 1.3 and r.random() < 0.75:
            continue
        top = 3.08 if abs(v) > 3.0 else 3.97
        out = 6.47 if abs(v) > 3.0 or True else 6.47
        long_ = r.gamma(2.0, 0.34) * (1.5 if noise.noise(Vector((v * 0.7, 3, 1))) > 0.05 else 0.55)
        long_ = min(long_, 1.25 if abs(v) > 3.0 else 1.9 - 1.2 * (abs(v) < 1.9))
        for q in np.arange(-0.35, long_, 0.045):
            w, o_ = v + 0.10 * noise.noise(Vector((v * 9, q * 2.2, 0))) + r.normal(0, 0.035), out + 0.02 + 0.05 * r.random()
            z = top - max(q, 0) + (0.05 if q < 0 else 0)
            o_ = o_ + min(q, 0)
            a, size = r.uniform(0, 6.28), r.uniform(0.028, 0.058) * (1.1 - 0.4 * max(q, 0) / long_)
            e = np.array([r.normal(0, 0.35), math.cos(a), math.sin(a)]); g = np.array([r.normal(0, 0.35), -math.sin(a), math.cos(a)])
            c, i = np.array([o_, w, z]), len(p)
            p += [c - e * size, c - g * size * 0.8, c + e * size * 1.2, c + g * size * 0.8]
            f.append((i, i + 1, i + 2, i + 3))
    s.add(p, f, look("ivy", (0.032, 0.085, 0.022), 0.5), roof=True)


def mound(u, v):
    """How much earth lies there over the meadow, for look 1."""
    r = ((np.abs(u + 0.6) / 9.0) ** 2.6 + (np.abs(v) / 12.6) ** 2.6) ** (1 / 2.6)
    t = np.clip((1.02 - r) / 0.52, 0, 1)
    return 2.35 * t * t * (3 - 2 * t)


def two(s):
    """Glass and concrete: a broad roof that floats over glass, and one closed tower for the portals."""
    s.box((-6.4, -9.4, -0.35), (6.9, 9.4, 0), STONE, 0.05); s.box((-5.9, -8.9, 0), (5.9, 8.9, 0.02), FLOOR_, 0)
    s.box((6.9, -3.2, -0.35), (7.6, 1.2, -0.17), STONE, 0.03)
    for lo, hi in (((-6.6, -9.8, 3.15), (7.9, 3.3, 3.55)), ((-6.6, 3.3, 3.15), (5.4, 9.8, 3.55))):
        s.box(lo, hi, STONE, 0.05, roof=True)
    s.box((-6.0, -9.2, 3.08), (7.2, 3.2, 3.14), WOOD, 0, roof=True)
    s.box((7.905, -9.7, 3.32), (7.925, 3.2, 3.37), WARM, 0, roof=True)
    for u in np.linspace(-5.9, 5.9, 7):
        for v in (-8.9,):
            s.box((u - 0.035, v - 0.05, 0), (u + 0.035, v + 0.05, 3.1), DARK, 0)
    for v in np.linspace(-8.9, 3.2, 8):
        for u in (-5.9, 5.9):
            s.box((u - 0.05, v - 0.035, 0), (u + 0.05, v + 0.035, 3.1), DARK, 0)
    s.box((5.88, -8.9, 0.05), (5.92, -2.0, 3.08), PANE, 0); s.box((5.88, -0.27, 0.05), (5.92, 3.2, 3.08), PANE, 0); s.box((5.88, -2.0, 2.3), (5.92, -0.27, 3.08), PANE, 0)
    s.box((-5.92, -8.9, 0.05), (-5.88, 3.2, 3.08), PANE, 0); s.box((-5.9, -8.92, 0.05), (5.9, -8.88, 3.08), PANE, 0)
    # The tower: board-marked concrete, higher than the roof, with a slit of light right round.
    lo, hi = (-5.2, 3.6), (5.0, 9.2)
    for a, b in (((lo[0], lo[1]), (hi[0], lo[1] + 0.3)), ((lo[0], hi[1] - 0.3), hi), (lo, (lo[0] + 0.3, hi[1])), ((hi[0] - 0.3, lo[1]), hi)):
        gap = a[1] == lo[1] and b[0] == hi[0] and b[1] < hi[1]
        if gap:  # the way in from the room
            s.box((*a, 0), (-1.2, b[1], 3.1), STONE, 0); s.box((1.2, a[1], 0), (*b, 3.1), STONE, 0)
        else:
            s.box((*a, 0), (*b, 3.1), STONE, 0)
        s.box((*a, 3.55), (*b, 4.55), STONE, 0.02, roof=True); s.box((*a, 4.70), (*b, 5.5), STONE, 0.02, roof=True)
        s.box((a[0] + 0.04, a[1] + 0.04, 4.55), (b[0] - 0.04, b[1] - 0.04, 4.70), CYAN, 0, roof=True)
    s.box((lo[0], lo[1], 5.4), (hi[0], hi[1], 5.5), STONE, 0, roof=True)
    for k in range(12):
        s.box((5.0, 3.6 + k * 0.467 - 0.006, 0), (5.012, 3.6 + k * 0.467 + 0.006, 5.5), DARK, 0, roof=True)
    within(s, 3.05, 2)


def three(s):
    """Round, on six legs, 3.4 m over the meadow: the deer go on walking under it. A ring of glass all round."""
    F = 0.0
    s.spun([(0.001, F - 0.55), (3.0, F - 0.62), (6.2, F - 0.30), (7.55, F + 0.35), (7.75, F + 0.80), (7.60, F + 1.0), (7.45, F + 1.0)], WHITE)
    s.spun([(0.001, F), (7.35, F)], FLOOR_, 96)
    s.spun([(7.45, F + 1.0), (7.62, F + 1.7), (7.45, F + 2.35)], PANE, 96)
    s.spun([(7.45, F + 2.35), (7.70, F + 2.42), (7.62, F + 2.75), (6.3, F + 3.30), (3.2, F + 3.75), (2.2, F + 3.80)], WHITE, roof=True)
    s.spun([(7.30, F + 2.35), (6.0, F + 2.75), (0.001, F + 2.95)], WHITE, 64, roof=True)
    s.spun([(2.2 * math.cos(t), F + 3.80 + 0.95 * math.sin(t)) for t in np.linspace(0, np.pi / 2 - 0.01, 12)], PANE, 72, roof=True)
    s.spun([(2.2, F + 3.70), (2.32, F + 3.86), (2.2, F + 3.92)], CYAN, 72, roof=True)
    s.spun([(6.0, F - 0.335), (6.12, F - 0.33), (6.12, F - 0.38), (6.0, F - 0.385)], CYAN, 96)
    s.spun([(7.0, F + 2.30), (7.2, F + 2.30)], SOFT, 96, roof=True)
    for k in range(24):
        a = k / 24 * 2 * math.pi
        s.rod((7.47 * math.cos(a), 7.47 * math.sin(a), F + 0.98), (7.47 * math.cos(a), 7.47 * math.sin(a), F + 2.37), 0.030, DARK, n=8)
    for k in range(6):
        a = (k + 0.5) / 6 * 2 * math.pi
        c, d = math.cos(a), math.sin(a)
        s.rod((4.6 * c, 4.6 * d, F - 0.35), (6.7 * c, 6.7 * d, F - 3.75), 0.26, STEEL, 0.13, n=24)
        s.rod((3.4 * c, 3.4 * d, F - 0.5), (5.9 * c, 5.9 * d, F - 2.45), 0.07, DARK, n=12)
        s.spun([(0.001, 0.22), (0.30, 0.20), (0.46, 0.06), (0.50, -0.3)], STONE, 32, at=(6.72 * c, 6.72 * d, F - 3.45))
    # Up through the middle of the front: a ramp with lit edges.
    for sg in (-1, 1):
        s.add([(x, sg * 0.95 + e, z) for e in (-0.05, 0.05) for x, z in ((12.6, F - 3.42), (7.2, F - 0.02), (7.2, F + 0.08), (12.6, F - 3.32))], [(0, 1, 2, 3), (4, 7, 6, 5), (3, 2, 6, 7), (0, 4, 5, 1)], WARM)
    s.add([(12.6, -0.95, F - 3.42), (12.6, 0.95, F - 3.42), (7.0, 0.95, F), (7.0, -0.95, F), (12.6, -0.95, F - 3.52), (12.6, 0.95, F - 3.52), (7.0, 0.95, F - 0.15), (7.0, -0.95, F - 0.15)], [(0, 1, 2, 3), (4, 7, 6, 5), (0, 3, 7, 4), (1, 5, 6, 2)], STEEL)
    within(s, 2.9, 3)


def within(s, tall, which):
    if which == 3:
        chamber(s, (-5.4, -2.6), (-1.6, 2.6), 2.5, "+u")
        bay(s, (1.0, 5.35, 0), -math.pi / 2, 4)
        stand(s, (1.8, -0.0, 0), 0.6, "portal"); stand(s, (1.6, -2.9, 0), 0.2, "laser")
        bench(s, (0.8, -5.7, 0), math.pi / 2, 3.0)
        s.spun([(1.2, 2.82), (1.35, 2.82)], SOFT, 64, roof=True)
        return
    if which == 1:
        chamber(s, (-5.7, 3.0), (3.6, 8.7), 2.65, "-v")
        bay(s, (-5.4, -4.4, 0), 0, 5)
    else:
        chamber(s, (-4.85, 3.95), (4.65, 8.85), 3.4, "-v")
        bay(s, (-5.2, -3.6, 0), 0, 5)
    stand(s, (1.2, -0.3, 0), 0.5, "portal"); stand(s, (1.2, -3.2, 0), 0.3, "laser")
    bench(s, (3.0, -7.4, 0), math.pi / 2, 3.2)
    for u in (-3.2, 0.0, 3.2):
        s.box((u - 0.06, -8.4, tall - 0.06), (u + 0.06, 2.6, tall - 0.01), SOFT, 0, roof=True)
    s.box((-2.5, 5.6, tall - 0.06), (0.5, 5.8, tall - 0.01), SOFT, 0, roof=True)


# ---- the place ----
TURN = math.radians(210)  # its front to the head of the cliff steps
PLACE = {1: ((-128.5, 2.5), 9.80 - 1.40), 2: ((-127.5, 3.0), 9.80 + 0.35), 3: ((-128.5, 3.0), 9.80 + 3.45)}


def ground(which, at):
    X, Z = G["X"], G["Z"]
    fine = 2
    x, y = np.arange(X[0], X[-1], 0.5 / fine), -np.arange(Z[0], Z[-1], 0.5 / fine)
    gx, gy = np.meshgrid(x, y, indexing="ij")
    h = high(gx, gy)
    wob = np.random.default_rng(3).random(h.shape) * 0.03
    c, s = math.cos(-TURN), math.sin(-TURN)
    du, dv = gx - at[0], gy - at[1]
    u, v = du * c - dv * s, du * s + dv * c
    if which == 1:
        h = h + mound(u, v)
        cut = (u > 6.2) & (np.abs(v) < 2.25)  # the way down to the door
        h = np.where(cut & (u < 12.5), np.minimum(h, 9.80 - 1.45 + (u - 6.4) / 6.0 * 1.40), h)
        h = np.where((u > -6.1) & (u < 6.2) & (np.abs(v) < 9.1), np.maximum(h, 9.80 + 1.68), h)
        h = np.where((u > 5.9) & (u < 9.5) & (np.abs(v) > 2.2) & (np.abs(v) < 9.3), np.minimum(h, 9.80 + 0.28 + 0.0 * u), h)
    if which == 2:
        h = np.where((u > -6.3) & (u < 6.8) & (np.abs(v) < 9.3), np.minimum(h, 9.80), h)
    pts = np.stack([gx, gy, h + wob], -1).reshape(-1, 3)
    n, m = gx.shape
    q = np.arange(n * m).reshape(n, m)
    faces = np.stack([q[:-1, 1:], q[1:, 1:], q[1:, :-1], q[:-1, :-1]], -1).reshape(-1, 4)
    if which == 1:  # no earth inside the vault, none in the eyes, and none hanging in the door and the windows
        fu, fv = (w.reshape(-1)[faces].mean(1) for w in (u, v))
        eye = np.zeros(len(faces), bool)
        for a, b, r in ((-1.5, 0.0, 1.55), (-1.0, 5.2, 1.05), (-1.0, -5.2, 1.05)):
            eye |= np.hypot(fu - a, fv - b) < r
        steep = np.ptp(h.reshape(-1)[faces], axis=1) > 0.45
        faces = faces[~(eye | (steep & (fu > 5.3) & (fu < 6.9) & (np.abs(fv) < 9.2)))]
    me = bpy.data.meshes.new("ground")
    me.vertices.add(len(pts)); me.vertices.foreach_set("co", pts.ravel())
    me.loops.add(faces.size); me.loops.foreach_set("vertex_index", faces.ravel())
    me.polygons.add(len(faces)); me.polygons.foreach_set("loop_start", np.arange(0, faces.size, 4))
    me.update()
    me.polygons.foreach_set("use_smooth", [True] * len(faces))
    i, j = np.clip(((gx - X[0]) * 2).round().astype(int), 0, len(X) - 1), np.clip(((-gy - Z[0]) * 2).round().astype(int), 0, len(Z) - 1)
    c_, needles = G["C"][i, j], G["N"][i, j]
    spots = np.random.default_rng(5).random((n // 6 + 2, m // 6 + 2))
    from_ = lambda k: np.kron(np.random.default_rng(k).random((n // 8 + 1, m // 8 + 1)), np.ones((8, 8)))[:n, :m]
    turf = np.array([0.040, 0.062, 0.016]) * (0.75 + 0.5 * from_(5))[..., None]
    rock = np.array([0.15, 0.14, 0.125]); sand = np.array([0.42, 0.34, 0.24]); fall = np.array([0.085, 0.040, 0.020])
    r_ = np.clip(1 - c_[..., 0] - c_[..., 1], 0, 1)[..., None]
    col = turf * c_[..., 1:2] + sand * c_[..., :1] + rock * r_
    col = np.where(needles[..., None] & (r_ < 0.5), fall * (0.8 + 0.4 * from_(6))[..., None], col)
    layer = me.color_attributes.new("Color", "FLOAT_COLOR", "POINT")
    layer.data.foreach_set("color", np.concatenate([col, np.ones((n, m, 1))], -1).ravel())
    mat = bpy.data.materials.new("meadow")
    mat.use_nodes = True
    N, L = mat.node_tree.nodes, mat.node_tree.links
    s_ = next(k for k in N if k.type == "BSDF_PRINCIPLED")
    v_, t_, m_ = N.new("ShaderNodeVertexColor"), N.new("ShaderNodeTexNoise"), N.new("ShaderNodeMix")
    v_.layer_name, t_.inputs["Scale"].default_value, t_.inputs["Detail"].default_value = "Color", 3.0, 10
    m_.data_type, m_.blend_type, m_.inputs[0].default_value = "RGBA", "OVERLAY", 0.7
    L.new(v_.outputs[0], m_.inputs[6]); L.new(t_.outputs[0], m_.inputs[7]); L.new(m_.outputs[2], s_.inputs["Base Color"])
    s_.inputs["Roughness"].default_value = 1
    me.materials.append(mat)
    o = bpy.data.objects.new("ground", me)
    scene.collection.objects.link(o)
    # Grass where there is turf and no house.
    k = 60000 if QUICK else 150000
    r = np.random.default_rng(9)
    ex, ey = EYE[0], EYE[1]
    a_, d_ = r.random(k) * 2 * np.pi, 42 * r.random(k) ** 0.75
    px, py = ex + np.cos(a_) * d_, ey + np.sin(a_) * d_
    ok = (px > X[0] + 1) & (px < X[-1] - 1) & (-py > Z[0] + 1) & (-py < Z[-1] - 1)
    px, py = px[ok], py[ok]
    a, b = ((px - X[0]) * 2 * fine).astype(int), ((-py - Z[0]) * 2 * fine).astype(int)
    du, dv = px - at[0], py - at[1]
    gu, gv = du * c - dv * s, du * s + dv * c
    room = {1: ~(((np.abs(gv) < 2.6) & (gu > 5.8) & (gu < 12.8)) | ((gu > 5.7) & (gu < 6.6) & (np.abs(gv) < 9.3))), 2: ~((np.abs(gu - 0.2) < 7.5) & (np.abs(gv) < 9.6)), 3: ~((np.abs(gv) < 1.0) & (gu > 6) & (gu < 12.8))}[which]
    if which == 1:
        for q_, w_, e_ in ((-1.5, 0.0, 1.8), (-1.0, 5.2, 1.3), (-1.0, -5.2, 1.3)):
            room &= np.hypot(gu - q_, gv - w_) > e_
    ok = room & (col[a, b, 1] > col[a, b, 0] * 1.15) & ~needles[a, b]
    px, py, pz = px[ok], py[ok], h[a[ok], b[ok]]
    nb = 5
    way, lean, tall = r.random((len(px), nb)) * 2 * np.pi, r.random((len(px), nb)) * 0.16 + 0.03, 0.10 + 0.20 * r.random((len(px), nb)) ** 1.6
    foot = np.stack([px[:, None] + r.normal(0, 0.05, lean.shape), py[:, None] + r.normal(0, 0.05, lean.shape), pz[:, None] + 0 * lean], -1)
    side = np.stack([-np.sin(way), np.cos(way), 0 * way], -1) * 0.007
    tip = foot + np.stack([np.cos(way) * lean, np.sin(way) * lean, tall], -1)
    p = np.stack([foot - side, foot + side, tip], 2).reshape(-1, 3)
    g = bpy.data.meshes.new("grass")
    g.vertices.add(len(p)); g.vertices.foreach_set("co", p.ravel())
    g.loops.add(len(p)); g.loops.foreach_set("vertex_index", np.arange(len(p)))
    g.polygons.add(len(p) // 3); g.polygons.foreach_set("loop_start", np.arange(0, len(p), 3))
    g.update()
    g.materials.append(look("blades", (0.085, 0.125, 0.030), 0.7))
    o2 = bpy.data.objects.new("grass", g)
    scene.collection.objects.link(o2)
    return [o, o2]


def trees(at):
    """Each at its own place. How near the nearest stands to the walls is printed: none is felled."""
    reds = [("Bark" + s, "Leaf_Redwood" + s) for s in ("", ".001", ".002", ".003", ".004")]
    pines = sorted(n for n in KIT if n.startswith("pine"))
    made, near = [], []
    for kind, (x, z, h, size, turn) in zip(G["kind"], G["at"]):
        if kind == "birch":
            continue
        k = int(abs(x * 71 + z * 37))
        for name in reds[k % 5] if kind == "redwood" else (pines[k % len(pines)],):
            o = KIT[name].copy()
            o.matrix_world = Matrix.Translation((x, -z, h - 0.2)) @ Matrix.Rotation(turn, 4, "Z") @ Matrix.Scale(size, 4)
            o.hide_render = False
            scene.collection.objects.link(o)
            made.append(o)
        c, s = math.cos(-TURN), math.sin(-TURN)
        u, v = (x - at[0]) * c - (-z - at[1]) * s, (x - at[0]) * s + (-z - at[1]) * c
        near.append((round(max(abs(u) - 6, 0) ** 2 + max(abs(v) - 9, 0) ** 2, 2) ** 0.5, str(kind), float(x), float(z)))
    print("NEAREST", [(round(a, 1), k, x, z) for a, k, x, z in sorted(near)[:5]], flush=True)
    return made


EYE = (-147.0, -8.5)  # at the head of the steps
# The pines' own paint is only in the game: near enough for a plan.
needle, bark = look("needles", (0.030, 0.060, 0.026), 0.8), look("pine bark", (0.17, 0.085, 0.045), 0.9, grain=6)
for n, o in KIT.items():
    if n.startswith("pine"):
        for i, m in enumerate(o.data.materials):
            o.data.materials[i] = needle if m.name.startswith("Leaf") else bark
cam = bpy.data.objects.new("eye", bpy.data.cameras.new("eye"))
cam.data.clip_start, cam.data.clip_end = 0.1, 2000
scene.collection.objects.link(cam)
scene.camera = cam
p = bpy.context.preferences.addons["cycles"].preferences
p.compute_device_type = "OPTIX"
p.get_devices()
for d in p.devices:
    d.use = d.type == "OPTIX"
scene.render.engine, scene.cycles.device, scene.cycles.use_denoising = "CYCLES", "GPU", True
scene.cycles.samples, scene.cycles.transparent_max_bounces = (72 if QUICK else 256), 32
scene.render.resolution_x, scene.render.resolution_y = (960, 540) if QUICK else (1920, 1080)
scene.render.image_settings.file_format = "PNG"
scene.view_settings.view_transform = "AgX"
# The evening as the owner's own picture has it: violet over a bright sea.
sky = bpy.data.worlds.new("evening")
sky.use_nodes = True
N, L = sky.node_tree.nodes, sky.node_tree.links
bg = next(x for x in N if x.type == "BACKGROUND")
tc, sep, ramp = N.new("ShaderNodeTexCoord"), N.new("ShaderNodeSeparateXYZ"), N.new("ShaderNodeValToRGB")
L.new(tc.outputs["Generated"], sep.inputs[0]); L.new(sep.outputs[2], ramp.inputs[0]); L.new(ramp.outputs[0], bg.inputs[0])
ramp.color_ramp.elements[0].position, ramp.color_ramp.elements[0].color = 0.0, (0.95, 0.52, 0.36, 1)
ramp.color_ramp.elements[1].position, ramp.color_ramp.elements[1].color = 0.75, (0.085, 0.10, 0.24, 1)
e = ramp.color_ramp.elements.new(0.16); e.color = (0.46, 0.30, 0.42, 1)
bg.inputs[1].default_value = 1.15
scene.world = sky
sun = bpy.data.objects.new("sun", bpy.data.lights.new("sun", "SUN"))
sun.data.energy, sun.data.angle, sun.data.color = 2.6, 0.02, (1.0, 0.60, 0.34)
sun.rotation_euler = (Vector((0, 0, 0)) - Vector((-0.75, 0.62, 0.24))).to_track_quat("-Z", "Y").to_euler()
scene.collection.objects.link(sun)
bpy.ops.mesh.primitive_plane_add(size=3000, location=(-130, 0, 0.6))
bpy.context.object.data.materials.append(look("sea", (0.020, 0.045, 0.065), 0.12))


def shot(name, at, to, lens):
    cam.location, cam.data.lens = Vector(at), lens
    cam.rotation_euler = (Vector(to) - Vector(at)).to_track_quat("-Z", "Y").to_euler()
    scene.render.filepath = str(OUT / f"{name}.png")
    if "dry" not in words:
        bpy.ops.render.render(write_still=True)


for n, which in enumerate(WHICH):
    print(f"STEP {n + 1} of {len(WHICH)}: look {which}", flush=True)
    at, floor = PLACE[which]
    s = Site(at, TURN, floor)
    (one, two, three)[which - 1](s)
    land, wood = ground(which, at), trees(at)
    if "out" in VIEWS:
        eye = (EYE[0], EYE[1], float(high(EYE[0], EYE[1])) + 1.7)
        shot(f"{which}-out", eye, (at[0], at[1] + 0.8, {1: 12.4, 2: 12.8, 3: 14.0}[which]), 26)
    if "in" in VIEWS:
        for o in s.roof + wood + land[1:] + (land[:1] if which == 1 else []):
            o.hide_render = True
        bg.inputs[1].default_value, sun.data.energy = 1.3, 0.8
        over = s.m @ Vector((11.0, -2.0, 15.5))
        shot(f"{which}-within", over, s.m @ Vector((-0.2, 0.5, 0.4)), 27)
        bg.inputs[1].default_value, sun.data.energy = 1.15, 2.6
    for o in s.made + s.roof + wood + land:
        bpy.data.objects.remove(o)
bpy.data.libraries.write(str(OUT / "lab.blend"), {cam})  # rhea-blender wants one; the pictures are what counts
(OUT / "lab.glb").write_bytes(b"glTF")
