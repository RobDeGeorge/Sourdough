"""Note 145: the cinema in the rock. x to the right of who comes in, y the way in, z up from the door's sill.

    scripts/mt spare --cap 3 --here "cinema model" blender --background --python-exit-code 3 --python blender/cinema.py -- <folder> [look]

The land leaves out the door only (src/world/cinema.rs, CUT); passage and hall lie under it. `look` draws pictures of it with the
processor. The screens are parts of their own, `Screen_Main`, `Screen_Left`, `Screen_Right`, their picture from corner to corner;
where one sits are empties `Sit_<row>_<place>`; from there one looks along +x."""
import math, pathlib, sys
import bpy
import numpy as np
from mathutils import Vector, noise

words = sys.argv[sys.argv.index("--") + 1:]
OUT, LOOK = pathlib.Path(words[0]).resolve(), "look" in words
OUT.mkdir(parents=True, exist_ok=True)
bpy.ops.wm.read_factory_settings(use_empty=True)
scene = bpy.context.scene

PASS_W, PASS_H = 0.9, 2.35                 # half its width; its height
X0, X1, Y0, Y1, TOP = -1.0, 15.0, 7.0, 20.0, 5.4
MID = (Y0 + Y1) / 2
ROWS = [(2.2, 0.0), (4.0, -0.2), (5.8, -0.4), (7.6, -0.6)]   # where each row's floor begins, and how high it lies
SEATS, WIDE, AISLE = 5, 0.64, 1.25          # to each side of the middle aisle

paints = {}
def paint(name, rgb, rough=0.8, metal=0.0, glow=0.0):
    if name not in paints:
        m = bpy.data.materials.new(name); m.use_nodes = True; b = m.node_tree.nodes["Principled BSDF"]
        b.inputs["Base Color"].default_value = (*rgb, 1); b.inputs["Roughness"].default_value = rough; b.inputs["Metallic"].default_value = metal
        if glow: b.inputs["Emission Color"].default_value = (*rgb, 1); b.inputs["Emission Strength"].default_value = glow
        paints[name] = m
    return paints[name]
ROCK = paint("Cinema_Rock", (.36, .31, .26), .95); WALL = paint("Cinema_Wall", (.17, .045, .045), .95); CARPET = paint("Cinema_Carpet", (.17, .030, .036), 1)
VELVET = paint("Cinema_Velvet", (.34, .028, .036), .85); WOOD = paint("Cinema_Wood", (.11, .048, .022), .65); BRASS = paint("Cinema_Brass", (.62, .42, .17), .35, 1)
DARK = paint("Cinema_Dark", (.012, .012, .014), .7); SCREEN = paint("Cinema_Screen", (.62, .70, .82), .9, 0, 1.1); STONE = paint("Rock", (.42, .37, .31), .92); TIMBER = paint("PBR_DarkTimber", (.10, .055, .030), .8); IRON = paint("Cinema_Iron", (.05, .05, .055), .6, .8); POSTER = paint("Cinema_Poster", (.45, .42, .36), .7); WINDOW = paint("Cinema_Window", (1.0, .72, .40), .5, 0, 3.0); BEAM = paint("Cinema_Beam", (.8, .85, 1.0), 1); COVE = paint("Cinema_Cove", (1.0, .58, .26), .5, 0, 7.0); LAMP = paint("Cinema_Lamp", (1.0, .62, .28), .5, 0, 38.0)


