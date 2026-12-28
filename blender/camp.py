"""Note 46: the camp on the knoll. An old canvas ridge tent one can creep into, what lies in it, and a kettle over the fire.
After reference/tent (02, 03 the canvas, 07 the crossed poles) and reference/campfire.

    scripts/rhea-blender blender/camp.py --name "Tent" --to <folder> --with blender/lib --with blender/things/yard/lantern.glb --as NAME -- [quick]

Metres; the tent's middle on level ground, its opening to -y, which is east in the game; x is north. The canvas is real
cloth, worked out by Blender. `Kettle` stands about the middle of the fire. `Tent_Shell` is not drawn: what one bumps into.
src/world/camp.rs sets it all down."""
import math, os, pathlib, sys
import bmesh, bpy
import numpy as np
from mathutils import Matrix, Vector, noise

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE / "lib"))
import shade as shading
from slim import slim

words = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else ["out"]
OUT, QUICK = pathlib.Path(words[0]).resolve(), "quick" in words
OUT.mkdir(parents=True, exist_ok=True)
LONG, WIDE, HIGH, SAG = 2.7, 1.2, 1.85, 0.065  # WIDE is half of it
rng = np.random.default_rng(46)
bpy.ops.wm.read_factory_settings(use_empty=True)
scene = bpy.context.scene


def step(text):
    print("STEP " + text, flush=True)


def soft(a, b, x):
    t = np.clip((x - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


def fbm(w, h, cells, octaves=5, seed=0, wrap=False):
    """Smooth noise as a picture, about -1 to 1."""
    r, out, amp = np.random.default_rng(seed), np.zeros((h, w)), 1.0
    for k in range(octaves):
        cx, cy = max(2, int(cells[0] * 2**k)), max(2, int(cells[1] * 2**k))
        grid = r.random((cy + 2, cx + 2)) * 2 - 1
        x, y = np.linspace(0, cx, w, endpoint=False), np.linspace(0, cy, h, endpoint=False)
        i, j = x.astype(int), y.astype(int)
        u, v = x - i, y - j
        u, v = u * u * (3 - 2 * u), (v * v * (3 - 2 * v))[:, None]
        out += amp * ((grid[j][:, i] * (1 - u) + grid[j][:, i + 1] * u) * (1 - v) + (grid[j + 1][:, i] * (1 - u) + grid[j + 1][:, i + 1] * u) * v)
        amp *= 0.5
    return out / 1.4


# ---- paints ----
def picture(name, rgb, data=False):
    h, w = rgb.shape[:2]
    im = bpy.data.images.new(name, w, h, is_data=data)
    if not data:  # the file holds colours as a screen shows them
        rgb = np.where(rgb <= 0.0031308, rgb * 12.92, 1.055 * np.clip(rgb, 1e-6, 1) ** (1 / 2.4) - 0.055)
    im.pixels.foreach_set(np.concatenate([np.clip(rgb, 0, 1), np.ones((h, w, 1))], -1).astype(np.float32).ravel())
    im.filepath_raw, im.file_format = str(OUT / f"{name}.png"), "PNG"
    im.save()
    im.pack()
    return im


def paint(name, colour=(1, 1, 1), rough=0.9, metal=0.0, image=None, normal=None, glow=None, both=False):
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    n, l = m.node_tree.nodes, m.node_tree.links
    skin = next(x for x in n if x.type == "BSDF_PRINCIPLED")
    skin.inputs["Roughness"].default_value, skin.inputs["Metallic"].default_value = rough, metal
    skin.inputs["Base Color"].default_value = (*colour, 1)
    tint = n.new("ShaderNodeVertexColor")
    tint.layer_name = "Color"
    mix = n.new("ShaderNodeMix")
    mix.data_type, mix.blend_type = "RGBA", "MULTIPLY"
    mix.inputs[0].default_value = 1
    l.new(tint.outputs[0], mix.inputs[7])
    mix.inputs[6].default_value = (*colour, 1)
    if image:
        t = n.new("ShaderNodeTexImage")
        t.image = image
        l.new(t.outputs[0], mix.inputs[6])
    l.new(mix.outputs[2], skin.inputs["Base Color"])
    if normal:
        t, b = n.new("ShaderNodeTexImage"), n.new("ShaderNodeNormalMap")
        t.image = normal
        l.new(t.outputs[0], b.inputs["Color"])
        l.new(b.outputs[0], skin.inputs["Normal"])
    if glow:
        t = n.new("ShaderNodeTexImage")
        t.image = glow
        l.new(t.outputs[0], skin.inputs["Emission Color"])
        skin.inputs["Emission Strength"].default_value = 1.0
    m.use_backface_culling = not both
    return m


def bumps(height, metres):
    """A picture of slopes from heights in metres; `metres` is how wide and high it is."""
    h, w = height.shape
    gx, gy = np.gradient(height, axis=1) / (metres[0] / w), np.gradient(height, axis=0) / (metres[1] / h)
    n = np.stack([-gx, -gy, np.ones_like(gx)], -1)
    return n / np.linalg.norm(n, axis=-1, keepdims=True) * 0.5 + 0.5


def mesh(name, points, faces, uvs=None, colour=None, material=None, smooth=True, where=(0, 0, 0)):
    me = bpy.data.meshes.new(name)
    me.from_pydata([tuple(map(float, p)) for p in points], [], [tuple(map(int, f)) for f in faces])
    if uvs is not None:
        layer = me.uv_layers.new(name="UVMap")
        at = np.zeros(len(me.loops), np.int32)
        me.loops.foreach_get("vertex_index", at)
        layer.data.foreach_set("uv", np.asarray(uvs, np.float32)[at].ravel())
    # One to a point: kept by faces, shade.py would paint them white.
    c = me.color_attributes.new("Color", "FLOAT_COLOR", "POINT")
    rgb = np.ones((len(points), 3)) if colour is None else np.asarray(colour, float).reshape(-1, 3) * np.ones((len(points), 1))
    c.data.foreach_set("color", np.concatenate([rgb, np.ones((len(points), 1))], 1).astype(np.float32).ravel())
    me.polygons.foreach_set("use_smooth", [smooth] * len(me.polygons))
    if material:
        me.materials.append(material)
    o = bpy.data.objects.new(name, me)
    o.location = where
    scene.collection.objects.link(o)
    return o


def grid_faces(rows, cols, around=False):
    a = np.arange(rows * cols).reshape(rows, cols)
    b = np.concatenate([a, a[:, :1]], 1) if around else a
    return np.stack([b[:-1, :-1], b[:-1, 1:], b[1:, 1:], b[1:, :-1]], -1).reshape(-1, 4)


def tube(line, radius, sides=8, lobes=0, twist=0.0, shut=True):
    """Along a line. With lobes it is laid rope: so many strands, turning once every `twist` metres."""
    line = np.asarray(line, float)
    n = len(line)
    radius = np.broadcast_to(np.asarray(radius, float), (n,))
    ahead = np.gradient(line, axis=0)
    ahead /= np.linalg.norm(ahead, axis=1, keepdims=True) + 1e-12
    side = np.cross(ahead[0], (0, 0, 1) if abs(ahead[0][2]) < 0.9 else (1, 0, 0))
    far = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(line, axis=0), axis=1))])
    points, dark = [], []
    for k in range(n):
        side = side - ahead[k] * side.dot(ahead[k])
        side /= np.linalg.norm(side) + 1e-12
        other = np.cross(ahead[k], side)
        a = np.arange(sides) / sides * 2 * np.pi
        r = np.full(sides, radius[k])
        if lobes:
            wave = np.abs(np.cos((a * lobes + far[k] / twist * 2 * np.pi * lobes) / 2))
            r = r * (0.78 + 0.27 * wave**0.7)
            dark.append(0.45 + 0.6 * wave)
        else:
            dark.append(np.ones(sides))
        points.append(line[k] + (np.cos(a) * r)[:, None] * side + (np.sin(a) * r)[:, None] * other)
    faces = [tuple(f) for f in grid_faces(n, sides, True)]
    if shut:
        faces += [tuple(range(sides))[::-1], tuple(range((n - 1) * sides, n * sides))]
    return np.concatenate(points), faces, np.concatenate(dark)


