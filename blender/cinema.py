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
DARK = paint("Cinema_Dark", (.012, .012, .014), .7); SCREEN = paint("Cinema_Screen", (.62, .70, .82), .9, 0, 1.1); COVE = paint("Cinema_Cove", (1.0, .58, .26), .5, 0, 7.0); LAMP = paint("Cinema_Lamp", (1.0, .62, .28), .5, 0, 38.0)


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
    def done(s):
        me = bpy.data.meshes.new(s.name); me.from_pydata(s.v, [], s.f); [me.materials.append(m) for m in s.paints]
        me.polygons.foreach_set("material_index", s.m); me.polygons.foreach_set("use_smooth", s.soft); me.update()
        o = bpy.data.objects.new(s.name, me); scene.collection.objects.link(o); return o


# ---- passage and hall ----
shell = Part("Cinema_Shell")
def slab(lo, hi, mat): shell.box(lo, hi, mat)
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
steps = [(X0, 0.0)] + ROWS[1:] + [(X1, None)]
for (a, z), (b, _) in zip(steps, steps[1:]): slab((a, Y0, z - .25), (b, Y1, z), CARPET)
for x, z in ROWS[1:]: slab((x - .035, Y0, z), (x + .006, Y1, z + .206), BRASS)   # a rail along each step
LOW = ROWS[-1][1]
slab((X0 - T, Y0 - T, LOW - .3), (X0, Y1 + T, TOP + T), WALL); slab((X1, Y0 - T, LOW - .3), (X1 + T, Y1 + T, TOP + T), DARK); slab((X0, Y1, LOW - .3), (X1, Y1 + T, TOP), WALL)
slab((PASS_W, Y0 - T, LOW - .3), (X1, Y0, TOP), WALL); slab((X0, Y0 - T, LOW - .3), (-PASS_W, Y0, TOP), WALL); slab((-PASS_W, Y0 - T, PASS_H), (PASS_W, Y0, TOP), WALL)
slab((X0, Y0, TOP), (X1, Y1, TOP + T), DARK)
for x in np.linspace(1.2, 12.4, 5): slab((x - .11, Y0, TOP - .32), (x + .11, Y1, TOP), WOOD)          # beams
for y0, y1 in ((Y0, Y0 + .05), (Y1 - .05, Y1)):                                                       # wainscot and rail
    a, b, s = (PASS_W + .32) if y0 == Y0 else X0, 11.4, 1 if y0 == Y0 else -1; wall = Y0 if s > 0 else Y1
    slab((a, y0, LOW), (b, y1, 1.0), WOOD); slab((a, min(wall, wall + s * .08), 1.0), (b, max(wall, wall + s * .08), 1.05), BRASS)
    for x in np.arange(a + .06, b - .5, .92): slab((x, min(wall + s * .05, wall + s * .075), LOW), (x + .10, max(wall + s * .05, wall + s * .075), 1.0), WOOD)
shell.done()

# ---- curtains ----
c = Part("Cinema_Curtains")
c.cloth(((-PASS_W - .15, Y0 + .16), (-.28, Y0 + .16)), .02, PASS_H + .22, VELVET, 5, .05, (0, 1)); c.cloth(((.42, Y0 + .16), (PASS_W + .2, Y0 + .16)), .02, PASS_H + .22, VELVET, 4, .05, (0, 1))
for a, b in ((MID - 4.45, MID - 3.72), (MID + 3.72, MID + 4.45)): c.cloth(((X1 - .32, a), (X1 - .32, b)), LOW, 4.95, VELVET, 5, .07, (-1, 0))
c.cloth(((X1 - .42, MID - 4.5), (X1 - .42, MID + 4.5)), 4.45, 5.05, VELVET, 34, .05, (-1, 0))
for y, s in ((Y0 + .12, 1), (Y1 - .12, -1)):
    for x in (2.55, 5.25, 7.95, 10.65): c.cloth(((x - .45, y), (x + .45, y)), 1.05, TOP - .32, VELVET, 5, .045, (0, s))
c.done()