class Part:
    """Quads gathered under one name, with a paint each."""
    def __init__(s, name): s.name, s.v, s.f, s.m, s.paints, s.soft = name, [], [], [], [], []
    def quads(s, v, f, mat, soft=False):
        if mat not in s.paints: s.paints.append(mat)
        n = len(s.v); s.v += [tuple(map(float, p)) for p in v]; s.f += [tuple(i + n for i in q) for q in f]
        s.m += [s.paints.index(mat)] * len(f); s.soft += [soft] * len(f)
    def box(s, lo, hi, mat):
        (a, b, c), (d, e, g) = lo, hi
        s.quads([(a, b, c), (d, b, c), (d, e, c), (a, e, c), (a, b, g), (d, b, g), (d, e, g), (a, e, g)],
                [(0, 3, 2, 1), (4, 5, 6, 7), (0, 1, 5, 4), (1, 2, 6, 5), (2, 3, 7, 6), (3, 0, 4, 7)], mat)
    def cushion(s, at, size, mat, turn=0.0, power=4.0, n=10):
        """A box as if stuffed: a ball drawn towards its corners; `turn` leans it back, about y."""
        a, b = np.linspace(0, 2 * math.pi, n * 2, endpoint=False), np.linspace(-math.pi / 2, math.pi / 2, n)
        pw = lambda x: np.sign(x) * np.abs(x) ** (2 / power)
        v = [(pw(math.cos(q)) * pw(math.cos(p)) * size[0] / 2, pw(math.cos(q)) * pw(math.sin(p)) * size[1] / 2, pw(math.sin(q)) * size[2] / 2) for q in b for p in a]
        c, t = math.cos(turn), math.sin(turn); v = [(x * c + z * t + at[0], y + at[1], -x * t + z * c + at[2]) for x, y, z in v]
        m = n * 2; s.quads(v, [(j * m + i, j * m + (i + 1) % m, (j + 1) * m + (i + 1) % m, (j + 1) * m + i) for j in range(n - 1) for i in range(m)], mat, True)
    def cloth(s, line, low, high, mat, folds, deep, side):
        """A curtain along a line in the plan, hanging in folds that open towards the hem; `side` is where its front looks."""
        (x0, y0), (x1, y1) = line; long = math.hypot(x1 - x0, y1 - y0); n = max(int(folds * 8), 8); k = 7; v = []
        for j in range(k):
            t = j / (k - 1)
            for i in range(n + 1):
                q = i / n; ph = q * folds * 2 * math.pi + .5 * math.sin(q * 9.1); d = deep * (.55 + .45 * (1 - t)) * (math.sin(ph) + .25 * math.sin(2 * ph + 1.3 + t))
                v.append((x0 + (x1 - x0) * q + side[0] * d, y0 + (y1 - y0) * q + side[1] * d, low + (high - low) * t))
        s.quads(v, [(j * (n + 1) + i, j * (n + 1) + i + 1, (j + 1) * (n + 1) + i + 1, (j + 1) * (n + 1) + i) for j in range(k - 1) for i in range(n)], mat, True)
    def fine(s, most):
        """Cuts what is flat into squares no longer than this: the light is kept in the corners."""
        v, f, m, soft = [tuple(p) for p in s.v], [], [], []
        for q, mat, so in zip(s.f, s.m, s.soft):
            a, b, c, d = (np.array(s.v[i]) for i in q); n = max(1, math.ceil(max(np.linalg.norm(b - a), np.linalg.norm(c - d)) / most)); k = max(1, math.ceil(max(np.linalg.norm(d - a), np.linalg.norm(c - b)) / most))
            if so or n * k == 1: f.append(q); m.append(mat); soft.append(so); continue
            at = len(v); v += [tuple((a * (1 - i / n) + b * i / n) * (1 - j / k) + (d * (1 - i / n) + c * i / n) * j / k) for j in range(k + 1) for i in range(n + 1)]
            f += [(at + j * (n + 1) + i, at + j * (n + 1) + i + 1, at + (j + 1) * (n + 1) + i + 1, at + (j + 1) * (n + 1) + i) for j in range(k) for i in range(n)]; m += [mat] * (n * k); soft += [False] * (n * k)
        s.v, s.f, s.m, s.soft = v, f, m, soft
    def done(s, most=.45):
        s.fine(most); me = bpy.data.meshes.new(s.name); me.from_pydata(s.v, [], s.f); [me.materials.append(m) for m in s.paints]
        me.polygons.foreach_set("material_index", s.m); me.polygons.foreach_set("use_smooth", s.soft); me.update()
        o = bpy.data.objects.new(s.name, me); scene.collection.objects.link(o); return o


# ---- passage and hall ----
shell = Part("Cinema_Shell")
solid = Part("Cinema_Solid")                 # what one stands on and runs into; never drawn
def slab(lo, hi, mat):
    shell.box(lo, hi, mat)
    if mat != BRASS and min(h - l for l, h in zip(lo, hi)) > .15: solid.box(lo, hi, ROCK)
T = .25
slab((-PASS_W - .3, -.3, -T), (PASS_W + .3, Y0 + .01, 0), ROCK); slab((-.62, -.1, 0), (.62, Y0 + .3, .018), CARPET)
def hewn(p, n):
    """How far the rock stands back from the smooth vault: beds of stone, one a little before the other, and the blows of a pick."""
    bed = p.z * 3.1 + .35 * noise.noise(Vector((p.x * .5, p.y * .45, 3)))
    ledge = noise.noise(Vector((math.floor(bed) * 7.7, p.y * .35, 1.5))) * .10
    crack = -.05 * math.exp(-((bed - round(bed)) / .07) ** 2)
    return ledge + crack + .05 * noise.noise(p * 1.6) + .030 * noise.noise(p * 5.0) + .014 * noise.noise(p * 13.0)