def join(name, parts, material, colours=None, smooth=True, where=(0, 0, 0)):
    points, faces, tints, first = [], [], [], 0
    for k, (p, f, d) in enumerate(parts):
        points.append(np.asarray(p, float))
        faces += [tuple(i + first for i in one) for one in f]
        c = np.asarray((1, 1, 1) if colours is None else colours[k], float)
        tints.append(np.asarray(d, float).reshape(len(p), -1) * c)
        first += len(p)
    return mesh(name, np.concatenate(points), faces, colour=np.concatenate(tints), material=material, smooth=smooth, where=where)


def ball(at, size, turn=None, rings=10, sides=16, power=(1.0, 1.0), rough=0.0, seed=0):
    """A round thing, or with powers under 1 a rounded box."""
    v = np.linspace(-np.pi / 2, np.pi / 2, rings)
    a = np.arange(sides) / sides * 2 * np.pi
    bend = lambda x, p: np.sign(x) * np.abs(x) ** p
    x = bend(np.cos(v), power[0])[:, None] * bend(np.cos(a), power[1])
    y = bend(np.cos(v), power[0])[:, None] * bend(np.sin(a), power[1])
    z = np.broadcast_to(bend(np.sin(v), power[0])[:, None], x.shape)
    p = np.stack([x, y, z], -1).reshape(-1, 3)
    if rough:
        p = p * (1 + rough * np.array([noise.noise(Vector(q) * 2.2 + Vector((seed, 3, 7))) for q in p]))[:, None]
    p = p * np.asarray(size)
    if turn is not None:
        p = p @ np.array(turn).T
    return p + np.asarray(at), [tuple(f) for f in grid_faces(rings, sides, True)], np.ones(len(p))


def cloth(o, pins, frames, grow=0.0, stiff=18, bend=1.2, solids=(), damp=6, mass=0.35, self_hit=False):
    """Let it hang and come to rest. `grow`: how much larger it is cut than it is drawn."""
    g = o.vertex_groups.new(name="pin")
    for i, w in pins.items():
        g.add([int(i)], float(w), "REPLACE")
    m = o.modifiers.new("cloth", "CLOTH")
    s = m.settings
    s.quality, s.mass, s.air_damping = 10, mass, 2.0
    s.tension_stiffness = s.compression_stiffness = stiff
    s.shear_stiffness, s.bending_stiffness = stiff * 0.35, bend
    s.tension_damping = s.compression_damping = s.shear_damping = damp
    s.shrink_min = -grow
    if pins:
        s.vertex_group_mass, s.pin_stiffness = "pin", 1.0
    m.point_cache.frame_start, m.point_cache.frame_end = 1, frames
    m.collision_settings.use_collision = bool(solids)
    m.collision_settings.distance_min = 0.006
    m.collision_settings.use_self_collision = self_hit
    m.collision_settings.self_distance_min = 0.006
    for b in solids:
        if not any(x.type == "COLLISION" for x in b.modifiers):
            b.modifiers.new("hit", "COLLISION")
            b.collision.thickness_outer = 0.006
    for f in range(1, frames + 1):
        scene.frame_set(f)
    now = o.evaluated_get(bpy.context.evaluated_depsgraph_get())
    at = np.zeros(len(o.data.vertices) * 3, np.float32)
    now.data.vertices.foreach_get("co", at)
    o.modifiers.remove(m)
    o.vertex_groups.remove(g)
    o.data.vertices.foreach_set("co", at)
    o.data.update()
    scene.frame_set(1)
    return at.reshape(-1, 3)


# ---- the canvas ----
step("1 of 6: the canvas is cut and hung")
SLOPE = math.hypot(WIDE, HIGH)
STEP = 0.06 if QUICK else 0.036
# One picture for all of it. Its parts, in shares of the picture (left, bottom, wide, high); metres are what each stands for.
SHEETS = {"roof": (0.0, 0.0, 1.0, 0.70, LONG, 2 * SLOPE), "back": (0.0, 0.70, 0.48, 0.30, 2 * WIDE, HIGH), "front": (0.50, 0.70, 0.48, 0.30, 2 * WIDE, HIGH)}


def on(sheet, u, v):
    left, low, wide, high, *_ = SHEETS[sheet]
    return np.stack([left + np.asarray(u) * wide, low + np.asarray(v) * high], -1)


def ridge(t):
    """Height of the ridge along the tent, 0 in front and 1 behind."""
    return HIGH - SAG * 4 * t * (1 - t)


