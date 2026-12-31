"""Note 136: the arcane book and the desk it lies on, `assets/things/spell-book.glb` for src/world/spells.rs.

    python3 blender/spell_book_paint.py <folder>/paint.png
    scripts/mt spare --cap 3 blender --background --python blender/spell_book.py -- <folder> [look]

Written in the game's axes and turned at the end. The book lies open, its pages to +z, the top of the page +y, the spine along
y through the middle: 0.36 by 0.25 m, the back at z -0.022 (the hand in hands.glb is made to that). The desk stands on its foot
and looks to the hall. spells.rs knows OPENS, LEAF, HIGH and LEANS as well."""
import math
import pathlib
import sys

import bmesh
import bpy
import numpy as np
from mathutils import Matrix, Vector

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE / "lib"))
from slim import slim

ARGS = sys.argv[sys.argv.index("--") + 1:]
OUT = pathlib.Path(ARGS[0])
OPENS, LEAF, HIGH, LEANS = 0.14, 0.016, 1.10, 0.85
WIDE, TALL = 0.164, 0.232
S = 1024
LEFT, RIGHT, EDGE, RIBBON, LEATHER, WOOD = (0, 0, 384, 544), (384, 0, 384, 544), (768, 0, 256, 272), (768, 272, 256, 272), (0, 544, 512, 480), (512, 544, 512, 480)
rng = np.random.default_rng(7)

bpy.ops.wm.read_factory_settings(use_empty=True)


def uv_in(box, u, v):
    """0 to 1 across a field of the picture, from its upper left, a little inside its rim."""
    x, y, w, h = box
    u, v = min(max(u, 0.0), 1.0), min(max(v, 0.0), 1.0)
    return (x + 2 + u * (w - 4)) / S, 1 - (y + 2 + v * (h - 4)) / S


def paint(name, picture=None, colour=(1, 1, 1), rough=0.8, metal=0.0):
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    b = m.node_tree.nodes["Principled BSDF"]
    b.inputs["Base Color"].default_value = (*colour, 1)
    b.inputs["Roughness"].default_value = rough
    b.inputs["Metallic"].default_value = metal
    b.inputs["Specular IOR Level"].default_value = 0.25 if metal == 0 else 0.5
    if picture:
        t = m.node_tree.nodes.new("ShaderNodeTexImage")
        t.image = picture
        m.node_tree.links.new(t.outputs["Color"], b.inputs["Base Color"])
    return m


image = bpy.data.images.load(str(OUT / "paint.png"))
PAPER, DESK = paint("Book_Paper", image, rough=0.92), paint("Book_Desk", image, rough=0.70)
BRASS = paint("Book_Brass", colour=(0.50, 0.31, 0.10), rough=0.42, metal=1.0)


class Pile:
    """Faces with their places on the picture, from many shapes."""

    def __init__(self):
        self.v, self.f, self.uv, self.m, self.flat = [], [], [], [], []

    def add(self, verts, faces, uvs, material=0, turn=None, smooth=True):
        n = len(self.v)
        self.v += [tuple(turn @ Vector(p)) if turn else tuple(p) for p in verts]
        for f, uv in zip(faces, uvs):
            self.f.append([n + i for i in f])
            self.uv.append(uv)
            self.m.append(material)
            self.flat.append(not smooth)

    def make(self, name, materials):
        mesh = bpy.data.meshes.new(name)
        mesh.from_pydata([(x, -z, y) for x, y, z in self.v], [], self.f)
        layer = mesh.uv_layers.new(name="UVMap")
        for poly, uv, m, flat in zip(mesh.polygons, self.uv, self.m, self.flat):
            poly.material_index, poly.use_smooth = m, not flat
            for loop, at in zip(poly.loop_indices, uv):
                layer.data[loop].uv = at
        for m in materials:
            mesh.materials.append(m)
        ob = bpy.data.objects.new(name, mesh)
        bpy.context.collection.objects.link(ob)
        return ob


def block(size, bevel, corners=None):
    """A box with broken edges, or a prism over `corners` (x, y) as thick as size z."""
    bm = bmesh.new()
    if corners is None:
        bmesh.ops.create_cube(bm, size=1.0)
        bmesh.ops.scale(bm, vec=size, verts=bm.verts)
    else:
        rows = [[bm.verts.new((x, y, z)) for x, y in corners] for z in (-size[2] / 2, size[2] / 2)]
        n = len(corners)
        bm.faces.new(rows[0][::-1])
        bm.faces.new(rows[1])
        for i in range(n):
            bm.faces.new([rows[0][i], rows[0][(i + 1) % n], rows[1][(i + 1) % n], rows[1][i]])
    bmesh.ops.bevel(bm, geom=bm.edges, offset=bevel, segments=2, profile=0.6, affect="EDGES")
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    bm.verts.ensure_lookup_table()
    out = [tuple(v.co) for v in bm.verts], [[v.index for v in f.verts] for f in bm.faces], [f.normal.copy() for f in bm.faces]
    bm.free()
    return out