def vault():
    """Walls and ceiling in one: upright, then round; never nearer than PASS_W to the middle."""
    line = [(-PASS_W - .10, z) for z in np.linspace(-.05, 1.75, 25)]
    line += [(-(PASS_W + .10) * math.cos(a), 1.75 + (PASS_H - 1.75 + .12) * math.sin(a)) for a in np.linspace(0, math.pi, 31)[1:-1]]
    line += [(PASS_W + .10, z) for z in np.linspace(1.75, -.05, 25)]
    ys = np.linspace(0, Y0 - .01, 84); v = []
    for y in ys:
        for x, z in line:
            out = Vector((x, 0, max(z - 1.75, 0) * 1.6)).normalized(); p = Vector((x, y, z)); fade = min(1, (Y0 - y) / .4)
            v.append(tuple(p + out * max(hewn(p, out), -.09) * fade))
    k = len(line); shell.quads(v, [(j * k + i, (j + 1) * k + i, (j + 1) * k + i + 1, j * k + i + 1) for j in range(len(ys) - 1) for i in range(k - 1)], ROCK, True)
vault()
for s in (-1, 1): solid.box((min(s * PASS_W, s * 1.3), -.05, -.1), (max(s * PASS_W, s * 1.3), Y0, 3), ROCK)
solid.box((-PASS_W, -.05, PASS_H), (PASS_W, Y0, 3), ROCK)
steps = [(X0, 0.0)] + ROWS[1:] + [(X1, None)]
for (a, z), (b, _) in zip(steps, steps[1:]): slab((a, Y0, z - .25), (b, Y1, z), CARPET)
for x, z in ROWS[1:]: slab((x - .045, Y0, z + .178), (x + .012, Y1, z + .206), BRASS)   # a rail along the edge of each step, and under it a small light that stays on
steplights = Part("Cinema_Step_Lights")
for x, z in ROWS[1:]: steplights.box((x - .004, Y0 + .12, z + .160), (x + .006, Y1 - .12, z + .172), LAMP)
steplights.done(99)
LOW = ROWS[-1][1]
slab((X0 - T, Y0 - T, LOW - .3), (X0, Y1 + T, TOP + T), WALL); slab((X1, Y0 - T, LOW - .3), (X1 + T, Y1 + T, TOP + T), DARK); slab((X0, Y1, LOW - .3), (X1, Y1 + T, TOP), WALL)
slab((PASS_W, Y0 - T, LOW - .3), (X1, Y0, TOP), WALL); slab((X0, Y0 - T, LOW - .3), (-PASS_W, Y0, TOP), WALL); slab((-PASS_W, Y0 - T, PASS_H), (PASS_W, Y0, TOP), WALL)
slab((X0, Y0, TOP), (X1, Y1, TOP + T), DARK)
for x in np.linspace(1.2, 12.4, 5): slab((x - .11, Y0, TOP - .32), (x + .11, Y1, TOP), WOOD)          # beams
for y0, y1 in ((Y0, Y0 + .05), (Y1 - .05, Y1)):                                                       # wainscot and rail
    a, b, s = (PASS_W + .32) if y0 == Y0 else X0, 10.3, 1 if y0 == Y0 else -1; wall = Y0 if s > 0 else Y1
    slab((a, y0, LOW), (b, y1, 1.0), WOOD); slab((a, min(wall, wall + s * .08), 1.0), (b, max(wall, wall + s * .08), 1.05), BRASS)
    for x in np.arange(a + .06, b - .5, .92): slab((x, min(wall + s * .05, wall + s * .075), LOW), (x + .10, max(wall + s * .05, wall + s * .075), 1.0), WOOD)
shell.done()

# ---- curtains ----
c = Part("Cinema_Curtains")
c.cloth(((-PASS_W - .15, Y0 + .16), (-.28, Y0 + .16)), .02, PASS_H + .22, VELVET, 5, .05, (0, 1)); c.cloth(((.42, Y0 + .16), (PASS_W + .2, Y0 + .16)), .02, PASS_H + .22, VELVET, 4, .05, (0, 1))
for a, b in ((MID - 4.45, MID - 3.72), (MID + 3.72, MID + 4.45)): c.cloth(((X1 - .32, a), (X1 - .32, b)), LOW, 4.95, VELVET, 5, .07, (-1, 0))
c.cloth(((X1 - .42, MID - 4.5), (X1 - .42, MID + 4.5)), 4.45, 5.05, VELVET, 34, .05, (-1, 0))
for y, s in ((Y0 + .12, 1), (Y1 - .12, -1)):
    for x in (2.55, 5.25, 7.95): c.cloth(((x - .45, y), (x + .45, y)), 1.05, TOP - .32, VELVET, 5, .045, (0, s))
c.done()