rows, cols = round(LONG / STEP) + 1, 2 * round(SLOPE / STEP) + 1
t, s = np.meshgrid(np.linspace(0, 1, rows), np.linspace(-1, 1, cols), indexing="ij")
x, z = s * WIDE, ridge(t) * (1 - np.abs(s)) + 0.012
y = -LONG / 2 + t * LONG
bow = 0.03 * np.sin(np.pi * np.abs(s)) * (0.4 + 0.6 * np.sin(np.pi * t))
z = z - bow
roof = mesh("Tent_Roof", np.stack([x, y, z], -1).reshape(-1, 3), grid_faces(rows, cols), on("roof", t.ravel(), (s.ravel() + 1) / 2))
pins = {}
index = np.arange(rows * cols).reshape(rows, cols)
for i in range(rows):
    pins[index[i, cols // 2]] = 1  # the ridge lies on a rope
for k in range(6):  # loops at the hem, over pegs
    i = round(k / 5 * (rows - 1))
    for c in (0, cols - 1):
        pins[index[i, c]] = 1
        pins[index[min(i + 1, rows - 1), c]] = pins[index[max(i - 1, 0), c]] = 1
# The front edge is sewn round a cord that is drawn tight; the back wall holds the other.
for c in range(cols):
    pins.setdefault(index[0, c], 0.55)
    pins.setdefault(index[-1, c], 0.8)
hung = cloth(roof, pins, 24 if QUICK else 90, grow=0.030, bend=0.5)
hung = hung.reshape(rows, cols, 3)
print("roof hangs in by", float((np.abs(hung[..., 0]) - np.abs(x)).min()), "lowest", float(hung[..., 2].min()))


def wall(name, sheet, edge, flat_y, out, grow, frames):
    """A three-cornered wall: rows from the ground up, its slanting sides sewn to the edge of the roof."""
    n = round(2 * WIDE / STEP) + 1
    up = np.linspace(0, 1, round(HIGH / STEP) + 1)
    a, b = np.meshgrid(up, np.linspace(-1, 1, n), indexing="ij")
    half = cols // 2
    # The edge of the roof at that height, on both sides.
    k = a * half
    i = np.minimum(k.astype(int), half - 1)
    f = (k - i)[..., None]
    left = edge[i] * (1 - f) + edge[i + 1] * f
    right = edge[cols - 1 - i] * (1 - f) + edge[cols - 2 - i] * f
    w = ((b + 1) / 2)[..., None]
    p = left * (1 - w) + right * w
    p[..., 1] += out * np.sin(np.pi * w[..., 0]) * (1 - a) ** 0.7 * 0.02
    o = mesh(name, p.reshape(-1, 3), grid_faces(len(up), n), on(sheet, (b.ravel() * (1 - a.ravel()) + 1) / 2, a.ravel()))
    at = np.arange(len(up) * n).reshape(len(up), n)
    hold = {int(at[r, c]): 1 for r in range(len(up)) for c in (0, n - 1)} | {int(c): 1 for c in at[-1]}
    hold |= {int(at[0, c]): 1 for c in (0, n // 4, n // 2, 3 * n // 4, n - 1)}
    return o, at, hold


back, at, hold = wall("Tent_Back", "back", hung[-1], LONG / 2, 1, 0.01, 60)
cloth(back, hold, 20 if QUICK else 70, grow=0.025, bend=0.5)

# The flaps in front: the one on the left (south) hangs shut nearly, tied by its corner; the other is rolled back and tied.
front, half = hung[0], cols // 2
up = np.linspace(0, 1, round(HIGH / STEP) + 1)[:-1]


def edge_at(a, side):
    k = a * half
    i = np.minimum(k.astype(int), half - 1)
    f = (k - i)[:, None]
    return (front[i] * (1 - f) + front[i + 1] * f) if side < 0 else (front[cols - 1 - i] * (1 - f) + front[cols - 2 - i] * f)


n = round(WIDE / (STEP * 0.8)) + 1
b = np.linspace(0, 1, n)
flap = []
sewn = edge_at(up, -1)
for r, a in enumerate(up):
    wide = WIDE * (1 - a)
    # Hangs a little forward at its free edge, in slow folds that die out towards the seam and the peak.
    push = 0.10 * (1 - a) ** 1.4
    line = np.stack([sewn[r, 0] + b * wide * 0.97, sewn[r, 1] - push * b**1.6 - 0.035 * (1 - a) * b * np.sin(b * 11 + a * 2.0) * b, np.full(n, sewn[r, 2] + 0.01)], -1)
    flap.append(line)
flap = np.array(flap)
shut = mesh("Tent_Flap_Shut", flap.reshape(-1, 3), grid_faces(len(up), n), on("front", (np.tile(b, len(up)) * np.repeat(1 - up, n) * 0.5 + np.repeat(up, n) * 0.5), np.repeat(up, n)))
at = np.arange(len(up) * n).reshape(len(up), n)
hold = {int(v): 1 for v in at[:, 0]} | {int(v): 1 for v in at[-1]} | {int(at[0, -1]): 1, int(at[0, -2]): 1, int(at[0, n // 2]): 1}
cloth(shut, hold, 20 if QUICK else 70, grow=0.03, bend=0.5)

# Gathered to the seam in pleats, tightest where the tape goes round it, and falling wider again below.
TIE = 0.40  # of the height
n = round(WIDE / (STEP * 0.42)) + 1
b = np.linspace(0, 1, n)
sewn = edge_at(up, 1)
flap = []
for r, a in enumerate(up):
    wide = WIDE * (1 - a)
    if a > TIE:
        k = (a - TIE) / (1 - TIE)
        span = wide * (0.10 + 0.72 * k**0.75)  # from the tape up it opens to its full width at the peak
    else:
        span = wide * (0.10 + 0.16 * soft(0, 1, (TIE - a) / TIE))
    pleats = 5.5
    # So deep that the cloth keeps its width: the length of a wave of that height over that span.
    deep = math.sqrt(max((wide / span) ** 2 - 1, 0)) * span / (pleats * 4)
    wave = np.sin(b * pleats * 2 * np.pi + 0.7 * math.sin(a * 7))
    wave = np.sign(wave) * np.abs(wave) ** 0.75
    loose = 1 + 0.25 * math.sin(a * 9 + 1)
    line = np.stack([sewn[r, 0] - b * span - 0.02 * b, sewn[r, 1] - 0.02 * b - (deep * wave * 0.9 + deep * 0.9) * np.minimum(b * 6, 1) * loose, np.full(n, sewn[r, 2]) - 0.05 * b * (1 - a) * (a > TIE)], -1)
    flap.append(line)
flap = np.array(flap)
flap[..., 2] = np.maximum(flap[..., 2], 0.015)
tied = mesh("Tent_Flap_Tied", flap.reshape(-1, 3), grid_faces(len(up), n), on("front", 0.5 + (1 - np.tile(b, len(up))) * 0.5 * np.repeat(1 - up, n), np.repeat(up, n)))
r = int(np.argmin(np.abs(up - TIE)))
belt = flap[r]
TAPE = (belt.min(0) + belt.max(0)) / 2, (belt.max(0) - belt.min(0)) / 2

# ---- its colours ----
step("2 of 6: wax, seams, stains and patches")
W = 1024 if QUICK else 2048
H = round(W * 1.0)
u, v = np.meshgrid((np.arange(W) + 0.5) / W, (np.arange(H) + 0.5) / H)
colour, height, glow = np.zeros((H, W, 3)), np.zeros((H, W)), np.zeros((H, W))
LAMP = np.array([-0.10, 0.60, 0.135])  # the flame of the lantern: src/world/camp.rs has it too
for k, (name, (left, low, wide, high, mw, mh)) in enumerate(SHEETS.items()):
    x0, x1, y0, y1 = round(left * W), round((left + wide) * W), round(low * H), round((low + high) * H)
    w, h = x1 - x0, y1 - y0
    a, c = np.meshgrid((np.arange(w) + 0.5) / w * mw, (np.arange(h) + 0.5) / h * mh)
    n = lambda size, octaves, seed: fbm(w, h, (mw / size, mh / size), octaves, seed + 50 * k)
    if name == "roof":
        off = np.abs(c - mh / 2)          # metres from the ridge
        hem = mh / 2 - off
        seams = [np.abs(a - mw * q) for q in (0.333, 0.667)] + [hem - 0.035, a - 0.025, mw - a - 0.025]
        bare = np.exp(-(off / 0.05) ** 2) * 0.5
    else:
        hem = c
        mid = np.abs(a - mw / 2)
        slant = (WIDE * (1 - c / HIGH) - mid)
        seams = [hem - 0.035, slant - 0.03] + ([mid - 0.0] if name == "back" else [mid - 0.03])
        bare = np.zeros_like(a)
    big, mid_, fine = n(1.1, 5, 1), n(0.22, 5, 2), n(0.02, 3, 3)
    base = np.array([0.205, 0.152, 0.082]) * np.ones((h, w, 3))
    tone = 1 + 0.20 * big + 0.13 * mid_ + 0.05 * fine
    base = base * tone[..., None]
    # Faded where the sun has it, darker where wax and hands have been.
    base = base + (np.array([0.33, 0.275, 0.175]) - base) * np.clip(bare + 0.16 * soft(0.05, 0.9, big), 0, 1)[..., None]
    wax = soft(0.25, 0.75, n(0.45, 4, 4))
    base = base * (1 - 0.22 * wax)[..., None]
    # Where water has stood, a dark rim with a paler middle.
    tide = n(0.6, 4, 5)
    rim = np.exp(-((tide - 0.42 + 0.05 * mid_) / 0.05) ** 2) * 0.13 * soft(-0.5, 0.5, n(0.5, 3, 13)) + soft(0.36, 0.6, tide) * 0.07
    base = base * (1 - rim)[..., None]
    # Damp and earth from below, green in it, and splashes.
    wet = soft(0.34, 0.02, hem + 0.10 * mid_ + 0.05 * n(0.07, 3, 6))
    base = base * (1 - 0.45 * wet)[..., None] + np.array([0.030, 0.034, 0.016]) * (wet * 0.5)[..., None]
    drops = soft(0.62, 0.72, n(0.035, 2, 7)) * soft(0.5, 0.05, hem)
    base = base * (1 - 0.35 * drops)[..., None]
    # Weave, just there, a crumple of old folds, seams with two rows of stitches.
    lift = 0.0022 * n(0.16, 4, 8) + 0.0009 * n(0.045, 3, 9)
    for size, much, k_ in ((0.55, 0.0050, 14), (0.24, 0.0024, 15), (0.10, 0.0009, 16)):  # crumpled, in long soft ridges
        q = n(size, 3, k_) + 0.35 * n(size * 0.4, 2, k_ + 20)
        ridge_ = np.exp(-(np.abs(q) / 0.16) ** 1.3)
        lift = lift + much * ridge_
        base = base * (1 + 0.09 * (ridge_ - 0.4))[..., None]
    for q in (0.25, 0.5, 0.75):  # it has been folded away for many winters
        crease = np.exp(-(np.abs(a - mw * q + 0.004 * n(0.3, 2, 11)) / 0.006) ** 2) + (np.exp(-(np.abs(c - mh * (0.1 + 0.8 * q)) / 0.006) ** 2))
        lift = lift + 0.0010 * crease
        base = base * (1 + 0.10 * crease)[..., None]
    for line in seams:
        fell = soft(0.012, 0.009, np.abs(line))
        lift = lift + 0.0016 * fell
        base = base * (1 - 0.16 * soft(0.016, 0.011, np.abs(line)) + 0.05 * fell)[..., None]
        along = c if line is seams[0] and name == "roof" or line is seams[-1] else a
        stitch = soft(0.0018, 0.0009, np.abs(np.abs(line) - 0.007)) * ((along / 0.009) % 1 < 0.6)
        base = base + (np.array([0.40, 0.33, 0.21]) - base) * (0.55 * stitch)[..., None]
    if name == "roof":  # two patches, sewn on by hand
        for (px, py), (lw, lh), turn, hue in (((0.62, 1.05), (0.13, 0.10), 0.12, (0.150, 0.130, 0.085)), ((2.05, 3.45), (0.09, 0.12), -0.2, (0.235, 0.165, 0.085))):
            dx, dy = a - px, c - py
            ex, ey = np.abs(dx * math.cos(turn) + dy * math.sin(turn)) - lw, np.abs(dy * math.cos(turn) - dx * math.sin(turn)) - lh
            d = np.maximum(ex, ey) + 0.004 * n(0.05, 2, 12)
            on_ = soft(0.002, -0.002, d)
            base = base * (1 - on_)[..., None] + (np.array(hue) * tone[..., None]) * on_[..., None]
            lift = lift + 0.0018 * on_
            sew = soft(0.0025, 0.001, np.abs(d + 0.010)) * (((a + c) / 0.018) % 1 < 0.45)
            base = base + (np.array([0.42, 0.36, 0.25]) - base) * (0.8 * sew)[..., None]
            base = base * (1 - 0.3 * np.exp(-(d / 0.004) ** 2))[..., None]
    # How much of the lantern's light comes through here.
    if name == "roof":
        side = (c / mh * 2 - 1)
        at3 = np.stack([side * WIDE, -LONG / 2 + a, HIGH * (1 - np.abs(side))], -1)
        inwards = np.stack([-np.sign(side) * HIGH / SLOPE, 0 * side, -np.ones_like(side) * WIDE / SLOPE], -1)
    else:
        yy = LONG / 2 if name == "back" else -LONG / 2
        at3 = np.stack([a - WIDE, np.full_like(a, yy), c], -1)
        inwards = np.zeros_like(at3)
        inwards[..., 1] = -np.sign(yy)
    to = LAMP - at3
    far = np.linalg.norm(to, axis=-1)
    falls = np.clip((to * inwards).sum(-1) / far, 0, 1) / (far**2 + 0.05)
    glow[y0:y1, x0:x1] = falls * (0.75 + 0.25 * tone) * (1 - 0.45 * np.clip(sum(soft(0.012, 0.009, np.abs(l_)) for l_ in seams), 0, 1)) * (1 - 0.5 * wax * 0.5)
    colour[y0:y1, x0:x1], height[y0:y1, x0:x1] = base, lift
shines = glow / np.percentile(glow, 99.7)
skin = picture("canvas_colour", colour)
rough = picture("canvas_bumps", bumps(height, (LONG, 2 * SLOPE / 0.70)), data=True)
lit = picture("canvas_glow", np.clip(shines, 0, 1)[..., None] ** 0.9 * np.array([1.0, 0.50, 0.16]))
CANVAS = paint("Tent_Canvas", rough=0.82, image=skin, normal=rough, glow=lit)
CANVAS.node_tree.nodes["Principled BSDF"].inputs["Emission Strength"].default_value = 1.0
for o in (roof, back, shut, tied):
    o.data.materials.append(CANVAS)

# ---- wood, rope, pegs ----
step("3 of 6: poles, ropes and pegs")
ASH, ROPE, IRON = paint("Tent_Wood", rough=0.72), paint("Tent_Rope", (0.36, 0.275, 0.165), 0.95), paint("Tent_Iron", (0.040, 0.036, 0.033), 0.62, 0.55)


def pole(a, b, r0, r1, seed):
    """A peeled young ash: not quite straight, thinner at the top, knots where branches were."""
    a, b = np.array(a, float), np.array(b, float)
    n = 40
    k = np.linspace(0, 1, n)[:, None]
    side = np.cross(b - a, (0, 1, 0.01))
    side /= np.linalg.norm(side)
    line = a + (b - a) * k + side * (0.016 * np.sin(k * 5.1 + seed) + 0.006 * np.sin(k * 17 + seed * 2)) * np.sin(np.pi * k)
    r = (r0 + (r1 - r0) * k[:, 0])
    p, f, d = tube(line, r, 14)
    long = np.linalg.norm(b - a)
    tint = np.zeros((len(p), 3))
    knots = [(np.random.default_rng(seed + q).random(), np.random.default_rng(seed + 9 * q).random() * 6.28) for q in range(1, 6)]
    for i in range(len(p)):
        ring, spoke = divmod(i, 14)
        ang, along = spoke / 14 * 6.28, ring / (n - 1)
        g = noise.noise(Vector((math.cos(ang) * 3, math.sin(ang) * 3, along * long * 1.5 + seed))) + 0.5 * noise.noise(Vector((math.cos(ang) * 14, math.sin(ang) * 14, along * long * 2.5)))
        c = np.array([0.33, 0.235, 0.135]) * (1 + 0.28 * g)
        for ka, kb in knots:
            near = math.exp(-((along - ka) * long / 0.02) ** 2 - ((math.cos(ang - kb) - 1) * 4) ** 2)
            c = c * (1 - 0.65 * near)
            p[i] = p[i] + (p[i] - line[ring]) * 0.35 * near
        c = c * (0.55 + 0.45 * float(soft(0, 0.10, np.array(along)))) * (0.82 + 0.18 * float(soft(1.0, 0.93, np.array(along))))
        tint[i] = c
    return p, f, tint


def rope(line, r=0.0045, sides=9):
    line = np.asarray(line, float)
    far = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(line, axis=0), axis=1))])
    n = max(4, int(far[-1] / (0.03 if QUICK else 0.011)))
    even = np.linspace(0, far[-1], n)
    return tube(np.stack([np.interp(even, far, line[:, i]) for i in range(3)], -1), r, sides, 3, 0.055)


def slack(line):
    """The same, its corners rounded as rope rounds them."""
    line = np.asarray(line, float)
    for _ in range(3):
        a, b = line[:-1], line[1:]
        line = np.concatenate([line[:1], np.stack([a * 0.75 + b * 0.25, a * 0.25 + b * 0.75], 1).reshape(-1, 3), line[-1:]])
    return line


def winding(middle, axis, radius, turns, pitch, r=0.0045):
    """Rope round and round something."""
    axis = Vector(axis).normalized()
    a = axis.orthogonal().normalized()
    b_ = axis.cross(a)
    k = np.linspace(0, turns, int(turns * 18))
    return rope([np.array(Vector(middle) + (a * math.cos(q * 6.283) + b_ * math.sin(q * 6.283)) * radius + axis * ((q - turns / 2) * pitch)) for q in k], r, 7)


yf, yb = -LONG / 2, LONG / 2
wood, ropes = [], []
foot, over = WIDE + 0.045, 0.24
for side in (-1, 1):  # crossed in front, so that one can creep in between them
    a = np.array([side * foot, yf - 0.05 + side * 0.022, -0.06])
    peak = np.array([0, yf - 0.05 + side * 0.022, HIGH - 0.005])
    wood.append(pole(a, peak + (peak - a) / np.linalg.norm(peak - a) * over, 0.024, 0.017, 3 + side))
wood.append(pole((0.0, yb + 0.045, -0.05), (0.012, yb + 0.03, HIGH + 0.10), 0.025, 0.019, 11))
for q in (-1, 1):
    ropes.append(winding((0, yf - 0.05, HIGH + 0.012 + q * 0.004), (q * 0.55, 0, 0.84), 0.036, 5, 0.0095))
ropes.append(winding((0.005, yb + 0.035, HIGH - 0.0), (0, 0, 1), 0.027, 4, 0.0095))
# The ridge's rope, seen where it leaves the cloth at both ends.
ropes.append(rope([(0, yf - 0.06, HIGH + 0.012), (0, yf + 0.02, HIGH - 0.002), (0, yf + 0.1, HIGH - 0.018)]))
pegs = []


def peg(at, lean, r=0.013, long=0.26, out=0.10):
    """Whittled from a stick, with a notch for the rope. `lean` is where its top points."""
    at, lean = np.array(at, float), np.array(lean, float) / np.linalg.norm(lean)
    k = np.array([-(long - out), -(long - out) * 0.5, 0, out * 0.45, out * 0.56, out * 0.62, out * 0.74, out * 0.94, out])
    rr = r * np.array([0.15, 0.7, 1, 1, 0.62, 0.62, 1.0, 1.02, 0.80])
    p, f, d = tube(at + lean * k[:, None], rr, 9)
    p = p + np.array([[noise.noise(Vector(q) * 40), noise.noise(Vector(q) * 40 + Vector((5, 0, 0))), 0] for q in p]) * 0.003
    tint = np.array([0.20, 0.145, 0.09]) * np.repeat([0.5, 0.5, 0.6, 1, 0.9, 0.9, 1, 1.05, 1.5], 9)[:, None] * (1 + 0.3 * rng.random((len(p), 1)) - 0.15)
    pegs.append((p, f, tint))
    return at + lean * out * 0.59


def guy(top, ground, sag=0.035):
    """From the top down to a peg, with a loop round it and a wooden runner to draw it tight."""
    top, ground = np.array(top, float), np.array(ground, float)
    off = (ground - top) * (1, 1, 0)
    hook = peg(ground, tuple(off / np.linalg.norm(off) * 0.45 + np.array((0, 0, 1.0))))
    k = np.linspace(0, 1, 30)[:, None]
    line = top + (hook - top) * k - np.array((0, 0, sag)) * 4 * k * (1 - k)
    ropes.append(rope(line))
    ropes.append(winding(hook, (off[0] * 0.4, off[1] * 0.4, 1), 0.0125, 2.5, 0.008))
    run = top + (hook - top) * 0.72 - np.array((0, 0, sag * 0.8))
    way = (hook - top) / np.linalg.norm(hook - top)
    p, f, d = ball((0, 0, 0), (0.011, 0.008, 0.042), rings=9, sides=12, power=(0.35, 0.45))
    q = Vector((0, 0, 1)).rotation_difference(Vector(way)).to_matrix()
    wood.append((p @ np.array(q).T + run, f, np.array([0.27, 0.18, 0.10]) * np.ones((len(p), 1))))
    # The end comes back from the peg through the runner, and hangs.
    side = np.cross(way, (0, 0, 1))
    ropes.append(rope(slack([hook + side * 0.008, run + side * 0.011 + way * 0.05, run + side * 0.010 - way * 0.05, run + side * 0.018 - way * 0.085 - np.array((0, 0, 0.02)), run + side * 0.03 - way * 0.08 - np.array((0, 0, 0.08)), run + side * 0.026 - way * 0.07 - np.array((0, 0, 0.15))])))


guy((0, yf - 0.05, HIGH + 0.02), (0.95, yf - 1.35, 0))
guy((0, yf - 0.05, HIGH + 0.03), (-1.0, yf - 1.30, 0))
guy((0.004, yb + 0.035, HIGH), (0.10, yb + 1.45, 0))
for k in range(6):  # the hem's loops
    for side in (-1, 1):
        ty = yf + LONG * k / 5
        edge = np.array([side * WIDE, ty, 0.02])
        hook = peg((side * (WIDE + 0.075), ty + rng.normal() * 0.01, 0), (side * 0.42, rng.normal() * 0.08, 1), 0.011, 0.22, 0.075)
        ropes.append(rope(slack([edge + (0, -0.018, 0.004), (edge + hook) / 2 + (0, -0.017, 0.006), hook + (side * 0.012, -0.006, 0.0), hook + (side * 0.012, 0.006, 0.0), (edge + hook) / 2 + (0, 0.017, 0.006), edge + (0, 0.018, 0.004)]), 0.0036, 7))
# The tape round the flap that is tied back.
mid, size = TAPE
a = np.linspace(0, 6.283, 26)
ring = np.stack([mid[0] + np.cos(a) * (size[0] + 0.012), mid[1] + np.sin(a) * (size[1] + 0.012), mid[2] + 0.012 * np.sin(a)], -1)
ropes.append(rope(ring, 0.0055))
for q in (-1, 1):
    ropes.append(rope(slack([ring[19] + (0, -0.004, 0), ring[19] + (q * 0.02, -0.018, 0.006), ring[19] + (q * 0.032, -0.016, -0.04), ring[19] + (q * 0.036, -0.012, -0.10 - 0.02 * q)]), 0.004))
poles = join("Tent_Poles", wood, ASH)
lines = join("Tent_Ropes", [(p, f, np.asarray(d)) for p, f, d in ropes], ROPE)
stakes = join("Tent_Pegs", pegs, ASH)

# ---- inside ----
step("4 of 6: bed, blanket and rucksack")
CLOTH = paint("Camp_Cloth", rough=0.95, both=True)
LEATHER = paint("Camp_Leather", (0.105, 0.050, 0.024), 0.58)
n = 30 if QUICK else 60
a, c = np.meshgrid(np.linspace(-1, 1, n), np.linspace(-1, 1, n), indexing="ij")
lie = lambda x, y, k, s: np.array([noise.noise(Vector((p * k, q * k, s))) for p, q in zip(x.ravel(), y.ravel())]).reshape(x.shape)
sheet = np.stack([a * (WIDE - 0.10), c * (LONG / 2 - 0.07) + 0.02, 0.016 + 0.010 * np.clip(lie(a, c, 5, 1) + 0.7 * lie(a, c, 13, 2), -0.6, 1)], -1)
dirt = 1 + 0.25 * lie(a, c, 2.5, 3) + 0.2 * lie(a, c, 9, 4) - 0.35 * soft(-0.55, -1.0, c)
ground = mesh("Tent_Groundsheet", sheet.reshape(-1, 3), grid_faces(n, n), colour=(np.array([0.060, 0.052, 0.036]) * dirt.reshape(-1, 1)), material=CLOTH)
# The bed along the north side: a straw sack in ticking, the head at the back.
BED, LB, WB = (0.50, 0.17), 0.94, 0.33
rows, cols = (40, 22) if QUICK else (84, 46)
v = np.linspace(0, 1, rows)
ringa = np.arange(cols) / cols * 2 * np.pi
P, tint = [], []
for k in v:
    q = k * 2 - 1
    end = (1 - abs(q) ** 9) ** 0.5 if abs(q) < 1 else 0
    for g in ringa:
        ex, ez = np.sign(math.cos(g)) * abs(math.cos(g)) ** 0.55, np.sign(math.sin(g)) * abs(math.sin(g)) ** 0.8
        lump = 0.012 * noise.noise(Vector((ex * 2.2, q * 6, 3))) + 0.007 * noise.noise(Vector((ex * 5, q * 14, 8)))
        P.append((BED[0] + ex * WB * (0.90 + 0.10 * end), BED[1] + q * LB, 0.075 + ez * (0.052 * (0.25 + 0.75 * end) + lump * (ez > 0))))
        stripe = 0.5 + 0.5 * math.cos(ex * 34)
        tint.append(np.array([0.36, 0.33, 0.27]) * (1 - stripe**6) + np.array([0.075, 0.095, 0.15]) * stripe**6)
sack = mesh("Tent_Bed", P, [tuple(f) for f in grid_faces(rows, cols, True)] + [tuple(range(cols))[::-1], tuple(range((rows - 1) * cols, rows * cols))], colour=np.array(tint), material=CLOTH)
# A jersey rolled up for a pillow.
p, f, d = ball((BED[0], BED[1] + LB - 0.17, 0.185), (0.235, 0.115, 0.066), rings=24, sides=36, power=(0.72, 0.8), rough=0.16, seed=5)
p[:, 2] += 0.007 * np.sin(p[:, 0] * 46 + p[:, 1] * 9)
pillow = mesh("Tent_Pillow", p, f, colour=np.array([0.30, 0.265, 0.205]) * (0.85 + 0.2 * np.sin(p[:, 0:1] * 300)), material=CLOTH)
# A wool blanket, thrown over it and turned back at the head.
step_ = 0.045 if QUICK else 0.022
nx, ny = round(1.02 / step_) + 1, round(1.50 / step_) + 1
a, c = np.meshgrid(np.linspace(0, 1, nx), np.linspace(0, 1, ny), indexing="ij")
bx, by = BED[0] - 0.49 + a * 0.89, BED[1] - LB - 0.05 + c * 1.50
fold = BED[1] + 0.33
turned = by > fold
skew = 0.06 * (a - 0.5)
by = np.where(turned, 2 * fold - by + skew * 2, by)
# Laid on by hand, not by the reckoning of cloth, which let it sink through the straw: as high as what is under it, drooping
# no steeper than wool does, with long soft folds, and twice as thick where it is turned back.
from mathutils.bvhtree import BVHTree
under = [BVHTree.FromPolygons([tuple(v_.co) for v_ in o_.data.vertices], [tuple(f_.vertices) for f_ in o_.data.polygons]) for o_ in (ground, sack)]


def top(x, y):
    hits = [t_.ray_cast(Vector((x, y, 1.0)), Vector((0, 0, -1)))[0] for t_ in under]
    return max([h_.z for h_ in hits if h_] or [0.01])


bz = np.array([top(x, y) for x, y in zip(bx.ravel(), by.ravel())]).reshape(nx, ny)
for _ in range(round(0.3 / step_)):  # it spans what is hollow
    for ax in (0, 1):
        for way_ in (1, -1):
            near_ = np.roll(bz, way_, ax)
            edge_ = [slice(None)] * 2
            edge_[ax] = 0 if way_ == 1 else -1
            near_[tuple(edge_)] = -1
            bz = np.maximum(bz, near_ - 1.5 * step_)
ruck_ = 0.5 + 0.5 * np.sin(a * 13 + 3.0 * lie(a, c, 2.2, 31) * 2 + c * 4)
bz = bz + 0.010 + 0.016 * ruck_**2 * (0.4 + 0.6 * np.clip(0.5 + lie(a, c, 3, 32), 0, 1)) + 0.006 * lie(a, c, 9, 33)
bz = np.where(turned, bz + 0.020 + 0.012 * np.clip(1 - np.abs(by - fold) / 0.05, 0, 1), bz)
stripes = np.ones((nx, ny, 3)) * np.array([0.085, 0.105, 0.125])
stripes = np.where(((np.abs(c - 0.90) < 0.035) | (np.abs(c - 0.80) < 0.018) | (np.abs(c - 0.10) < 0.035))[..., None], np.array([0.46, 0.40, 0.29]), stripes)
stripes = stripes * (1 + 0.16 * lie(a, c, 6, 6) + 0.10 * lie(a, c, 40, 7))[..., None]
blanket = mesh("Tent_Blanket", np.stack([bx, by, bz], -1).reshape(-1, 3), grid_faces(nx, ny), colour=stripes.reshape(-1, 3), material=CLOTH)
for o in (ground, sack):
    o.modifiers.clear()
blanket.modifiers.new("smooth", "SMOOTH").iterations = 2
bpy.context.view_layer.objects.active = blanket
bpy.ops.object.modifier_apply(modifier="smooth")

# The rucksack leans in the back on the south side: waxed cotton gone green, two pockets, straps, a rolled coat on top.
RS = np.array((-0.20, 1.02, 0.02))
parts, hues, straps, buckles = [], [], [], []


def bag(at, size, power, seed, hue, rings=30, sides=44, rough=0.10):
    p, f, d = ball((0, 0, 0), size, rings=rings, sides=sides, power=power, rough=rough, seed=seed)
    for i, q in enumerate(p):  # full below, creased where it is drawn in
        w = Vector((q[0] * 9, q[1] * 9, q[2] * 14 + seed))
        p[i] = q * (1 + 0.035 * noise.noise(w) + 0.02 * noise.noise(w * 2.3))
    t_ = np.array([1 + 0.25 * noise.noise(Vector(q) * 7) + 0.12 * noise.noise(Vector(q) * 25) for q in p]) * (0.72 + 0.28 * soft(-1, 0.2, p[:, 2] / size[2]))
    parts.append((p + np.array(at), f, t_))
    hues.append(hue)


OLIVE = (0.115, 0.112, 0.055)
bag((0, 0, 0.225), (0.185, 0.125, 0.225), (0.55, 0.62), 1, OLIVE)
bag((0, -0.012, 0.415), (0.192, 0.140, 0.062), (0.6, 0.6), 2, (0.135, 0.125, 0.062), 20)
bag((-0.10, -0.125, 0.135), (0.072, 0.048, 0.090), (0.5, 0.5), 3, OLIVE, 18, 28)
bag((0.10, -0.125, 0.135), (0.072, 0.048, 0.090), (0.5, 0.5), 4, OLIVE, 18, 28)
for q in (-1, 1):  # flaps of the pockets
    bag((q * 0.10, -0.130, 0.205), (0.078, 0.052, 0.030), (0.5, 0.5), 5 + q, (0.130, 0.122, 0.060), 12, 28)


def strap(line, wide=0.013, thick=0.0022):
    line = np.asarray(line, float)
    far = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(line, axis=0), axis=1))])
    even = np.linspace(0, far[-1], max(6, int(far[-1] / 0.012)))
    line = np.stack([np.interp(even, far, line[:, i]) for i in range(3)], -1)
    for _ in range(3):
        line[1:-1] = (line[:-2] + 2 * line[1:-1] + line[2:]) / 4
    p, f, d = tube(line, 1.0, 8)
    # Flattened: wide along x, thin across.
    m = np.repeat(line, 8, axis=0)
    o_ = p - m
    ahead = np.repeat(np.gradient(line, axis=0), 8, axis=0)
    ahead /= np.linalg.norm(ahead, axis=1, keepdims=True)
    sidew = np.array((1.0, 0, 0)) - ahead * ahead[:, :1]
    sidew /= np.linalg.norm(sidew, axis=1, keepdims=True) + 1e-9
    nrm = np.cross(ahead, sidew)
    along, across = (o_ * sidew).sum(1), (o_ * nrm).sum(1)
    p = m + sidew * (np.sign(along) * np.abs(along) ** 0.4 * wide)[:, None] + nrm * (across * thick)[:, None]
    straps.append((p, f, 0.85 + 0.3 * rng.random(len(p))))