def grained(pile, size, bevel, turn, corners=None, long=None):
    """Wood: its grain runs along the longest side on every face, as a plank is sawn."""
    v, f, normals = block(size, bevel, corners)
    along = int(np.argmax(size)) if long is None else long
    shift = rng.random(2)
    uvs = []
    for face, n in zip(f, normals):
        rest = [k for k in range(3) if k != along]
        across = min(rest, key=lambda k: abs(n[k]))
        off = shift[1] * 0.5 + (0.23 if abs(n[rest[0]]) > 0.7 else 0.0)
        uvs.append([uv_in(WOOD, 0.5 + v[i][along] / 1.10 + (shift[0] - 0.5) * max(0.0, 1 - size[along] / 1.10), 0.25 + off * 0.5 + v[i][across] / 1.03) for i in face])
    pile.add(v, f, uvs, 0, turn)


def leathered(pile, size, bevel, turn):
    v, f, _ = block(size, bevel)
    pile.add(v, f, [[uv_in(LEATHER, 0.5 + v[i][0] * 2.1, 0.5 - v[i][1] * 2.1 + v[i][2]) for i in face] for face in f], 0, turn)


def half(side):
    return Matrix.Rotation(-side * OPENS, 4, "Y")


def surface(x):
    """How high the page lies, so far from the spine."""
    return 0.0142 - 0.0150 * math.exp(-x / 0.011) + 0.0012 * math.sin(math.pi * x / WIDE)


def torn(k, own):
    """A hand's paper was never cut straight: how far its rim is in at a place along it."""
    return 0.0006 + 0.0011 * (0.5 + 0.5 * math.sin(k * 1.9 + own) * math.sin(k * 0.73 + own * 2.1))


def page(pile, side, high, turn, box, back=False, own=0.0):
    """One side of a sheet as a net of NX by NY."""
    nx, ny = 14, 18
    verts, faces, uvs = [], [], []
    for j in range(ny + 1):
        for i in range(nx + 1):
            u, w = i / nx, j / ny
            x = u ** 1.35 * WIDE
            y = (w - 0.5) * TALL
            if i == nx:
                x -= torn(j, own)
            if j in (0, ny):
                y -= math.copysign(torn(i, own + 3 + j), y)
            verts.append((side * x, y, high(x)))
    at = lambda i, j: j * (nx + 1) + i
    for j in range(ny):
        for i in range(nx):
            f = [at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)]
            if (side < 0) != back:
                f.reverse()
            faces.append(f)
            on = []
            for k in f:
                x, y = abs(verts[k][0]) / WIDE, 0.5 - verts[k][1] / TALL
                on.append(uv_in(box, x if box == RIGHT else 1 - x, y))
            uvs.append(on)
    pile.add(verts, faces, uvs, 0, turn)
    # Its rim: from the spine out along the top, down the outside, back along the foot.
    return [verts[at(i, ny)] for i in range(nx + 1)] + [verts[at(nx, j)] for j in range(ny - 1, -1, -1)] + [verts[at(i, 0)] for i in range(nx - 1, -1, -1)]