# ---- screens ----
def screen(name, at, wide, high, face):
    """Middle, size, and which way it looks in the plan; a dark frame round it."""
    f = np.array([math.cos(face), math.sin(face), 0]); r = np.array([-f[1], f[0], 0]); up = np.array([0, 0, 1.]); at = np.array(at)  # r: to the right of who looks at it
    p = Part(name); q = [at - r * wide / 2 - up * high / 2, at + r * wide / 2 - up * high / 2, at + r * wide / 2 + up * high / 2, at - r * wide / 2 + up * high / 2]
    p.quads(q, [(0, 1, 2, 3)], SCREEN); o = p.done(99); uv = o.data.uv_layers.new(name="UVMap")
    for l, t in zip(uv.data, ((0, 0), (1, 0), (1, 1), (0, 1))): l.uv = t
    n = o.data.polygons[0].normal
    if n.dot(f.tolist()) < 0: raise SystemExit(f"{name} looks at the wall")
    e = Part(name.replace("Screen", "Frame")); b = .09
    for x0, x1, z0, z1 in ((-wide / 2 - b, wide / 2 + b, high / 2, high / 2 + b), (-wide / 2 - b, wide / 2 + b, -high / 2 - b, -high / 2), (-wide / 2 - b, -wide / 2, -high / 2, high / 2), (wide / 2, wide / 2 + b, -high / 2, high / 2)):
        v = [at + r * x + up * z + f * d for d in (-.10, .035) for x, z in ((x0, z0), (x1, z0), (x1, z1), (x0, z1))]
        e.quads(v, [(0, 3, 2, 1), (4, 5, 6, 7), (0, 1, 5, 4), (1, 2, 6, 5), (2, 3, 7, 6), (3, 0, 4, 7)], DARK)
    e.done()
screen("Screen_Main", (X1 - .14, MID, 2.35), 7.2, 4.05, math.pi)
for name, y, a in (("Screen_Left", MID + 5.25, math.radians(180 + 60)), ("Screen_Right", MID - 5.25, math.radians(180 - 60))): screen(name, (X1 - 2.5, y, 2.0), 4.4, 2.475, a)

# ---- the back wall: the window of the projector, its beam, two posters ----
back = Part("Cinema_Back"); wy, wz = MID, 3.55
for lo, hi in (((X0, wy - .52, wz - .30), (X0 + .07, wy - .42, wz + .30)), ((X0, wy + .42, wz - .30), (X0 + .07, wy + .52, wz + .30)), ((X0, wy - .52, wz + .30), (X0 + .07, wy + .52, wz + .40)), ((X0, wy - .52, wz - .40), (X0 + .10, wy + .52, wz - .30))): back.box(lo, hi, WOOD)
posters = {}
for name, y in (("Poster_Island", MID + 3.1), ("Poster_Skimmer", MID - 2.6)):
    w, h, z = .95, 1.40, 1.62
    for lo, hi in (((X0, y - w / 2 - .06, z - h / 2 - .06), (X0 + .05, y - w / 2, z + h / 2 + .06)), ((X0, y + w / 2, z - h / 2 - .06), (X0 + .05, y + w / 2 + .06, z + h / 2 + .06)), ((X0, y - w / 2, z + h / 2), (X0 + .05, y + w / 2, z + h / 2 + .06)), ((X0, y - w / 2, z - h / 2 - .06), (X0 + .05, y + w / 2, z - h / 2))): back.box(lo, hi, BRASS)
    q = Part(name); q.quads([(X0 + .02, y + w / 2 * a, z + h / 2 * b) for a, b in ((-1, -1), (1, -1), (1, 1), (-1, 1))], [(0, 1, 2, 3)], POSTER); o = q.done(.25); posters[name] = o
    uv = o.data.uv_layers.new(name="UVMap")
    for l in o.data.loops: c = o.data.vertices[l.vertex_index].co; uv.data[l.index].uv = (1 - (c.y - y + w / 2) / w, (c.z - z + h / 2) / h)
back.done()
win = Part("Cinema_Window"); win.quads([(X0 + .03, wy + .42 * a, wz + .30 * b) for a, b in ((-1, -1), (1, -1), (1, 1), (-1, 1))], [(0, 1, 2, 3)], WINDOW); win.done(99)
beam = Part("Cinema_Beam"); near = [(X0 + .05, wy + .10 * a, wz + .06 * b) for a, b in ((-1, -1), (1, -1), (1, 1), (-1, 1))]; far = [(X1 - .16, MID + 3.6 * a, 2.35 + 2.025 * b) for a, b in ((-1, -1), (1, -1), (1, 1), (-1, 1))]
beam.quads(near + far, [(i, (i + 1) % 4, (i + 1) % 4 + 4, i + 4) for i in range(4)], BEAM); beam.done(99)