def buckle(at, w=0.019, h=0.015):
    a = np.linspace(0, 6.283, 17)
    sq = lambda c_: np.sign(c_) * np.abs(c_) ** 0.5
    buckles.append(tube(np.array(at) + np.stack([sq(np.cos(a)) * w, 0 * a, sq(np.sin(a)) * h], -1), 0.0022, 6))


for q in (-0.085, 0.085):
    strap([(q, -0.09, 0.468), (q, -0.146, 0.440), (q, -0.158, 0.405), (q, -0.150, 0.350), (q, -0.136, 0.300), (q, -0.138, 0.262)])
    buckle((q, -0.144, 0.318))
    strap([(q * 1.18, -0.155, 0.228), (q * 1.18, -0.187, 0.212), (q * 1.18, -0.184, 0.175), (q * 1.18, -0.178, 0.135)], 0.009)
    buckle((q * 1.18, -0.186, 0.168), 0.013, 0.011)
    strap([(q, 0.10, 0.40), (q * 1.2, 0.165, 0.37), (q * 1.5, 0.19, 0.26), (q * 1.6, 0.165, 0.13), (q * 1.5, 0.10, 0.04)], 0.021, 0.003)
# The rolled coat, held by two straps.
k = np.linspace(-0.235, 0.235, 40)
p, f, d = tube(np.stack([k, 0 * k - 0.01, 0.530 + 0.004 * np.sin(k * 20)], -1), 0.062 * (1 - (np.abs(k) / 0.27) ** 8) ** 0.5, 30)
for i, q in enumerate(p):
    ang = math.atan2(q[2] - 0.53, q[1] + 0.01)
    pull = 1 - 0.10 * (math.exp(-((abs(q[0]) - 0.105) / 0.02) ** 2))
    p[i, 1:] = np.array((-0.01, 0.530)) + (q[1:] - np.array((-0.01, 0.530))) * pull * (1 + 0.05 * noise.noise(Vector((q[0] * 16, ang * 2.2, 2))))