# ---- screens ----
def screen(name, at, wide, high, face):
    """Middle, size, and which way it looks in the plan; a dark frame round it."""
    f = np.array([math.cos(face), math.sin(face), 0]); r = np.array([-f[1], f[0], 0]); up = np.array([0, 0, 1.]); at = np.array(at)  # r: to the right of who looks at it
    p = Part(name); q = [at - r * wide / 2 - up * high / 2, at + r * wide / 2 - up * high / 2, at + r * wide / 2 + up * high / 2, at - r * wide / 2 + up * high / 2]
    p.quads(q, [(0, 1, 2, 3)], SCREEN); o = p.done(); uv = o.data.uv_layers.new(name="UVMap")
    for l, t in zip(uv.data, ((0, 0), (1, 0), (1, 1), (0, 1))): l.uv = t
    n = o.data.polygons[0].normal
    if n.dot(f.tolist()) < 0: raise SystemExit(f"{name} looks at the wall")
    e = Part(name.replace("Screen", "Frame")); b = .09
    for x0, x1, z0, z1 in ((-wide / 2 - b, wide / 2 + b, high / 2, high / 2 + b), (-wide / 2 - b, wide / 2 + b, -high / 2 - b, -high / 2), (-wide / 2 - b, -wide / 2, -high / 2, high / 2), (wide / 2, wide / 2 + b, -high / 2, high / 2)):
        v = [at + r * x + up * z + f * d for d in (-.10, .035) for x, z in ((x0, z0), (x1, z0), (x1, z1), (x0, z1))]
        e.quads(v, [(0, 3, 2, 1), (4, 5, 6, 7), (0, 1, 5, 4), (1, 2, 6, 5), (2, 3, 7, 6), (3, 0, 4, 7)], DARK)
    e.done()
screen("Screen_Main", (X1 - .14, MID, 2.35), 7.2, 4.05, math.pi)
for name, y, a in (("Screen_Left", Y1 - 1.42, math.radians(180 + 42)), ("Screen_Right", Y0 + 1.42, math.radians(180 - 42))): screen(name, (X1 - 1.45, y, 1.95), 3.1, 1.74, a)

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
seats.done()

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

tris = {o.name: sum(len(p.vertices) - 2 for p in o.data.polygons) for o in scene.objects if o.type == "MESH"}
print("PART", tris, "ALL", sum(tris.values()), "seats", n)
bpy.ops.wm.save_as_mainfile(filepath=str(OUT / "cinema.blend")); bpy.ops.export_scene.gltf(filepath=str(OUT / "cinema.glb"), export_format="GLB", export_apply=True)
if LOOK:
    scene.render.engine = "CYCLES"; scene.cycles.device = "CPU"; scene.cycles.samples = 48; scene.cycles.use_denoising = True; scene.cycles.max_bounces = 5
    scene.render.threads_mode = "FIXED"; scene.render.threads = 4; scene.render.resolution_x, scene.render.resolution_y = 960, 540
    w = bpy.data.worlds.new("w"); scene.world = w; w.use_nodes = True; w.node_tree.nodes["Background"].inputs[0].default_value = (.4, .5, .7, 1)
    cam = bpy.data.objects.new("cam", bpy.data.cameras.new("cam")); scene.collection.objects.link(cam); scene.camera = cam; cam.data.lens_unit = "FOV"; cam.data.clip_start = .02
    for name, at, to, fov in (("in", (-.6, 8.2, 1.65), (12, 14.6, 1.4), 80), ("seat", (4.95, MID - .95, .95), (15, MID, 1.9), 75), ("back", (13.2, 10.2, 1.4), (0, 14.5, 1.0), 80), ("passage", (0, .6, 1.65), (0, 9, 1.4), 75)):
        cam.location = at; cam.rotation_euler = (Vector(to) - Vector(at)).to_track_quat("-Z", "Y").to_euler(); cam.data.angle = math.radians(fov)
        scene.render.filepath = str(OUT / f"{name}.png"); bpy.ops.render.render(write_still=True)