# ---- seats ----
seats, n = Part("Cinema_Seats"), 0
for row, (x, z) in enumerate(ROWS):
    x = x + 1.0
    for side in (-1, 1):
        for k in range(SEATS):
            y = MID + side * (AISLE / 2 + WIDE * (k + .5))
            seats.cushion((x, y, z + .42), (.52, WIDE - .12, .17), VELVET); seats.cushion((x - .30, y, z + .80), (.15, WIDE - .10, .74), VELVET, -.20)
            seats.box((x - .18, y - .05, z), (x + .10, y + .05, z + .34), DARK)
            e = bpy.data.objects.new(f"Sit_{row}_{n % (SEATS * 2)}", None); e.location = (x, y, z + .50); scene.collection.objects.link(e); n += 1
        for k in range(SEATS + 1):
            y = MID + side * (AISLE / 2 + WIDE * k); seats.box((x - .30, y - .032, z), (x + .20, y + .032, z + .60), DARK); seats.cushion((x - .03, y, z + .635), (.50, .085, .06), WOOD, 0, 5, 7)
for x, z in ROWS:
    for side in (-1, 1):
        a, b = sorted((MID + side * AISLE / 2, MID + side * (AISLE / 2 + WIDE * SEATS))); solid.box((x + .62, a, z), (x + 1.24, b, z + .5), ROCK); solid.box((x + .55, a, z + .5), (x + .80, b, z + 1.15), ROCK)
seats.done()

# ---- outside: the rock round the door, which grows out of the cliff, the way up to it, and the door ----
import json
land = json.loads((pathlib.Path(__file__).resolve().parent / "cinema_face.json").read_text()); LU, LV, LH = (np.array(land[k], float) for k in "uvh"); LC = np.array(land["cover"], float); LH -= land["sill"]
def up(u, v, LH=LH):
    i, j = np.clip((u - LU[0]) / .25, 0, len(LU) - 1.001), np.clip((v - LV[0]) / .25, 0, len(LV) - 1.001); a, b = int(i), int(j); f, g = i - a, j - b
    return (LH[a, b] * (1 - g) + LH[a, b + 1] * g) * (1 - f) + (LH[a + 1, b] * (1 - g) + LH[a + 1, b + 1] * g) * f
def rises(z, v): return next((u for u in np.arange(-2.6, LU[-1], .05) if up(u, v) >= z), LU[-1])
ease = lambda a, b, x: (lambda t: t * t * (3 - 2 * t))(min(1, max(0, (x - a) / (b - a))))
DOOR_W, DOOR_H, FACE = .62, 2.15, -.45
front = Part("Cinema_Front"); vs = np.linspace(-2.48, 2.48, 81); zs = np.concatenate([np.linspace(-.35, 0, 5)[:-1], np.linspace(0, DOOR_H, 36), np.linspace(DOOR_H, 5.4, 40)[1:], np.linspace(5.4, 9.0, 25)[1:]]); v = []
for z in zs:
    for x in vs:
        away = math.hypot(max(abs(x) - DOOR_W, 0), max(z - DOOR_H, 0)); near = away < .001
        rim = max(ease(2.05, 2.45, abs(x)), ease(8.2, 9.0, z)); bed = z * 3.1 + .35 * noise.noise(Vector((x * .5, 9, 3)))
        rough = .10 * noise.noise(Vector((x * .45, 2, math.floor(bed) * 7.7))) + .07 * noise.noise(Vector((x * 1.5, 4, z * 1.5))) + .03 * noise.noise(Vector((x * 6, 7, z * 6))) - .05 * math.exp(-((bed - round(bed)) / .07) ** 2)
        cliff = rises(z, x) - .16 + .50 * rim
        v.append((x, FACE * (1 - ease(.30, 1.15, away)) + min(cliff, 3.4) * ease(.30, 1.15, away) + (0 if near else rough * ease(0, .3, away)), z))
k = len(vs); front.quads(v, [(j * k + i, j * k + i + 1, (j + 1) * k + i + 1, (j + 1) * k + i) for j in range(len(zs) - 1) for i in range(k - 1) if not (abs(vs[i] + vs[i + 1]) / 2 < DOOR_W and 0 < (zs[j] + zs[j + 1]) / 2 < DOOR_H)], STONE, True)
ways, us, v = np.linspace(-2.0, 2.0, 41), np.linspace(-3.0, -.30, 28), []           # the way up: level with the sill, banks to both sides
for u in us:
    for x in ways:
        l = up(u, x); out = ease(-1.35, -2.1, u); bank = ease(.80, 1.25, abs(x)); edge = ease(1.55, 1.95, abs(x))
        v.append((x, u, (l + .02) * out * (1 - bank) + (l + max(-l, 0) * (1 - out) + .07 - .30 * edge - .15 * out) * bank - .12 * ease(-2.8, -3.0, u) + .03 * noise.noise(Vector((x * 3, u * 3, 5)))))