parts.append((p, f, np.array([1 + 0.2 * noise.noise(Vector(q) * 18) for q in p])))
hues.append((0.060, 0.070, 0.090))
for q in (-0.105, 0.105):
    a = np.linspace(-0.2, 6.283 - 0.1, 26)
    strap(np.stack([0 * a + q, -0.01 + np.cos(a) * 0.060, 0.530 + np.sin(a) * 0.060], -1), 0.010)
    buckle((q, -0.073, 0.530), 0.014, 0.011)
lean = Matrix.Translation(Vector(RS)) @ Matrix.Rotation(math.radians(16), 4, "Z") @ Matrix.Rotation(math.radians(-9), 4, "X")
ruck = [join("Ruck_Cloth", parts, CLOTH, hues), join("Ruck_Straps", straps, LEATHER), join("Ruck_Buckles", buckles, paint("Camp_Brass", (0.30, 0.19, 0.07), 0.42, 0.85))]
for o in ruck:
    o.data.transform(lean)
# Beside the bed on a flat stone: the lantern. Its flame is LAMP.
before = set(bpy.data.objects)
file = next(p for p in (HERE / "lantern.glb", HERE / "things/yard/lantern.glb") if p.exists())
bpy.ops.import_scene.gltf(filepath=str(file))
bpy.context.view_layer.update()
come = [o for o in set(bpy.data.objects) - before]
tin = [o for o in come if o.type == "MESH"]
for o in tin:
    o.data.transform(o.matrix_world)
    o.parent, o.matrix_world = None, Matrix()