# ---- the book ----
book = Pile()
for side in (-1, 1):
    turn = half(side)
    rim = page(book, side, surface, turn, RIGHT if side > 0 else LEFT, own=side)
    # The leaves under it, a little out of line with each other.
    levels = [0.0, 0.18, 0.40, 0.62, 0.82, 1.0]
    rows = []
    for k, t in enumerate(levels):
        out = 0.0 if k == 0 else 0.0012 * math.sin(k * 2.4 + side)
        rows.append([(x + side * (out if abs(x) > 0.1 else 0), y * (1 + (out * 6 if abs(y) > 0.1 else 0)), z * (1 - t) + -0.0100 * t if abs(x) > 0.004 else z * (1 - t) - 0.012 * t) for x, y, z in rim])
    n = len(rim)
    far = np.concatenate([[0], np.cumsum([math.dist(a, b) for a, b in zip(rim, rim[1:])])])
    faces, uvs = [], []
    for k in range(len(levels) - 1):
        for i in range(n - 1):
            f = [k * n + i, k * n + i + 1, (k + 1) * n + i + 1, (k + 1) * n + i]
            on = [uv_in(EDGE, far[i % n] / far[-1], levels[k]), uv_in(EDGE, far[i + 1] / far[-1], levels[k]), uv_in(EDGE, far[i + 1] / far[-1], levels[k + 1]), uv_in(EDGE, far[i] / far[-1], levels[k + 1])]
            if side > 0:
                f, on = f[::-1], on[::-1]
            faces.append(f)
            uvs.append(on)
    book.add([p for row in rows for p in row], faces, uvs, 0, turn)
    leathered(book, (0.178, 0.252, 0.0075), 0.0022, turn @ Matrix.Translation((side * 0.0905, 0, -0.0145)))
    for up in (-1, 1):
        # Brass over the corners, held by a stud, and a rounded boss for it to lie on.
        c = [(side * 0.1815, up * 0.1285), (side * 0.1315, up * 0.1285), (side * 0.1400, up * 0.1140), (side * 0.1600, up * 0.1050), (side * 0.1670, up * 0.0860), (side * 0.1815, up * 0.0785)]
        if side * up < 0:
            c.reverse()
        v, f, _ = block((0, 0, 0.0115), 0.0012, c)
        book.add(v, f, [[(0.5, 0.5)] * len(q) for q in f], 1, turn @ Matrix.Translation((0, 0, -0.0145)))
    if side > 0:
        # The clasp, undone.
        for y in (-0.052, 0.052):
            leathered(book, (0.030, 0.017, 0.003), 0.0008, turn @ Matrix.Translation((0.189, y, -0.0125)))
            v, f, _ = block((0.012, 0.022, 0.006), 0.0012)
            book.add(v, f, [[(0.5, 0.5)] * len(q) for q in f], 1, turn @ Matrix.Translation((0.204, y, -0.0125)))
leathered(book, (0.034, 0.252, 0.010), 0.004, Matrix.Translation((0, 0, -0.0170)))
for y in (-0.085, -0.03, 0.03, 0.085):
    leathered(book, (0.036, 0.010, 0.012), 0.003, Matrix.Translation((0, y, -0.0168)))