k = len(ways); front.quads(v, [(j * k + i, j * k + i + 1, (j + 1) * k + i + 1, (j + 1) * k + i) for j in range(len(us) - 1) for i in range(k - 1)], STONE, True)
for lo, hi in (((-DOOR_W - .16, FACE - .06, -.05), (-DOOR_W, .06, DOOR_H)), ((DOOR_W, FACE - .06, -.05), (DOOR_W + .16, .06, DOOR_H)), ((-DOOR_W - .16, FACE - .06, DOOR_H), (DOOR_W + .16, .06, DOOR_H + .20)), ((-DOOR_W, FACE - .06, -.10), (DOOR_W, .06, .012))): front.box(lo, hi, TIMBER)
for lo, hi in (((-1.45, 0, -.1), (-DOOR_W - .1, .07, 3)), ((DOOR_W + .1, 0, -.1), (1.45, .07, 3)), ((-DOOR_W - .1, 0, DOOR_H + .1), (DOOR_W + .1, .07, 3))): front.box(lo, hi, STONE)
lamps_out = Part("Cinema_Night_Bulb"); lamps_out.cushion((0, FACE - .21, DOOR_H + .36), (.11, .11, .17), LAMP, 0, 2.4, 10); lamps_out.done(9)
front.box((-.035, FACE - .24, DOOR_H + .46), (.035, .10, DOOR_H + .49), IRON); front.box((-.09, FACE - .30, DOOR_H + .44), (.09, FACE - .12, DOOR_H + .46), IRON)   # it hangs from an iron arm over the door
for lo, hi in (((-DOOR_W, FACE - .02, 0), (-DOOR_W + .03, FACE + .065, DOOR_H)), ((DOOR_W - .03, FACE - .02, 0), (DOOR_W, FACE + .065, DOOR_H)), ((-DOOR_W, FACE - .02, DOOR_H - .03), (DOOR_W, FACE + .065, DOOR_H))): front.box(lo, hi, TIMBER)   # the leaf shuts against these, so no light comes past it
front.done(.5)
door = Part("Cinema_Door"); wide = DOOR_W * 2 - .02                                   # its hinge at its own origin; it opens inwards
for i in range(6): door.box((.005 + i * wide / 6, -.03 - .004 * (i % 2), .02), (-.004 + (i + 1) * wide / 6, .03, DOOR_H - .01), TIMBER)
door.box((.006, -.012, .025), (wide - .006, .012, DOOR_H - .015), TIMBER)              # behind the cracks between the boards
for z in (.35, 1.05, 1.78): door.box((.02, -.047, z), (wide - .10, -.034, z + .07), IRON); door.box((.02, .030, z), (wide - .10, .042, z + .07), IRON)
door.box((wide - .17, -.075, .98), (wide - .13, -.034, 1.16), IRON); door.box((wide - .17, .03, .98), (wide - .13, .07, 1.16), IRON)
door.done(9).location = (-DOOR_W + .01, FACE + .12, 0)

# ---- lamps: one over each pair of side curtains, a small one along the steps ----
lamps, bulbs = Part("Cinema_Lamps"), Part("Cinema_Bulbs")
spots = [(x, y, 2.55, s) for x in (1.2, 3.9, 6.6, 9.3) for y, s in ((Y0, 1), (Y1, -1)) if not (y == Y0 and x < 1.3)]
for x, y, z, s in spots:
    lamps.box((x - .05, min(y, y + s * .04), z - .22), (x + .05, max(y, y + s * .04), z + .05), BRASS); lamps.box((x - .10, min(y + s * .04, y + s * .20), z - .02), (x + .10, max(y + s * .04, y + s * .20), z), BRASS)
    bulbs.cushion((x, y + s * .12, z + .10), (.13, .12, .20), LAMP, 0, 2.6, 8)
for y in (1.6, 4.6):
    for s in (-1, 1): lamps.box((min(s * .9, s * .86), y - .06, 1.75), (max(s * .9, s * .86), y + .06, 1.95), BRASS); bulbs.cushion((s * .82, y, 1.92), (.09, .10, .16), LAMP, 0, 2.6, 8)
for x in np.linspace(1.2, 12.4, 5)[:4]: bulbs.box((x + .13, Y0 + .6, TOP - .30), (x + .17, Y1 - .6, TOP - .26), COVE)
lamps.done(); bulbs.done()