for o in come:
    if o.type != "MESH":
        print("in the lantern's file:", o.name, [round(q, 3) for q in o.matrix_world.translation])
low = min((Vector(c) for o in tin for c in o.bound_box), key=lambda c: c.z).z
high = max(c[2] for o in tin for c in o.bound_box)
wides = max(c[0] for o in tin for c in o.bound_box) - min(c[0] for o in tin for c in o.bound_box)
print(f"lantern {wides:.3f} wide, from {low:.3f} to {high:.3f}")
LSIZE = 0.27 / (high - low)
p, f, d = ball((LAMP[0], LAMP[1], 0.012), (0.12, 0.095, 0.030), rings=12, sides=20, power=(0.6, 0.8), rough=0.14, seed=9)
STONE = paint("Camp_Stone", rough=0.93)
slab = mesh("Tent_Slab", p, f, colour=np.array([0.135, 0.125, 0.110]) * np.array([1 + 0.3 * noise.noise(Vector(q) * 30) for q in p])[:, None], material=STONE)
put = Matrix.Translation((LAMP[0], LAMP[1], 0.040)) @ Matrix.Rotation(0.6, 4, "Z") @ Matrix.Scale(LSIZE, 4) @ Matrix.Translation((0, 0, -low))
for k, o in enumerate(tin):
    o.data.transform(put)
    o.name = o.data.name = "Tent_Lantern" + ("" if k == 0 else f"_{k}")
