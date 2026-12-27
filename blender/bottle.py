"""The blue bottle on the porch table: blown in a mould, a century old.
Replaces the two cylinders that were part of Cove_Lighthouse_Details, or what an
earlier run made.

    blender --background blender/areas/twinmoon_cove.blend --python blender/bottle.py
    blender --background --python blender/bottle.py -- --alone bottle.blend

Run it after station.py and before props.py. After the photographs in
reference/bottle: a heavy lip put on by hand, a seam that stops below it, a foot
pushed up inside, walls thick at the bottom and thin at the shoulder.
The colour of a vertex tells src/world/glass.rs about the glass there: red how
thick, green how much dust, blue how milky the sea air has made it.
"""

import math
import random
import sys
from pathlib import Path

import bmesh
import bpy
from mathutils import Vector, noise

sys.path.insert(0, str(Path(__file__).resolve().parent / "lib"))
from mindtide import material

OLD, GLASS, CORK = "Cove_Lighthouse_Details", "Glass_Bottle", "Bottle_Cork"
NAMES = ("Porch_Bottle", "Porch_Bottle_Cork")
WAS = "SeaGlass_Bottle"
AT = (11.799, -10.450, 7.4300)  # where the old one stood on the table
ROUND, FULL = 40, 0.0072  # vertices round it; the thickness that counts as 1

# Up the outside: radius, height, thickness of the wall there, in metres.
OUTSIDE = [
    (0.0315, 0.0000, 0.0066), (0.0352, 0.0010, 0.0070), (0.0374, 0.0042, 0.0068), (0.0381, 0.0095, 0.0056),
    (0.0383, 0.0200, 0.0046), (0.0382, 0.0400, 0.0040), (0.0383, 0.0650, 0.0037), (0.0384, 0.0900, 0.0035),
    (0.0385, 0.1120, 0.0033), (0.0383, 0.1260, 0.0031), (0.0372, 0.1370, 0.0031), (0.0345, 0.1465, 0.0032),
    (0.0300, 0.1545, 0.0034), (0.0247, 0.1610, 0.0037), (0.0200, 0.1670, 0.0040), (0.0168, 0.1740, 0.0042),
    (0.0151, 0.1830, 0.0042), (0.0143, 0.1940, 0.0041), (0.0139, 0.2060, 0.0041), (0.0138, 0.2140, 0.0042),
    (0.0142, 0.2163, 0.0050), (0.0168, 0.2180, 0.0066), (0.0182, 0.2215, 0.0072), (0.0181, 0.2262, 0.0070),
    (0.0170, 0.2300, 0.0062), (0.0148, 0.2322, 0.0050), (0.0121, 0.2318, 0.0046), (0.0103, 0.2295, 0.0044),
    (0.0099, 0.2250, 0.0044),
]
# Under it, from the ring it stands on up into the pushed-in foot.
UNDER = [(0.0270, 0.0012, 0.0070), (0.0215, 0.0046, 0.0068), (0.0145, 0.0088, 0.0064), (0.0070, 0.0112, 0.0062)]


def uneven(angle, z):
    """Hand-made: nowhere quite round, and it leans a hair."""
    p = Vector((math.cos(angle) * 1.3, math.sin(angle) * 1.3, z * 16))
    return 1 + 0.011 * noise.noise(p) + 0.005 * noise.noise(p * 2.7 + Vector((7, 1, 3)))


def seam(angle, z):
    """Two halves of a mould, not quite shut. The lip was added after."""
    if not 0.004 < z < 0.208:
        return 0.0
    off = min(abs(math.remainder(angle - a, math.tau)) for a in (0.35, 0.35 + math.pi))
    return math.exp(-((off / 0.055) ** 2)) * min(1, (0.208 - z) / 0.02)


def glass():
    bm = bmesh.new()
    paint = bm.loops.layers.float_color.new("Col")
    marks = {}
    rows = []
    for radius, z, thick in list(reversed(UNDER)) + OUTSIDE:
        row = []
        for i in range(ROUND):
            a = math.tau * i / ROUND
            r = radius * uneven(a, z) + 0.00045 * seam(a, z)
            lean = 0.010 * z
            v = bm.verts.new((r * math.cos(a) + lean, r * math.sin(a) + lean * 0.4, z + (0.0009 * math.sin(a + 1) if z > 0.215 else 0)))
            dust = max(0.0, 0.55 * noise.noise(Vector((v.co.x, v.co.y, z)) * 60) + 0.30) * (1.0 if 0.137 < z < 0.168 or z > 0.222 else 0.35)
            milky = max(0.0, 0.7 - z / 0.05) * 0.5 + max(0.0, noise.noise(Vector((v.co.x, v.co.y, z)) * 34 + Vector((3, 9, 1)))) * 0.4
            marks[v] = (min(1, thick / FULL * (1 + 0.12 * noise.noise(Vector((math.cos(a), math.sin(a), z * 25))))), min(1, dust), min(1, milky), 1)
            row.append(v)
        rows.append(row)
    for low, high in zip(rows, rows[1:]):
        for i in range(ROUND):
            j = (i + 1) % ROUND
            bm.faces.new((low[i], low[j], high[j], high[i]))
    middle = bm.verts.new((0, 0, 0.0118))
    marks[middle] = (0.85, 0.1, 0.3, 1)
    for i in range(ROUND):
        bm.faces.new((middle, rows[0][(i + 1) % ROUND], rows[0][i]))
    bubbles(bm, marks)
    for f in bm.faces:
        f.smooth = True
        for loop in f.loops:
            loop[paint] = marks[loop.vert]
    return bm