solid.done(99)
# ---- the light, once, by rays: how much of it every corner gets from the lamps, the big screen, the left and the right one ----
# Kept as the root of its share of MOST, in red, green, blue and alpha: src/world/cinema.rs and cinema.wesl have the same numbers.
MOST = (1.0, 0.4, 0.2, 0.2)
def shine(which):
    for m, strong in ((LAMP, 38.0), (COVE, 7.0), (WINDOW, 3.0)): m.node_tree.nodes["Principled BSDF"].inputs["Emission Strength"].default_value = strong if which == 0 else 0
    for i, name in ((1, "Screen_Main"), (2, "Screen_Left"), (3, "Screen_Right")): glows[i].node_tree.nodes["Principled BSDF"].inputs["Emission Strength"].default_value = 1.0 if which == i else 0
if "bake" in words:
    glows = {}
    for i, name in ((1, "Screen_Main"), (2, "Screen_Left"), (3, "Screen_Right")):
        m = SCREEN.copy(); m.name = name; b = m.node_tree.nodes["Principled BSDF"]; b.inputs["Emission Color"].default_value = (1, 1, 1, 1); b.inputs["Base Color"].default_value = (.02, .02, .02, 1); scene.objects[name].data.materials[0] = m; glows[i] = m
    scene.objects["Cinema_Beam"].hide_render = scene.objects["Cinema_Solid"].hide_render = True
    # The ground's paint wants white here, and how much of the sky one sees.
    for name in ("Cinema_Front", "Cinema_Door"):
        me = scene.objects[name].data; c = me.color_attributes.new("Light", "FLOAT_COLOR", "POINT"); me.color_attributes.active_color = c
        stone = {i for p in me.polygons if me.materials[p.material_index].name == "Rock" for i in p.vertices}
        for i, (d, q) in enumerate(zip(c.data, me.vertices)):
            y = q.co.y + scene.objects[name].location.y; dark = 1 - .9 * ease(FACE - .05, .0, y) * (abs(q.co.x) < 1.5 and q.co.z < 3)
            # The land's own paint reads how much sand, turf and rock there is, and in alpha how much daylight.
            if i in stone: w = [up(y if q.co.z < .3 else max(y, .6), q.co.x, LC[:, :, k]) for k in range(4)]; d.color = (*w[:3], min(1, w[3]) * dark)
            else: d.color = (1, 1, 1, .7 * dark)
    lit = [o for o in scene.objects if o.type == "MESH" and not o.name.startswith(("Screen", "Cinema_Bulbs", "Cinema_Window", "Cinema_Beam", "Poster", "Cinema_Front", "Cinema_Door", "Cinema_Solid", "Cinema_Step", "Cinema_Night"))]
    bpy.ops.object.select_all(action="DESELECT"); [o.select_set(True) for o in lit]; bpy.context.view_layer.objects.active = lit[0]; bpy.ops.object.join(); room = bpy.context.view_layer.objects.active; room.name = room.data.name = "Cinema_Room"
    BRASS.node_tree.nodes["Principled BSDF"].inputs["Metallic"].default_value = 0          # metal takes no light of this kind, and was thrown out as outside
    # How much the small lights at the steps give each corner: they never go down, so it is kept apart, in the first picture place.
    me = room.data; me.uv_layers.new(name="Steps"); vi = np.empty(len(me.loops), int); me.loops.foreach_get("vertex_index", vi); at = np.empty(len(me.vertices) * 3); me.vertices.foreach_get("co", at); at = at.reshape(-1, 3)[vi]; got = np.zeros(len(vi))
    for x, z in ROWS[1:]: got = np.maximum(got, np.exp(-np.clip(at[:, 0] - x, 0, None) / .32) * (at[:, 0] > x - .03) * np.exp(-np.clip(at[:, 2] - z, 0, None) / .15) * (at[:, 2] > z - .05) * (at[:, 1] > Y0))
    me.uv_layers["Steps"].data.foreach_set("uv", np.stack([got, np.zeros_like(got)], 1).astype(np.float32).ravel())
    w = bpy.data.worlds.new("night"); scene.world = w; w.use_nodes = True; w.node_tree.nodes["Background"].inputs[1].default_value = 0
    scene.render.engine = "CYCLES"; scene.cycles.device = "CPU"; scene.cycles.samples = 24 if "quick" in words else 384; scene.cycles.max_bounces = 6; scene.render.threads_mode = "FIXED"; scene.render.threads = 4
    scene.render.bake.target = "VERTEX_COLORS"
    for o in (room, *posters.values()):
        me = o.data; light = me.color_attributes.new("Light", "FLOAT_COLOR", "CORNER"); me.color_attributes.active_color = light
        bpy.ops.object.select_all(action="DESELECT"); o.select_set(True); bpy.context.view_layer.objects.active = o; n = len(me.loops); keep = np.zeros((n, 4), np.float32)
        for k in range(4):
            shine(k); bpy.ops.object.bake(type="DIFFUSE", pass_filter={"DIRECT", "INDIRECT"}, target="VERTEX_COLORS")
            c = np.empty(n * 4, np.float32); me.color_attributes["Light"].data.foreach_get("color", c); keep[:, k] = c.reshape(-1, 4)[:, :3] @ (.2126, .7152, .0722)
        # Corners that lie together and look the same way share what they got: one ray more or less should not show.
        at, nr = np.empty(len(me.vertices) * 3), np.empty(n * 3); me.vertices.foreach_get("co", at); me.corner_normals.foreach_get("vector", nr); vi = np.empty(n, int); me.loops.foreach_get("vertex_index", vi)
        key = np.hstack([np.round(at.reshape(-1, 3)[vi] * 200), np.round(nr.reshape(-1, 3) * 4)]).astype(int); _, inv = np.unique(key, axis=0, return_inverse=True); inv = inv.ravel(); many = np.bincount(inv)
        for k in range(4): keep[:, k] = (np.bincount(inv, keep[:, k]) / many)[inv]
        print("LIGHT", o.name, "middle", np.median(keep, 0).round(4), "nearly most", np.percentile(keep, 99, axis=0).round(3), flush=True)
        me.color_attributes["Light"].data.foreach_set("color", np.sqrt(np.clip(keep / MOST, 0, 1)).astype(np.float32).ravel())
        if o is room:   # what no light ever reaches is the outside of the walls
            import bmesh
            dark = np.zeros(len(me.polygons)); start = np.empty(len(me.polygons), int); me.polygons.foreach_get("loop_start", start); dark = np.maximum.reduceat(keep.max(1), start) < 2e-5
            b = bmesh.new(); b.from_mesh(me); b.faces.ensure_lookup_table(); bmesh.ops.delete(b, geom=[b.faces[i] for i in np.flatnonzero(dark)], context="FACES"); b.to_mesh(me); b.free(); print("OUTSIDE", int(dark.sum()), "faces left out")
    shine(0)