print(f"the flame is at {0.040 + (-0.18 - low) * LSIZE:.3f}, if it hangs 18 cm under the ring")

# ---- the kettle on its tripod ----
step("5 of 6: the kettle")
TOP, BOTTOM = 1.52, 0.66  # of the irons, and of the kettle over the ground
irons = []
for k in range(3):
    a = 0.5 + k * 2.0944
    foot_ = np.array((math.cos(a) * 0.93, math.sin(a) * 0.93, -0.05))
    head = np.array((-math.cos(a) * 0.03, -math.sin(a) * 0.03, TOP))
    q = np.linspace(0, 1, 26)[:, None]
    line = foot_ + (head - foot_) * q + np.array((-math.sin(a), math.cos(a), 0)) * (0.010 * np.sin(q * 6 + k))
    r = 0.0085 * (1 + 0.10 * np.sin(np.arange(26) * 2.1 + k)) * np.where(q[:, 0] < 0.05, 0.55, 1)
    irons.append(tube(line, r, 9))
    c = np.linspace(0, 6.283, 15)  # an eye at the top of each
    irons.append(tube(head + np.stack([np.cos(c) * 0.021 * math.cos(a), np.cos(c) * 0.021 * math.sin(a), 0.02 + np.sin(c) * 0.021], -1), 0.0055, 7))
c = np.linspace(0, 6.283, 25)
irons.append(tube(np.stack([np.cos(c) * 0.040, np.sin(c) * 0.040, TOP + 0.012 + 0.006 * np.sin(c * 2)], -1), 0.0050, 7))
KTOP = BOTTOM + 0.36
links = int((TOP - 0.02 - KTOP) / 0.030)
for k in range(links):
    zc = TOP - 0.025 - 0.030 * k
    c = np.linspace(0, 6.283, 13)
    flat = np.stack([np.cos(c) * 0.0095, 0 * c, np.sin(c) * 0.019], -1)
    if k % 2:
        flat = flat[:, [1, 0, 2]]
    irons.append(tube(flat + (0, 0, zc), 0.0026, 6))
c = np.linspace(-0.3, 3.9, 16)
irons.append(tube(np.stack([0 * c, np.cos(c) * 0.014, KTOP + 0.012 + np.sin(c) * 0.014], -1), 0.0036, 6))
rows, cols = 34, 36
prof = np.array([(0.001, 0.004), (0.070, 0.000), (0.098, 0.006), (0.112, 0.022), (0.118, 0.055), (0.114, 0.092), (0.098, 0.124), (0.074, 0.143), (0.062, 0.148), (0.061, 0.153), (0.064, 0.155), (0.060, 0.160), (0.038, 0.171), (0.014, 0.176), (0.009, 0.180), (0.009, 0.188), (0.015, 0.194), (0.015, 0.202), (0.008, 0.207), (0.001, 0.208)])
far = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(prof, axis=0), axis=1))])
q = np.linspace(0, far[-1], rows + 16)
pr, pz = np.interp(q, far, prof[:, 0]), np.interp(q, far, prof[:, 1])
g = np.arange(cols) / cols * 2 * np.pi
P = np.stack([pr[:, None] * np.cos(g), pr[:, None] * np.sin(g), np.broadcast_to(pz[:, None], (len(pr), cols))], -1).reshape(-1, 3)
P = np.array([v * (1 + 0.018 * noise.noise(Vector(v) * 16)) for v in P])
body = (P, [tuple(v) for v in grid_faces(len(pr), cols, True)], np.ones(len(P)))
spout = tube([(0.095, 0, 0.050), (0.135, 0, 0.066), (0.158, 0, 0.100), (0.172, 0, 0.138), (0.190, 0, 0.158)], [0.024, 0.021, 0.016, 0.0125, 0.0115], 14)
bail = tube([(0, math.cos(a_) * 0.098, 0.128 + math.sin(a_) * 0.222) for a_ in np.linspace(0, math.pi, 28)], 0.0040, 8)
grip = tube([(0, math.cos(a_) * 0.099, 0.128 + math.sin(a_) * 0.223) for a_ in np.linspace(1.25, 1.89, 8)], 0.0085, 10)
ears = [ball((0, q_ * 0.099, 0.128), (0.010, 0.006, 0.013), rings=7, sides=10) for q_ in (-1, 1)]
kettle, sooty = [], []
for p, f, d in (body, spout, bail, grip, *ears):
    p = np.asarray(p)
    s_ = np.array([soft(0.13, 0.02, v[2] + 0.035 * noise.noise(Vector(v) * 22)) for v in p])
    enamel = np.array([0.060, 0.085, 0.095]) * (1 - 0.65 * soft(0.19, 0.10, p[:, 2]))[:, None]
    tint = enamel * (1 - s_)[:, None] + np.array([0.010, 0.0095, 0.009]) * s_[:, None]
    kettle.append((p @ np.array(Matrix.Rotation(0.9, 3, "Z")).T + (0, 0, BOTTOM), f, tint))