def bubbles(bm, marks):
    """Seeds: air caught in the glass, drawn out upwards."""
    r = random.Random(11)
    for _ in range(26):
        z = r.uniform(0.012, 0.150)
        k = next(i for i, o in enumerate(OUTSIDE) if o[1] >= z)
        (r0, z0, _), (r1, z1, _) = OUTSIDE[k - 1], OUTSIDE[k]
        a, size = r.uniform(0, math.tau), r.choice((0.0004, 0.0005, 0.0007, 0.0011))
        out = (r0 + (r1 - r0) * (z - z0) / (z1 - z0)) * uneven(a, z) - size * 0.55
        made = bmesh.ops.create_icosphere(bm, subdivisions=1, radius=size)["verts"]
        for v in made:
            v.co = Vector((v.co.x, v.co.y, v.co.z * 1.7)) + Vector((out * math.cos(a) + 0.01 * z, out * math.sin(a) + 0.004 * z, z))
            marks[v] = (0.05, 0, 0, 1)


def cork():
    """Pushed in by hand, a little crooked, its edge crumbled."""
    bm = bmesh.new()
    paint = bm.loops.layers.float_color.new("Col")
    rows, n = [], 20
    profile = [(0.0092, 0.2170), (0.0097, 0.2290), (0.0103, 0.2330), (0.0107, 0.2400), (0.0105, 0.2436), (0.0096, 0.2448), (0.0052, 0.2451)]
    for radius, z in profile:
        row = []
        for i in range(n):
            a = math.tau * i / n
            p = Vector((math.cos(a), math.sin(a), z * 120))
            r = radius * (1 + 0.030 * noise.noise(p * 1.7) - (0.10 * max(0, noise.noise(p * 2.9 + Vector((4, 4, 4)))) if z > 0.241 else 0))
            row.append(bm.verts.new((r * math.cos(a) + 0.0023 + (z - 0.23) * 0.09, r * math.sin(a) + 0.0009, z + 0.0006 * noise.noise(p * 2.2))))
        rows.append(row)
    for low, high in zip(rows, rows[1:]):
        for i in range(n):
            bm.faces.new((low[i], low[(i + 1) % n], high[(i + 1) % n], high[i]))
    bm.faces.new(rows[-1])
    bmesh.ops.subdivide_edges(bm, edges=bm.edges[:], cuts=1, use_grid_fill=True)
    for f in bm.faces:
        f.smooth = True
        for loop in f.loops:
            p = loop.vert.co
            pores = 1.0 - 0.55 * max(0, noise.noise(p * 900)) - 0.25 * max(0, noise.noise(p * 330))
            loop[paint] = (pores, pores * 0.97, pores * 0.93, 1)
    return bm


def put(name, bm, mat):
    mesh = bpy.data.meshes.new(name)
    bm.normal_update()
    bm.to_mesh(mesh)
    bm.free()
    mesh.materials.append(mat)
    mesh.color_attributes.active_color_name = "Col"
    thing = bpy.data.objects.new(name, mesh)
    thing.location = AT
    thing.rotation_euler.z = 0.9
    # Only what is in "World" is exported.
    (bpy.data.collections.get("World") or bpy.context.scene.collection).objects.link(thing)
    print(f"{name}: {len(mesh.polygons)} faces")
    return thing


def clear():
    """The old bottle, and whatever this made before."""
    for name in NAMES:
        if thing := bpy.data.objects.get(name):
            bpy.data.objects.remove(thing, do_unlink=True)
    old = bpy.data.objects.get(OLD)
    slot = old.data.materials.find(WAS) if old else -1
    if slot < 0:
        return
    bm = bmesh.new()
    bm.from_mesh(old.data)
    gone = [f for f in bm.faces if f.material_index == slot]
    bmesh.ops.delete(bm, geom=gone, context="FACES")
    bm.to_mesh(old.data)
    bm.free()
    print(f"took {len(gone)} faces of the old bottle out of {OLD}")


def build():
    clear()
    clear_glass = material(GLASS, (0.10, 0.36, 0.40), rough=0.06)
    put(NAMES[0], glass(), clear_glass)
    put(NAMES[1], cork(), material(CORK, (0.42, 0.27, 0.15), rough=0.95))


if __name__ == "__main__":
    args = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    alone = "--alone" in args
    if alone:
        bpy.ops.wm.read_factory_settings(use_empty=True)
    build()
    if alone:
        bpy.ops.wm.save_as_mainfile(filepath=str(Path(args[args.index("--alone") + 1]).resolve()))
    else:
        bpy.ops.wm.save_mainfile()