tris = {o.name: sum(len(p.vertices) - 2 for p in o.data.polygons) for o in scene.objects if o.type == "MESH"}
print("PART", tris, "ALL", sum(tris.values()), "seats", sum(o.name.startswith("Sit_") for o in scene.objects))
bpy.ops.wm.save_as_mainfile(filepath=str(OUT / "cinema.blend")); bpy.ops.export_scene.gltf(filepath=str(OUT / "cinema.glb"), export_format="GLB", export_apply=True, **({"export_vertex_color": "ACTIVE", "export_all_vertex_colors": False, "export_active_vertex_color_when_no_material": True} if "bake" in words else {}))
if LOOK:
    scene.objects["Cinema_Solid"].hide_render = scene.objects["Cinema_Beam"].hide_render = True
    scene.render.engine = "CYCLES"; scene.cycles.device = "CPU"; scene.cycles.samples = 48; scene.cycles.use_denoising = True; scene.cycles.max_bounces = 5
    scene.render.threads_mode = "FIXED"; scene.render.threads = 4; scene.render.resolution_x, scene.render.resolution_y = 960, 540
    w = bpy.data.worlds.new("w"); scene.world = w; w.use_nodes = True; w.node_tree.nodes["Background"].inputs[0].default_value = (.4, .5, .7, 1)
    cam = bpy.data.objects.new("cam", bpy.data.cameras.new("cam")); scene.collection.objects.link(cam); scene.camera = cam; cam.data.lens_unit = "FOV"; cam.data.clip_start = .02
    for name, at, to, fov in (("steps", (12.6, 10.2, 1.0), (4, 13, 0), 60), ("front", (.9, -6.5, 1.5), (0, 0, 1.6), 60), ("in", (-.6, 8.2, 1.65), (12, 14.6, 1.4), 80), ("seat", (4.95, MID - .95, .95), (15, MID, 1.9), 75), ("back", (13.2, 10.2, 1.4), (0, 14.5, 1.0), 80), ("passage", (0, .6, 1.65), (0, 9, 1.4), 75)):
        cam.location = at; cam.rotation_euler = (Vector(to) - Vector(at)).to_track_quat("-Z", "Y").to_euler(); cam.data.angle = math.radians(fov)
        scene.render.filepath = str(OUT / f"{name}.png"); bpy.ops.render.render(write_still=True)