# A ribbon out of the fold, over the lower edge.
way = [(0.004, 0.110, 0.004), (0.005, 0.03, 0.0045), (0.007, -0.06, 0.005), (0.010, -0.114, 0.0075), (0.012, -0.1235, 0.001), (0.013, -0.128, -0.018), (0.016, -0.150, -0.020), (0.017, -0.171, -0.017)]
v, f, uvs = [], [], []
for i, (x, y, z) in enumerate(way):
    v += [(x - 0.0035, y, z), (x + 0.0035, y, z + 0.0008)]
    if i:
        q = [2 * i - 2, 2 * i, 2 * i + 1, 2 * i - 1]
        on = [uv_in(RIBBON, 0.2 if k % 2 == 0 else 0.5, (k // 2) / len(way)) for k in q]
        f += [q, q[::-1]]
        uvs += [on, on[::-1]]
book.add(v, f, uvs)
book.make("Spell_Book", [PAPER, BRASS])

# ---- the leaf that turns: bent as the air bends it, which spells.rs makes more and less ----
leaf = Pile()
bent = lambda x: -1.55 * x * x
page(leaf, 1, lambda x: bent(x) + 0.0002, None, RIGHT, own=5)
page(leaf, 1, lambda x: bent(x) - 0.0002, None, LEFT, back=True, own=5)
leaf.make("Spell_Book_Leaf", [PAPER])

# ---- the desk ----
desk = Pile()
lies = Matrix.Translation((0, HIGH, 0)) @ Matrix.Rotation(-math.pi / 2, 4, "Y") @ Matrix.Rotation(-LEANS, 4, "X")
for k, (y, wide) in enumerate([(0.0975, 0.095), (0.0, 0.098), (-0.098, 0.096)]):  # three boards, joined
    grained(desk, (0.440, wide, 0.022), 0.0022, lies @ Matrix.Translation((0, y, -0.0335)))
grained(desk, (0.440, 0.018, 0.040), 0.004, lies @ Matrix.Translation((0, -0.1490, -0.0225)))  # the ledge it stands on
for x in (-0.15, 0.15):
    grained(desk, (0.030, 0.250, 0.020), 0.003, lies @ Matrix.Translation((x, 0, -0.0545)))
# A turned post: its grain goes up it.
prof = [(0.045, 0.085), (0.050, 0.110), (0.052, 0.135), (0.040, 0.150), (0.034, 0.165), (0.040, 0.180), (0.047, 0.215), (0.050, 0.270), (0.046, 0.36), (0.037, 0.50), (0.031, 0.66), (0.029, 0.78), (0.036, 0.795), (0.038, 0.812), (0.031, 0.828), (0.030, 0.850), (0.040, 0.885), (0.046, 0.915), (0.046, 1.075)]
round_ = 24
v, f, uvs = [], [], []
for j, (r, y) in enumerate(prof):
    top = j == len(prof) - 1
    for i in range(round_ + 1):
        a = i / round_ * 2 * math.pi
        x, z = r * math.cos(a), r * math.sin(a)
        v.append((x, (HIGH - 0.052 + x * math.tan(LEANS) * -0.0 if top else y) if not top else HIGH - 0.050 / math.cos(LEANS) + x * math.tan(LEANS), z))
        if j and i:
            q = [(j - 1) * (round_ + 1) + i - 1, j * (round_ + 1) + i - 1, j * (round_ + 1) + i, (j - 1) * (round_ + 1) + i]
            f.append(q)
            uvs.append([uv_in(WOOD, 0.02 + v[k][1] / 1.15, 0.1 + 0.30 * ((k % (round_ + 1)) / round_)) for k in q])
desk.add(v, f, uvs)
# Its foot: two beams halved into each other, their ends rounded, on small pads.
for k, deg in enumerate((45, -45)):
    turn = Matrix.Rotation(math.radians(deg), 4, "Y")
    side = [(-0.245, 0.012), (0.245, 0.012), (0.250, 0.030), (0.225, 0.046), (0.150, 0.060), (0.070, 0.088), (-0.070, 0.088), (-0.150, 0.060), (-0.225, 0.046), (-0.250, 0.030)]
    grained(desk, (0.50, 0.09, 0.066), 0.004, turn, side, long=0)
    for x in (-0.215, 0.215):
        grained(desk, (0.060, 0.014, 0.070), 0.002, turn @ Matrix.Translation((x, 0.007, 0)))
desk.make("Spell_Book_Stand", [DESK])

for ob in bpy.data.objects:
    ob.select_set(True)
    print(ob.name, sum(len(p.vertices) - 2 for p in ob.data.polygons), "triangles", [tuple(round(c, 3) for c in b) for b in (ob.bound_box[0], ob.bound_box[6])])
bpy.ops.export_scene.gltf(filepath=str(OUT / "spell-book.glb"), export_format="GLB", use_selection=True, export_yup=True, export_texcoords=True, export_normals=True, export_tangents=False,
                          export_materials="EXPORT", export_image_format="JPEG", export_jpeg_quality=92, export_animations=False)
slim(str(OUT / "spell-book.glb"))
print(f"spell-book.glb {(OUT / 'spell-book.glb').stat().st_size / 1e6:.2f} MB")

if "look" in ARGS:
    objects = {o.name: o for o in bpy.data.objects}
    blender = Matrix(((1, 0, 0, 0), (0, 0, -1, 0), (0, 1, 0, 0), (0, 0, 0, 1)))
    objects["Spell_Book"].matrix_world = blender @ lies @ blender.inverted()
    objects["Spell_Book_Leaf"].matrix_world = blender @ lies @ Matrix.Rotation(-1.1, 4, "Y") @ blender.inverted()
    scene = bpy.context.scene
    scene.render.engine, scene.cycles.device, scene.cycles.samples = "CYCLES", "CPU", 24
    scene.cycles.use_denoising = False
    scene.render.resolution_x, scene.render.resolution_y = 640, 480
    scene.view_settings.view_transform = "AgX"
    world = bpy.data.worlds.new("w")
    scene.world = world
    world.use_nodes = True
    world.node_tree.nodes["Background"].inputs[0].default_value = (0.45, 0.5, 0.55, 1)
    lamp = bpy.data.objects.new("l", bpy.data.lights.new("l", "AREA"))
    lamp.data.energy, lamp.data.size, lamp.location = 60, 1.0, (-1.2, -1.0, 2.6)
    lamp.rotation_euler = (Vector((0, 0, 1)) - lamp.location).to_track_quat("-Z", "Y").to_euler()
    bpy.context.collection.objects.link(lamp)
    cam = bpy.data.objects.new("c", bpy.data.cameras.new("c"))
    bpy.context.collection.objects.link(cam)
    scene.camera = cam
    for name, at, to, lens in [("page", (-0.42, -0.10, 1.55), (0, 0, 1.08), 45), ("desk", (-1.5, -1.0, 1.5), (0, 0, 0.62), 38), ("side", (-0.30, -0.42, 1.22), (0.02, -0.02, 1.08), 45), ("behind", (0.55, -0.40, 1.35), (0, 0, 1.0), 40)]:
        cam.location, cam.data.lens = at, lens
        cam.rotation_euler = (Vector(to) - Vector(at)).to_track_quat("-Z", "Y").to_euler()
        scene.render.filepath = str(OUT / f"look-{name}.png")
        bpy.ops.render.render(write_still=True)