pot = join("Kettle", kettle, paint("Camp_Enamel", rough=0.46))
stand_ = join("Kettle_Irons", irons, IRON)
# A tin mug that somebody left by the stones.
prof = np.array([(0.001, 0.004), (0.036, 0.002), (0.040, 0.006), (0.041, 0.075), (0.0435, 0.078), (0.041, 0.080), (0.039, 0.076), (0.038, 0.030), (0.030, 0.027), (0.001, 0.027)])
g = np.arange(24) / 24 * 2 * np.pi
P = np.stack([prof[:, :1] * np.cos(g), prof[:, :1] * np.sin(g), np.broadcast_to(prof[:, 1:], (len(prof), 24))], -1).reshape(-1, 3)
hue = np.array([[0.42, 0.40, 0.35] if v[2] < 0.0745 and k // 24 < 8 else [0.035, 0.05, 0.10] if v[2] > 0.0745 else [0.035, 0.017, 0.008] for k, v in enumerate(P)])
hue = hue * np.array([1 - 0.8 * float(noise.noise(Vector(v) * 45) > 0.42) for v in P])[:, None]
handle = tube([(0.040, 0, 0.064), (0.062, 0, 0.062), (0.068, 0, 0.042), (0.058, 0, 0.022), (0.040, 0, 0.020)], 0.0035, 7)
mug = join("Kettle_Mug", [(P + (-0.62, 0.86, 0.004), [tuple(v) for v in grid_faces(len(prof), 24, True)], hue), (handle[0] + (-0.62, 0.86, 0.004), handle[1], np.ones((len(handle[0]), 1)) * (0.42, 0.40, 0.35))], bpy.data.materials["Camp_Enamel"])

# ---- what one bumps into: plain boxes ----
boxes = []


def slab_(a, b, c_, thick):
    """A board through three corners and the fourth they give."""
    a, b, c_ = (np.array(q, float) for q in (a, b, c_))
    n_ = np.cross(b - a, c_ - a)
    n_ *= thick / 2 / np.linalg.norm(n_)
    p = np.array([a - n_, b - n_, b + c_ - a - n_, c_ - n_, a + n_, b + n_, b + c_ - a + n_, c_ + n_])
    boxes.append((p, [(3, 2, 1, 0), (4, 5, 6, 7), (0, 1, 5, 4), (1, 2, 6, 5), (2, 3, 7, 6), (3, 0, 4, 7)], np.ones(8)))


for side in (-1, 1):
    slab_((side * (WIDE + 0.03), yf, -0.1), (side * (WIDE + 0.03), yb, -0.1), (0, yf, HIGH), 0.05)
slab_((-WIDE, yb, 0), (WIDE, yb, 0), (-WIDE, yb, HIGH), 0.05)
slab_((-WIDE - 0.05, yf - 0.05, 0), (-0.42, yf - 0.05, 0), (-WIDE - 0.05, yf - 0.05, 1.0), 0.05)
shell = join("Tent_Shell", boxes, None, smooth=False)
low_ = [ball((BED[0], BED[1], 0.075), (WB, LB, 0.075), rings=5, sides=8), ball((RS[0], RS[1], 0.30), (0.21, 0.19, 0.30), rings=6, sides=10)]
low_shell = join("Tent_Shell_Low", low_, None)

# ---- shade, pictures, files ----
step("6 of 6: shade")
scene.collection.objects.unlink(shell); scene.collection.objects.unlink(low_shell)
kettles = [pot, stand_, mug]
for o in kettles:  # aside, so that they do not shade the tent
    o.data.transform(Matrix.Translation((30, 0, 0)))
for name_, parts_ in (("Tent_Canvas", [roof, back, shut, tied]),):
    bpy.ops.object.select_all(action="DESELECT")
    for o in parts_:
        o.select_set(True)
    bpy.context.view_layer.objects.active = roof
    bpy.ops.object.join()
    roof.name = roof.data.name = name_
# The same cloth seen from within: a skin of its own just inside, or by day it would be as light in there as outside.
inner = roof.copy()
inner.data = roof.data.copy()
inner.name = inner.data.name = "Tent_Lining"
scene.collection.objects.link(inner)
for o, way_ in ((roof, 1), (inner, -1)):
    b_ = bmesh.new()
    b_.from_mesh(o.data)
    b_.normal_update()
    out_ = [f for f in b_.faces if f.normal.dot(f.calc_center_median() - Vector((0, 0, 0.6))) * way_ < 0]
    if out_:
        # Whole parts at a time: a pleat may look inwards here and there.
        seen_, turn_ = set(), []
        wrong = set(out_)
        for f in b_.faces:
            if f in seen_:
                continue
            part_, todo_ = [], [f]
            seen_.add(f)
            while todo_:
                g_ = todo_.pop()
                part_.append(g_)
                for e_ in g_.edges:
                    for h_ in e_.link_faces:
                        if h_ not in seen_:
                            seen_.add(h_)
                            todo_.append(h_)
            if sum(g_ in wrong for g_ in part_) > len(part_) / 2:
                turn_ += part_
        bmesh.ops.reverse_faces(b_, faces=turn_)
    b_.normal_update()
    if way_ < 0:
        for v_ in b_.verts:
            v_.co += v_.normal * 0.003
    b_.to_mesh(o.data)
    b_.free()
bpy.ops.mesh.primitive_plane_add(size=80)
bpy.context.object.name = "Ground"
for o in list(bpy.data.objects):
    if o.type == "MESH" and not o.data.color_attributes:
        o.data.color_attributes.new("Color", "FLOAT_COLOR", "POINT").data.foreach_set("color", np.ones(len(o.data.vertices) * 4, np.float32))
    if o.type == "MESH" and o.data.color_attributes:
        o.data.color_attributes.active_color = o.data.color_attributes[0]
shading.FAR = 3.5
print("shaded", shading.shade([o for o in scene.objects if o.type == "MESH"]), "shapes")
for o in kettles:
    o.data.transform(Matrix.Translation((-30, 0, 0)))
bpy.data.objects.remove(bpy.data.objects["Ground"])
for o in come:
    if o.name in bpy.data.objects and o.type != "MESH":
        bpy.data.objects.remove(o)
scene.collection.objects.link(shell); scene.collection.objects.link(low_shell)
total = 0
for o in sorted(scene.objects, key=lambda o: o.name):
    o.data.calc_loop_triangles()
    total += len(o.data.loop_triangles)
    print(f"{o.name}: {len(o.data.loop_triangles)} triangles", [m.name for m in o.data.materials if m])
print("triangles", total)
for o in scene.objects:
    o.select_set(True)
bpy.ops.export_scene.gltf(filepath=str(OUT / "camp.glb"), export_format="GLB", use_selection=True, export_yup=True, export_texcoords=True, export_normals=True, export_tangents=True,
                          export_materials="EXPORT", export_image_format="JPEG", export_jpeg_quality=88, export_vertex_color="ACTIVE",
                          export_active_vertex_color_when_no_material=True, export_all_vertex_colors=False, export_animations=False)
slim(str(OUT / "camp.glb"))
print(f"camp.glb {(OUT / 'camp.glb').stat().st_size / 1e6:.1f} MB")
for o in (shell, low_shell):
    o.hide_render = True
bpy.ops.wm.save_as_mainfile(filepath=str(OUT / "camp.blend"), compress=True)
