"""Things to pick up, push, throw and float, and the grain on every board.
Adds to the open .blend, or replaces what an earlier run added.

    blender --background blender/areas/<id>.blend --python blender/props.py
"""

import math
import os
import random
import sys
import traceback
from pathlib import Path

import bmesh
import bpy
import numpy as np
from mathutils import Matrix, Vector

sys.path.insert(0, str(Path(__file__).resolve().parent / "lib"))
from cairn import cairn
from grain import grain
from shade import shade
import worn
from mindtide import each, finish, material

WOOD = {"PBR_DockPlanks", "PBR_DarkTimber"}


def board(bm, size, at, turn=None, bevel=0.004, mat=0, wear=None):
    """One board. `wear` nudges its corners so no two are alike."""
    r = wear or random
    made = bmesh.ops.create_cube(bm, size=1.0)["verts"]
    for v in made:
        v.co = Vector(v.co[i] * size[i] + r.uniform(-1, 1) * 0.0018 for i in range(3))
    edges = each(e for v in made for e in v.link_edges)
    out = bmesh.ops.bevel(bm, geom=edges, offset=bevel, segments=1, affect="EDGES")
    verts = each([v for f in out["faces"] for v in f.verts] + [v for v in made if v.is_valid])
    m = Matrix.Translation(at) @ (turn or Matrix())
    for v in verts:
        v.co = m @ v.co
    for f in each(f for v in verts for f in v.link_faces):
        f.material_index = mat


def wood(name):
    return bpy.data.materials.get(name) or material(name, (0.2, 0.15, 0.1))


def crate(seed=1, size=(0.62, 0.44, 0.36)):
    return worn.crate(f"Own_Crate_{seed}", seed, size, wood("PBR_DockPlanks"), wood("PBR_DarkTimber"), material("Iron_Forged", (0.02, 0.02, 0.022), 0.6, 0.8))


def plain(o, name):
    """Solid as its unworn self. Staves and boards that stick out by a finger's width made a
    pushed barrel tip and lift whoever pushed it. The file keeps these meshes for that alone."""
    if name in bpy.data.meshes:
        o["solid_as"] = name
    elif Path(bpy.data.filepath).stem == "twinmoon_cove":
        raise ValueError(f"the mesh {name} is gone, and {o.name} would be solid as drawn")
    else:
        print(f"note: no mesh {name} here, so {o.name} is solid as drawn")


def barrels():
    """Every barrel its own."""
    for n, o in enumerate(sorted((o for o in bpy.data.objects if o.type == "MESH" and "Barrel" in o.name), key=lambda o: o.name)):
        old, name = o.data, f"Own_Barrel_{n}"
        if name in bpy.data.meshes:
            bpy.data.meshes[name].name = name + "_old"
        o.data = worn.barrel(name, n + 1, wood("PBR_DockPlanks"), material("Iron_Forged", (0.02, 0.02, 0.022), 0.6, 0.8))
        plain(o, "Plain_Barrel")
        if not old.users:
            bpy.data.meshes.remove(old)


def tube(bm, points, radius, mat, sides=6, closed=False):
    """A rope or wire along some points."""
    rings = []
    n = len(points)
    for i, p in enumerate(points):
        a = points[(i - 1) % n] if closed or i else p
        b = points[(i + 1) % n] if closed or i < n - 1 else p
        way = (Vector(b) - Vector(a)).normalized()
        u = way.cross(Vector((0.13, 0.27, 0.95))).normalized()
        v = way.cross(u)
        rings.append([bm.verts.new(Vector(p) + (u * math.cos(k * math.tau / sides) + v * math.sin(k * math.tau / sides)) * radius) for k in range(sides)])
    for i in range(n if closed else n - 1):
        a, b = rings[i], rings[(i + 1) % n]
        for k in range(sides):
            f = bm.faces.new((a[k], a[(k + 1) % sides], b[(k + 1) % sides], b[k]))
            f.material_index = mat
            f.smooth = True


def floorboards(boat):
    """Loose boards laid over the ribs, above the bilge."""
    r = random.Random(9)
    bm = bmesh.new()
    for i in range(-3, 4):
        long = 3.0 - abs(i) * 0.30
        board(bm, (0.125, long, 0.016), (i * 0.134, 0.12 - abs(i) * 0.03, 0.118 + abs(i) * 0.005), wear=r)
    return finish("Own_Floorboards", bm, [wood("PBR_DockPlanks")], 25)


def glass_float(name, color, radius):
    """A blown glass net float in its rope net: slightly squashed, with a seal."""
    glass = material(f"Glass_{name}", color, 0.08)
    rope = material("Rope_Net", (0.23, 0.165, 0.095), 0.95)
    bm = bmesh.new()
    bmesh.ops.create_uvsphere(bm, u_segments=28, v_segments=18, radius=radius)
    for v in bm.verts:
        v.co.z *= 0.965
        v.co *= 1 + 0.012 * math.sin(v.co.x * 41 + v.co.y * 23)
    for f in bm.faces:
        f.smooth = True
    out = radius * 1.03
    on = lambda a, z: (math.cos(a) * math.sqrt(max(1 - z * z, 0)) * out, math.sin(a) * math.sqrt(max(1 - z * z, 0)) * out, z * out * 0.97)
    turns = 7
    for i in range(turns):  # two families of slanting cords make the diamonds
        for way in (-1, 1):
            line = [on(i * math.tau / turns + way * s * 1.35, -math.cos(math.pi * (0.06 + 0.88 * (s + 1) / 2))) for s in np.linspace(-1, 1, 19)]
            tube(bm, line, radius * 0.028, 1, 5)
    for z, thick in ((0.965, 0.055), (-0.965, 0.045)):
        tube(bm, [on(a, z) for a in np.linspace(0, math.tau, 10, endpoint=False)], radius * thick, 1, 6, closed=True)
    tube(bm, [(radius * 0.28 * math.cos(a), 0, out * 0.95 + radius * 0.30 * math.sin(a)) for a in np.linspace(0, math.pi, 9)], radius * 0.05, 1, 6)
    bm.verts.ensure_lookup_table()
    return finish(f"Own_Float_{name}", bm, [glass, rope], 180)


def bucket():
    """Staves, two hoops and a rope handle."""
    r = random.Random(5)
    bm = bmesh.new()
    n, h = 13, 0.27
    for i in range(n):
        a = i * math.tau / n
        turn = Matrix.Rotation(a, 4, "Z") @ Matrix.Rotation(0.13, 4, "Y")
        at = Vector((math.cos(a) * 0.135, math.sin(a) * 0.135, h / 2))
        board(bm, (0.014, math.tau * 0.150 / n - 0.0015, h + r.uniform(-0.004, 0.004)), at, turn, 0.003, wear=r)
    # In slices from the middle: one flat round face is cut into triangles another way on each export.
    bmesh.ops.create_circle(bm, cap_ends=True, cap_tris=True, segments=20, radius=0.122, matrix=Matrix.Translation((0, 0, 0.035)))
    for z, rad in ((0.055, 0.1335), (0.205, 0.153)):
        rings = [[bm.verts.new((math.cos(a) * (rad + o), math.sin(a) * (rad + o), z + d)) for a in np.linspace(0, math.tau, 26, endpoint=False)]
                 for o, d in ((0.0, -0.012), (0.004, -0.012), (0.007, 0.012), (0.002, 0.012))]
        for a, b in zip(rings, rings[1:]):
            for k in range(26):
                bm.faces.new((a[k], a[(k + 1) % 26], b[(k + 1) % 26], b[k])).material_index = 1
    tube(bm, [(0.155 * math.cos(a), 0.01, h - 0.02 + 0.15 * math.sin(a)) for a in np.linspace(0, math.pi, 13)], 0.008, 2)
    return finish("Own_Bucket", bm, [wood("PBR_DockPlanks"), material("Iron_Forged", (0.02, 0.02, 0.022), 0.6, 0.8), material("Rope_Net", (0.23, 0.165, 0.095), 0.95)], 30)


# What goes where: kind, x, y, height above whatever is below, turn.
PLACES = {
    "twinmoon_cove": [
        ("crate1", -2.95, 5.35, 1.07, 0.25), ("crate2", -3.05, 6.05, 1.07, -0.12), ("crate3", -3.05, 6.05, 1.40, -0.06),  # squarely on the one behind: across both it slid off at every start
        ("green", -3.04, 6.04, 1.57, 0.4), ("amber", 4.7, -0.6, None, 0.0), ("blue", 1.6, 2.0, None, 2.0), ("green", -6.4, 0.2, None, 1.0),
        ("crate1", 3.4, 0.9, None, 1.1), ("bucket", -0.95, 12.75, 1.07, 0.3), ("bucket", 8.4, -5.9, None, 1.0),
        ("crate2", 10.39, -13.55, 7.365, 0.5),  # on the porch barrel
    ],
    "workshop": [
        ("crate1", 2.2, 1.0, None, 0.2), ("crate2", 2.9, 1.1, None, -0.3), ("crate3", 2.5, 1.0, 0.40, 0.1),
        ("green", 1.4, 0.4, None, 0.0), ("amber", 3.6, 0.2, None, 0.0), ("blue", 1.0, 1.8, None, 0.0), ("bucket", -2.2, 0.8, None, 0.0),
    ],
}
DENSITY = {"crate": 190, "bucket": 260, "green": 190, "amber": 190, "blue": 190}


def bilge(boat, z=0.105):
    """A dark skin just above the waterline, cut to the inside of the hull, so
    the sea outside is not seen inside."""
    P = np.array([v.co for v in boat.vertices])
    P = P[np.abs(P[:, 2] - z) < 0.10]
    bm = bmesh.new()
    rows = []
    ends = P[:, 1].min(), P[:, 1].max()
    for y in np.linspace(ends[0] + 0.01, ends[1] - 0.10, 24):
        near = P[np.abs(P[:, 1] - y) < 0.16]
        half = max(np.abs(near[:, 0]).max() - 0.035, 0.02) if len(near) else rows[-1][1].co.x
        rows.append([bm.verts.new((s * half, y, z)) for s in (-1, 1)])
    for a, b in zip(rows, rows[1:]):
        bm.faces.new((a[0], a[1], b[1], b[0]))
    return finish("Own_Bilge", bm, [wood("PBR_DarkTimber")], 25)


def lathe(bm, profile, mat, sides=28):
    """Turn (radius, height) pairs about the upright axis."""
    rings = [[bm.verts.new((math.cos(a) * r, math.sin(a) * r, z)) for a in np.linspace(0, math.tau, sides, endpoint=False)] for r, z in profile]
    for a, b in zip(rings, rings[1:]):
        for k in range(sides):
            f = bm.faces.new((a[k], a[(k + 1) % sides], b[(k + 1) % sides], b[k]))
            f.material_index = mat
            f.smooth = True


def lantern(height):
    """A storm lantern: tank, burner, blown globe, wire guard, chimney, two air
    tubes and a bail. Hangs from its origin; the flame is 0.70 of the way down."""
    tin = material("Lantern_Tin", (0.085, 0.080, 0.070), 0.42, 0.75)
    brass = material("Lantern_Brass", (0.42, 0.25, 0.075), 0.34, 0.9)
    glass = material("Lantern_Glass", (0.95, 0.80, 0.55), 0.06)
    b = next(n for n in glass.node_tree.nodes if n.type == "BSDF_PRINCIPLED")
    b.inputs["Alpha"].default_value = 0.045
    glass.surface_render_method = "BLENDED"
    bm = bmesh.new()
    lathe(bm, [(0.001, -1.0), (0.150, -1.0), (0.158, -0.992), (0.158, -0.965), (0.150, -0.955), (0.150, -0.875), (0.142, -0.855), (0.085, -0.835), (0.078, -0.825)], 0)
    lathe(bm, [(0.078, -0.832), (0.098, -0.826), (0.098, -0.806), (0.060, -0.800), (0.040, -0.775), (0.018, -0.765), (0.001, -0.765)], 1)
    lathe(bm, [(0.088, -0.806), (0.112, -0.775), (0.130, -0.725), (0.133, -0.680), (0.122, -0.620), (0.100, -0.560), (0.082, -0.505), (0.080, -0.485)], 2, 32)
    lathe(bm, [(0.078, -0.500), (0.096, -0.496), (0.098, -0.470), (0.085, -0.462), (0.085, -0.425), (0.128, -0.418), (0.130, -0.408), (0.100, -0.375), (0.062, -0.350), (0.055, -0.325), (0.030, -0.310), (0.001, -0.308)], 0)
    for x in (-1, 1):
        tube(bm, [(x * 0.120, 0, -0.900), (x * 0.172, 0, -0.880), (x * 0.192, 0, -0.830), (x * 0.192, 0, -0.460), (x * 0.180, 0, -0.400), (x * 0.140, 0, -0.360), (x * 0.060, 0, -0.350)], 0.0165, 0, 8)
        tube(bm, [(x * 0.092, 0.092, -0.80), (x * 0.107, 0.107, -0.72), (x * 0.107, 0.107, -0.66), (x * 0.075, 0.075, -0.50)], 0.0045, 0, 5)
        tube(bm, [(x * 0.092, -0.092, -0.80), (x * 0.107, -0.107, -0.72), (x * 0.107, -0.107, -0.66), (x * 0.075, -0.075, -0.50)], 0.0045, 0, 5)
        tube(bm, [(x * 0.192, y, -0.44) for y in (-0.012, 0.012)], 0.020, 1, 8)
    tube(bm, [(math.cos(a) * 0.150, math.sin(a) * 0.150, -0.690) for a in np.linspace(0, math.tau, 28, endpoint=False)], 0.0045, 0, 5, closed=True)
    tube(bm, [(0.205 * math.cos(a) * (1 - 0.25 * math.sin(a) ** 4), 0, -0.44 + 0.43 * math.sin(a)) for a in np.linspace(0, math.pi, 21)], 0.0065, 0, 6)
    tube(bm, [(0.150, 0.0, -0.915), (0.180, 0.0, -0.915)], 0.022, 1, 8)
    for v in bm.verts:
        v.co *= height
    return finish("Own_Lantern", bm, [tin, brass, glass], 40)


def log_part(seed, length, radius, flat, bend=0.0, taper=0.0, worn=0.0, bare=0.0):
    """A log split down the middle (or whole, flat=1): the wood, and its bark as
    a second mesh, because bark is painted from other UVs. `bend` sideways and
    `taper` from end to end, as it grew; `worn` how deep the seat is hollowed;
    `bare` how much of the bark has come off."""
    r = random.Random(seed)
    sides, rings = 36, max(6, round(length / 0.055))
    bumps = [(r.randint(2, 5), r.uniform(0, 6), r.uniform(0.01, 0.035), r.uniform(-3, 3)) for _ in range(5)]
    knots = [(r.uniform(-0.42, 0.42) * length, r.uniform(0, math.tau), r.uniform(0.10, 0.20), r.uniform(0.10, 0.22)) for _ in range(3)]
    flakes = [(r.uniform(3, 9), r.randint(1, 4), r.uniform(0, 6)) for _ in range(4)]
    adze = [(r.uniform(5, 26), r.uniform(-14, 14), r.uniform(0, 6)) for _ in range(5)]
    skew = [(r.uniform(-0.22, 0.22), r.uniform(-0.22, 0.22)) for _ in range(2)]
    phase = r.uniform(0, 6)
    lid = flat * radius
    split = r.uniform(-0.3, 0.3) * radius

    def out(t, x):
        q = 1 + sum(a * math.sin(n * t + p + x * w) for n, p, a, w in bumps) - taper * x / length
        for kx, kt, high, wide in knots:
            turn = (t - kt + math.pi) % math.tau - math.pi
            q += high * math.exp(-((x - kx) ** 2 + (turn * radius) ** 2) / (wide * radius * 2) ** 2)
        return radius * q

    def top(x, y):
        """Hewn by hand and sat on since; a long crack runs in from one end."""
        z = lid - worn * math.exp(-(x / (0.27 * length)) ** 2) * (1 - 0.4 * (y / radius) ** 2)
        z += sum(math.sin(x * a + y * b + p) for a, b, p in adze) * 0.0022
        run = max(0.0, x / length + 0.12)
        return z - 0.030 * min(1.0, run * 3) * math.exp(-((y - split - 0.02 * math.sin(x * 5 + phase)) / 0.012) ** 2)

    def curve(me):
        for v in me.vertices:
            u = 2 * v.co.x / length
            v.co.y += bend * (1 - u * u) + 0.18 * bend * math.sin(u * 4 + phase)

    core = bmesh.new()
    rows = []
    for i in range(rings + 1):
        x, end, row = -length / 2 + length * i / rings, i == rings, []
        for k in range(sides):
            t = math.tau * k / sides
            q = out(t, x) - 0.012
            y, z = math.cos(t) * q, math.sin(t) * q
            z = min(z, top(x, y))
            shift = 0.0
            if i in (0, rings):  # sawn by eye, and splintered since
                shift = y * skew[end][0] + z * skew[end][1] + r.uniform(-0.008, 0.008)
            row.append(core.verts.new((x + shift, y, z)))
        rows.append(row)
    for a, b in zip(rows, rows[1:]):
        for k in range(sides):
            core.faces.new((a[k], a[(k + 1) % sides], b[(k + 1) % sides], b[k]))
    core.faces.new(rows[0])
    core.faces.new(rows[-1])
    core = finish(f"Own_LogWood_{seed}", core, [wood("PBR_DockPlanks")], 40)
    curve(core)

    bark = bmesh.new()
    paint, uv = bark.verts.layers.float_color.new("Color"), bark.loops.layers.uv.new("UVMap")
    rows, spots = [], []
    for i in range(rings + 1):
        row, spot = [], []
        for k in range(sides + 1):
            if k == sides:  # the seam: the same place, a whole turn on
                x, kk, ii = spot[0][2], spot[0][0] + sides, spot[0][1]
            else:
                kk = k + r.uniform(-0.32, 0.32)
                ii = min(rings - r.uniform(0.0, 0.35), max(r.uniform(0.0, 0.35), i + r.uniform(-0.32, 0.32)))
                x = -length / 2 + length * ii / rings
            t = math.tau * kk / sides + math.pi / 2
            q = out(t, x) + 0.006
            y, z = math.cos(t) * q, math.sin(t) * q
            near = max(0.0, abs(x) / length * 2 - 0.86) / 0.14
            end = x > 0
            v = bark.verts.new((x + near * (y * skew[end][0] + z * skew[end][1]), y, z))
            v[paint] = (1.0, 0.0, 0.0, 0.0)
            row.append(v)
            spot.append((kk, ii, x))
        rows.append(row)
        spots.append(spot)

    def gone(x, t):
        """Bark comes off in long tongues, first from the ends and the edge of the cut."""
        n = sum(math.sin(x * a + b * t + p) for a, b, p in flakes) / 4
        edge = max(0.0, math.sin(t) * radius - lid + 0.05) / 0.05 if flat < 1 else 0.0
        return n + 0.35 * (abs(x) / length * 2) ** 4 + 0.25 * edge > 1.0 - 1.15 * bare

    for i, (a, b) in enumerate(zip(rows, rows[1:])):
        for k in range(sides):
            four = (a[k], a[k + 1], b[k + 1], b[k])
            if max(v.co.z - top(v.co.x, v.co.y) for v in four) > -0.006:
                continue  # the axe took this
            if bare and gone(-length / 2 + length * (i + 0.5) / rings, math.tau * (k + 0.5) / sides + math.pi / 2):
                continue
            f = bark.faces.new(four)
            for loop, (kk, ii, _) in zip(f.loops, (spots[i][k], spots[i][k + 1], spots[i + 1][k + 1], spots[i + 1][k])):
                loop[uv].uv = (math.tau * radius * kk / sides, length * ii / rings)
    bmesh.ops.delete(bark, geom=[v for v in bark.verts if not v.link_faces], context="VERTS")
    # Thickness, seen at the ends and along the cut.
    faces = list(bark.faces)
    bmesh.ops.recalc_face_normals(bark, faces=faces)
    if sum(f.normal.dot(Vector((0, *f.calc_center_median().yz))) for f in faces) < 0:
        bmesh.ops.reverse_faces(bark, faces=faces)
    me = bpy.data.meshes.new(f"Own_LogBark_{seed}")
    rim = bmesh.ops.extrude_edge_only(bark, edges=[e for e in bark.edges if e.is_boundary])
    for v in [g for g in rim["geom"] if isinstance(g, bmesh.types.BMVert)]:
        off = Vector((0, v.co.y, v.co.z))
        v.co -= off.normalized() * 0.022
        v[paint] = (1.0, 0.0, 0.0, 0.0)
    bark.to_mesh(me)
    bark.free()
    curve(me)
    me.materials.append(bpy.data.materials["Bark"])
    me.shade_smooth()
    me.set_sharp_from_angle(angle=math.radians(50))
    return core, me


def place_seat(world, name, at, turn, wide):
    """Somewhere to sit. +Y of the empty is where you look, `wide` how far along."""
    o = bpy.data.objects.new(f"Seat_{name}", None)
    o.location, o.rotation_euler = at, (0, 0, turn)
    o["kind"], o["wide"] = "seat", wide
    o.empty_display_size = 0.3
    world.objects.link(o)


# Besides the logs by the fire: name, x, y, height (None: whatever is there), turn, width.
SEATS = {
    "twinmoon_cove": [
        ("dock_end", -2.0, 16.22, 1.06, 0.0, 1.6),
        ("ledge", 9.85, -10.05, 6.0, math.radians(45), 1.0),
        ("driftwood", 13.72, 4.07, None, math.radians(10), 0.6),
    ],
}


def round_tower(cuts=2):
    """The tower came in with 32 sides, which show against the sky."""
    o = bpy.data.objects.get("Cove_Lighthouse_Tower")
    if o is None or o.get("rounded"):
        return
    bm = bmesh.new()
    bm.from_mesh(o.data)
    old = set(bm.verts)
    middle = (Vector([min(v.co[i] for v in old) for i in range(3)]) + Vector([max(v.co[i] for v in old) for i in range(3)])) / 2
    out = lambda v: math.hypot(v.co.x - middle.x, v.co.y - middle.y)
    # Edges that run round it: level, and as far out at both ends.
    level = [e for e in bm.edges if abs(e.verts[0].co.z - e.verts[1].co.z) < 0.002
             and abs(out(e.verts[0]) - out(e.verts[1])) < 0.01 and e.calc_length() < 1.2]
    radius = sorted({(round(e.verts[0].co.z, 3), round(out(e.verts[0]), 3)) for e in level})
    bmesh.ops.subdivide_edges(bm, edges=level, cuts=cuts, use_grid_fill=True)
    moved = 0
    for v in bm.verts:
        if v in old:
            continue
        here = out(v)
        # A chord dips at most this far inside its circle.
        fits = [r for z, r in radius if abs(z - v.co.z) < 0.003 and -0.001 < r - here < 0.03]
        if fits:
            grow = min(fits, key=lambda r: r - here) / here
            v.co.x = middle.x + (v.co.x - middle.x) * grow
            v.co.y = middle.y + (v.co.y - middle.y) * grow
            moved += 1
    print("tower rounded:", len(level), "edges,", moved, "points moved of", len(bm.verts) - len(old))
    bm.to_mesh(o.data)
    bm.free()
    o["rounded"] = True


def smooth_copper():
    """The dome came in with every band of it sharp."""
    for o in bpy.data.objects:
        if o.type != "MESH" or "Copper_Patina" not in [m.name for m in o.data.materials if m]:
            continue
        bm = bmesh.new()
        bm.from_mesh(o.data)
        slot = [m.name if m else "" for m in o.data.materials].index("Copper_Patina")
        old = bm.loops.layers.float_vector.get("custom_normal") or bm.loops.layers.int.get("custom_normal")
        for e in bm.edges:
            if e.link_faces and all(f.material_index == slot for f in e.link_faces):
                e.smooth = len(e.link_faces) == 2 and e.calc_face_angle(0) < math.radians(35)
        copper = [v for v in bm.verts if v.link_faces and all(f.material_index == slot for f in v.link_faces)]
        bmesh.ops.remove_doubles(bm, verts=copper, dist=0.0005)
        print("copper", len(copper), "points", "custom normals" if old else "")
        bm.to_mesh(o.data)
        bm.free()
        if o.data.has_custom_normals:
            o.data.normals_split_custom_set([(0, 0, 0)] * len(o.data.loops))


def lay_fire(world):
    """Split logs crossed over a bed of coals, after reference/campfire/02."""
    for o in [o for o in bpy.data.objects if o.name.startswith("Fire_")]:
        bpy.data.objects.remove(o)
    fire = next((o.matrix_world.translation for o in bpy.data.objects if o.get("kind") == "light" and o.get("embers")), None)
    if not fire:
        return
    # The first hearth, made before we had real stones.
    if "Hearthside_Nook" in bpy.data.objects:
        bpy.data.objects.remove(bpy.data.objects["Hearthside_Nook"])
    r = random.Random(12)
    x0, y0 = fire.x, fire.y
    z0 = max(ground(x0 + 0.4 * math.cos(a), y0 + 0.4 * math.sin(a)) for a in np.linspace(0, 6.28, 12)) + 0.02

    # Beach boulders, carried up and set in a ring, a few on top where it was low.
    kinds = sorted({o.data.name for o in bpy.data.objects if o.name.startswith("boulder") and not o.name.startswith("boulder_great")})
    made = []
    for i, name in enumerate(kinds):
        me = bpy.data.meshes[name].copy()
        me.name = f"Own_FireStone_{i}"
        paint = me.color_attributes["Color"]
        for c in paint.data:  # no moss this close to a fire
            c.color = (0.0, c.color[1], c.color[2], c.color[3])
        size = Vector(max(v.co[k] for v in me.vertices) - min(v.co[k] for v in me.vertices) for k in range(3))
        made.append((me, size))
    count, turn = 13, 0.2
    for course, (n, out, tall, lift) in enumerate(((count, 0.70, 0.24, 0.0), (7, 0.69, 0.15, 0.20))):
        for i in range(n):
            t = turn + math.tau * (i + 0.5 * course + r.uniform(-0.10, 0.10)) / count * (1 if not course else 1.7)
            me, size = made[r.randrange(len(made))]
            x, y = x0 + math.cos(t) * out, y0 + math.sin(t) * out
            o = bpy.data.objects.new(f"Fire_Stone_{course}_{i}", me)
            wide = (0.40 if not course else 0.27) * r.uniform(0.92, 1.10)
            o.scale = (wide / size.x, wide * 0.72 / size.y, tall * r.uniform(0.9, 1.15) / size.z)
            o.rotation_euler = (r.uniform(-0.1, 0.1), r.uniform(-0.1, 0.1), t + math.pi / 2 + r.uniform(-0.2, 0.2))
            low = min(v.co.z for v in me.vertices) * o.scale.z
            o.location = (x, y, (min(ground(x, y), z0) - 0.03 if not course else z0 + lift - 0.05) - low)
            o["solid"] = "hull"
            world.objects.link(o)

    logs = bmesh.new()
    def log(a, b, radius):
        a, b = Vector(a), Vector(b)
        way = b - a
        side = way.cross(Vector((0.1, 0.2, 1))).normalized()
        top = side.cross(way.normalized())
        # Split wood: a wedge of a round, never a tube.
        cut = r.uniform(0, 6.28)
        shape = [(cut + t, radius * k) for t, k in ((0, 1.0), (0.5, 1.02), (1.0, 0.98), (1.5, 1.03), (2.0, 0.97), (2.5, 1.0), (3.3, 0.62), (4.1, 0.55), (4.9, 0.66), (5.6, 0.9))]
        rows, n = [], 9
        for i in range(n + 1):
            k = i / n
            p = a.lerp(b, k) + side * 0.012 * math.sin(k * 5 + cut) + top * 0.010 * math.sin(k * 7 + cut)
            eaten = 1 - 0.28 * math.exp(-((k - 0.62) / 0.22) ** 2) * r.uniform(0.6, 1.0)
            rows.append([logs.verts.new(p + (side * math.cos(t) + top * math.sin(t)) * q * eaten * r.uniform(0.94, 1.06)) for t, q in shape])
        m = len(shape)
        for u, v in zip(rows, rows[1:]):
            for j in range(m):
                logs.faces.new((u[j], u[(j + 1) % m], v[(j + 1) % m], v[j]))
        logs.faces.new(rows[0])
        logs.faces.new(rows[-1])

    for turn, reach, foot, tall, radius in ((0.3, 0.46, 0.09, 0.42, 0.062), (1.5, 0.44, 0.10, 0.46, 0.055), (2.6, 0.47, 0.09, 0.40, 0.066),
                                            (3.9, 0.45, 0.10, 0.45, 0.058), (5.1, 0.46, 0.09, 0.43, 0.064)):
        c, s = math.cos(turn), math.sin(turn)
        log((x0 + c * reach, y0 + s * reach, z0 + foot), (x0 - c * 0.10 + s * 0.05, y0 - s * 0.10 - c * 0.05, z0 + tall), radius)
    log((x0 - 0.42, y0 - 0.16, z0 + 0.11), (x0 + 0.40, y0 - 0.22, z0 + 0.13), 0.07)
    log((x0 - 0.30, y0 + 0.28, z0 + 0.11), (x0 + 0.36, y0 + 0.20, z0 + 0.12), 0.06)
    me = finish("Own_FireLogs", logs, [wood("Charred_Log")], 40)
    o = bpy.data.objects.new("Fire_Logs", me)
    o["solid"] = "hull"
    world.objects.link(o)

    coals = bmesh.new()
    rim = 0.53
    for i in range(210):
        q = rim * math.sqrt((i + 0.5) / 210)
        t = i * 2.39996
        size = r.uniform(0.028, 0.058) * (1.1 - 0.35 * q / rim)
        lump = bmesh.ops.create_icosphere(coals, subdivisions=1, radius=size)["verts"]
        squash = Matrix.Diagonal((r.uniform(0.8, 1.5), r.uniform(0.7, 1.1), r.uniform(0.5, 0.9), 1))
        spin = Matrix.Rotation(r.uniform(0, 6.28), 4, Vector((r.gauss(0, 1), r.gauss(0, 1), r.gauss(0, 1))).normalized())
        at = Matrix.Translation((x0 + q * math.cos(t), y0 + q * math.sin(t), z0 + 0.075 * (1 - (q / rim) ** 2) + r.uniform(0.0, 0.025)))
        for v in lump:
            v.co = at @ spin @ squash @ (v.co * r.uniform(0.85, 1.12))
    floor = bmesh.ops.create_circle(coals, cap_ends=True, segments=28, radius=0.56)["verts"]
    for v in floor:
        v.co += Vector((x0, y0, z0 + 0.012))
    me = finish("Own_FireCoals", coals, [wood("Coals")], 30)
    o = bpy.data.objects.new("Fire_Coals", me)
    o["solid"] = "hull"
    world.objects.link(o)
    for me in [m for m in bpy.data.meshes if m.name.startswith("Own_Fire") and not m.users]:
        bpy.data.meshes.remove(me)


# Each bench: its logs, as seed, length, radius, how much is left above the middle,
# bend, taper, wear, bark lost, then where it lies and how it is turned. The top is at 0.44.
BENCHES = (
    (  # half a log that grew crooked, on two rounds that do not match
        (1, 1.86, 0.235, 0.22, 0.075, 0.20, 0.022, 0.42, 0, 0, 0.392, 0.0),
        (2, 0.52, 0.125, 1.5, 0.0, 0.10, 0.0, 0.25, -0.56, 0.02, 0.092, 1.70),
        (3, 0.44, 0.105, 1.5, 0.0, -0.12, 0.0, 0.55, 0.51, -0.02, 0.080, 1.39),
    ),
    (  # a whole trunk, sunk where it lies, hewn flat on top
        (1, 2.10, 0.285, 0.70, -0.10, 0.26, 0.030, 0.50, 0.04, 0, 0.243, 0.05),
    ),
    (  # shorter and thicker, nearly bare
        (1, 1.58, 0.255, 0.15, -0.05, -0.16, 0.026, 0.72, -0.03, 0, 0.405, -0.03),
        (2, 0.47, 0.110, 1.5, 0.0, -0.10, 0.0, 0.60, -0.42, 0.0, 0.083, 1.44),
        (3, 0.55, 0.120, 1.5, 0.0, 0.14, 0.0, 0.30, 0.47, 0.01, 0.088, 1.76),
    ),
)


def log_seats(world):
    """Logs to sit on by the fire, as people drag them there; no two alike."""
    for o in [o for o in bpy.data.objects if o.name.startswith(("Bark_", "Seat_"))]:
        bpy.data.objects.remove(o)
    fire = next((o.matrix_world.translation for o in bpy.data.objects if o.get("kind") == "light" and o.get("embers")), None)
    for n, seat in enumerate(sorted((o for o in bpy.data.objects if "LogSeat" in o.name), key=lambda o: o.name)):
        parts = []
        for seed, length, radius, flat, bend, taper, worn, bare, x, y, z, turn in BENCHES[n % len(BENCHES)]:
            at = Matrix.Translation((x, y, z)) @ Matrix.Rotation(turn, 4, "Z")
            parts.append((log_part(10 * n + seed, length, radius, flat, bend, taper, worn, bare), at))
        whole, skins = bmesh.new(), bmesh.new()
        for (core, bark), at in parts:
            core.transform(at)
            whole.from_mesh(core)
            bark.transform(at)
            skins.from_mesh(bark)
        me = finish(f"Own_LogSeat_{n}", whole, [wood("PBR_DockPlanks")], 40)
        seat.data = me
        skin = bpy.data.meshes.new(f"Own_LogSkin_{n}")
        skins.to_mesh(skin)
        skins.free()
        skin.materials.append(bpy.data.materials["Bark"])
        skin.shade_smooth()
        skin.set_sharp_from_angle(angle=math.radians(50))
        toward = fire - seat.matrix_world.translation if fire else Vector((0, 1, 0))
        side = seat.matrix_world.to_3x3() @ Vector((0, 1, 0))
        face = side if side.dot(toward) > 0 else -side
        place_seat(world, f"log_{n}", seat.matrix_world.translation + Vector((0, 0, 0.44)), math.atan2(-face.x, face.y), 1.2)
        o = bpy.data.objects.new(f"Bark_LogSeat_{n}", skin)
        o.matrix_world = seat.matrix_world
        o["solid"] = "none"
        world.objects.link(o)
    for me in [m for m in bpy.data.meshes if m.name.startswith("Own_Log") and not m.users]:
        bpy.data.meshes.remove(me)


def lantern_piles():
    """Every lantern on the path stands on a pile of its own."""
    for n, o in enumerate(sorted((o for o in bpy.data.objects if o.name.startswith("Plinth_")), key=lambda o: o.name)):
        old = o.data
        o.data = cairn(f"Own_Pile_{n}", n * 37 + 5)
        o["solid"] = "hull"
        if not old.users:
            bpy.data.meshes.remove(old)


def renew_lanterns():
    old = [o for o in bpy.data.objects if o.type == "MESH" and o.name.endswith(("Lantern", *(f"Lantern_{i}" for i in range(1, 9))))]
    if not old:
        return
    tall = -min(v.co.z for v in old[0].data.vertices)
    new = lantern(tall)
    for o in old:
        o.data = new
        o["hang"] = not o.name.startswith("Path")  # those stand on posts
    for o in [o for o in bpy.data.objects if o.name.endswith("_Bulb")]:
        bpy.data.objects.remove(o)


def brackets(dock):
    """Forged arms for the dock lamps: a swan neck, two bands and a scroll."""
    iron = next(i for i, m in enumerate(dock.data.materials) if m.name.startswith("Iron_Forged"))
    bm = bmesh.new()
    bm.from_mesh(dock.data)
    bm.transform(dock.matrix_world)
    todo, posts = dict.fromkeys(f for f in bm.faces if f.material_index == iron), []
    while todo:
        part = [todo.popitem()[0]]
        for f in part:
            for g in each(g for e in f.edges for g in e.link_faces if g in todo):
                del todo[g]
                part.append(g)
        spots = each(v for f in part for v in f.verts)
        low, high = min(v.co.z for v in spots), max(v.co.z for v in spots)
        if 3.55 < low and high > 3.75:  # the cap on a post
            posts.append(sum((v.co for v in spots), Vector()) / len(spots))
        elif low > 2.6:
            bmesh.ops.delete(bm, geom=spots, context="VERTS")
    for post in posts:
        out = 1 if post.x < -2 else -1  # over the boards
        at = lambda a, z: Vector((post.x + out * a, post.y, z))
        def curve(knots, n=26):
            """A smooth line through (out, height) points."""
            line, k = [], [knots[0], *knots, knots[-1]]
            for j in range(1, len(k) - 2):
                for t in [i * (len(knots) - 1) / n for i in range(int(n / (len(knots) - 1)))]:
                    a, b, c, d = k[j - 1], k[j], k[j + 1], k[j + 2]
                    line.append(tuple(0.5 * (2 * b[i] + (c[i] - a[i]) * t + (2 * a[i] - 5 * b[i] + 4 * c[i] - d[i]) * t * t
                                             + (3 * b[i] - a[i] - 3 * c[i] + d[i]) * t**3) for i in (0, 1)))
            return [at(*q) for q in line] + [at(*knots[-1])]
        # Up from the post, over, and down to the hook the lantern hangs on.
        tube(bm, curve([(0.055, 3.20), (0.10, 3.44), (0.28, 3.66), (0.52, 3.72), (0.71, 3.65), (0.775, 3.52), (0.78, 3.415)], 42), 0.017, iron, 8)
        # The scroll: curls at the post, meets the arm from below.
        curl = [(0.150 + 0.050 * (1 - i / 14) * math.cos(2.6 + i * 0.42), 3.105 + 0.050 * (1 - i / 14) * math.sin(2.6 + i * 0.42)) for i in range(12, -1, -1)]
        tube(bm, [at(*q) for q in curl] + curve([curl[-1], (0.085, 3.20), (0.20, 3.40), (0.40, 3.60), (0.52, 3.705)], 24)[1:], 0.011, iron, 7)
        for z in (3.02, 3.26):
            ring = [Vector((post.x + 0.088 * math.cos(k * math.tau / 20), post.y + 0.088 * math.sin(k * math.tau / 20), z)) for k in range(20)]
            for dz in (-0.014, 0.0, 0.014):
                tube(bm, [r + Vector((0, 0, dz)) for r in ring], 0.011, iron, 6, True)
    bm.transform(dock.matrix_world.inverted())
    bm.to_mesh(dock.data)
    bm.free()


def add_floor(boat):
    bm = bmesh.new()
    bm.from_mesh(boat.data)
    extra = floorboards(boat)
    bm.from_mesh(extra)
    first = len(bm.faces)
    bm.from_mesh(bilge(boat.data))
    bm.faces.ensure_lookup_table()
    dark = [m.name for m in boat.data.materials].index("PBR_DarkTimber")
    for f in bm.faces[first:]:
        f.material_index = dark
    bm.to_mesh(boat.data)
    bm.free()
    boat["bilge"] = True


# Lanterns to carry: x, y, height above whatever is below, turn.
HAND_LAMPS = {"twinmoon_cove": [(-2.95, 10.55, 1.07, 0.7)]}


def hand_lamps(world, places):
    """Each brings a point light of its own, which goes where it goes."""
    for o in [o for o in bpy.data.objects if o.name.startswith("hand_lantern")]:
        bpy.data.objects.remove(o)
    mesh = next((o.data for o in bpy.data.objects if o.name.startswith("Path_Lantern")), None)
    for i, (x, y, z, turn) in enumerate(places):
        tall = -min(v.co.z for v in mesh.vertices)
        o = bpy.data.objects.new(f"Prop_lantern_{i}", mesh)
        o.location = (x, y, z + tall + 0.01)
        o.rotation_euler.z = turn
        o["solid"], o["density"] = "loose", 230
        world.objects.link(o)
        light = bpy.data.objects.new(f"hand_lantern_{i + 1}", bpy.data.lights.new(f"hand_lantern_{i + 1}", "POINT"))
        light.data.color, light.data.energy = (1.0, 0.68, 0.28), 230
        light.location = (x, y, o.location.z - tall * 0.70)
        light["kind"] = "light"
        world.objects.link(light)


def oar():
    """Pivot at the origin, blade along +X: loom, leather, a slim blade."""
    bm = bmesh.new()
    rings = []
    shape = [(-0.60, 0.017, 0.017), (-0.595, 0.020, 0.020), (-0.47, 0.018, 0.018), (-0.45, 0.026, 0.026), (0.16, 0.026, 0.026),
             (0.85, 0.020, 0.021), (1.02, 0.017, 0.026), (1.14, 0.012, 0.052), (1.30, 0.009, 0.072), (1.58, 0.007, 0.078), (1.655, 0.006, 0.070), (1.67, 0.004, 0.058)]
    for x, thick, tall in shape:
        rings.append([bm.verts.new((x, math.cos(a) * thick, math.sin(a) * tall)) for a in np.linspace(0, math.tau, 12, endpoint=False)])
    for a, b in zip(rings, rings[1:]):
        for k in range(12):
            bm.faces.new((a[k], b[k], b[(k + 1) % 12], a[(k + 1) % 12]))
    bm.faces.new(rings[0])
    bm.faces.new(rings[-1][::-1])
    first = len(bm.faces)
    leather = [[bm.verts.new((x, math.cos(a) * r, math.sin(a) * r)) for a in np.linspace(0, math.tau, 12, endpoint=False)]
               for x, r in ((-0.11, 0.026), (-0.108, 0.031), (0.10, 0.031), (0.102, 0.026))]
    for a, b in zip(leather, leather[1:]):
        for k in range(12):
            bm.faces.new((a[k], b[k], b[(k + 1) % 12], a[(k + 1) % 12]))
    bm.faces.ensure_lookup_table()
    for f in bm.faces:
        f.smooth = True
        f.material_index = int(f.index >= first or f.index < 0)
    for i, f in enumerate(bm.faces):
        f.material_index = int(i >= first)
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    return finish("Own_Oar", bm, [wood("PBR_DockPlanks"), material("Oar_Leather", (0.10, 0.045, 0.02), 0.8)], 40)


def oars(boat):
    """Take out the oars modelled into the hull; lay a loose pair on the seats."""
    bm = bmesh.new()
    bm.from_mesh(boat.data)
    seen, gone = set(), []
    for v in bm.verts:
        if v in seen:
            continue
        island, stack = [], [v]
        seen.add(v)
        while stack:
            u = stack.pop()
            island.append(u)
            for e in u.link_edges:
                w = e.other_vert(u)
                if w not in seen:
                    seen.add(w)
                    stack.append(w)
        P = np.array([u.co for u in island])
        lo, hi = P.min(0), P.max(0)
        if lo[2] > 0.17 and hi[2] < 0.42 and hi[1] - lo[1] > 0.3 and hi[0] - lo[0] < 0.4 and max(abs(lo[0]), abs(hi[0])) < 0.5:
            print("oar piece out:", lo.round(2), hi.round(2))
            gone += island
    bmesh.ops.delete(bm, geom=gone, context="VERTS")
    bm.to_mesh(boat.data)
    bm.free()
    # Bow to the open sea, ready to go.
    if "oared" not in boat:
        boat.rotation_euler.z = -0.09
        boat["oared"] = True
    made = oar()
    bpy.context.view_layer.update()
    for name, side in (("Oar_L", -1), ("Oar_R", 1)):
        old = bpy.data.objects.get(name)
        if old:
            bpy.data.objects.remove(old)
        o = bpy.data.objects.new(name, made)
        bpy.data.collections["World"].objects.link(o)
        lie = Matrix.Translation((side * 0.27, -0.72, 0.300)) @ Matrix.Rotation(math.pi / 2 + side * 0.05, 4, "Z") @ Matrix.Rotation(math.pi / 2, 4, "X")
        o.matrix_world = boat.matrix_world @ lie
        o["solid"] = "none"
    # A lid the game draws unseen, to keep the sea out of the hull.
    old = bpy.data.objects.get("Dry_Boat")
    if old:
        bpy.data.objects.remove(old)
    lid = bpy.data.objects.new("Dry_Boat", bilge(boat.data, 0.36))
    lid.data.name = "Own_Dry"
    bpy.data.collections["World"].objects.link(lid)
    lid.matrix_world = boat.matrix_world
    lid["solid"] = "none"


def ground(x, y):
    """Height of the land, or of whatever is built over it."""
    bpy.context.view_layer.update()
    dep = bpy.context.evaluated_depsgraph_get()
    top = Vector((x, y, 60))
    while True:
        hit, where, _, _, o, _ = bpy.context.scene.ray_cast(dep, top, Vector((0, 0, -1)))
        if not hit:
            return 0.0
        if not o.name.startswith(("Sea", "pine", "bush", "Grass", "Prop_", "Fire_", "Hearthside_", "Stardust", "Lighthouse_Beacon", "slab")):
            return where.z
        top = where - Vector((0, 0, 0.01))


def main():
    area = Path(bpy.data.filepath).stem
    world = bpy.data.collections["World"]
    for o in [o for o in bpy.data.objects if o.name.startswith("Prop_")]:
        bpy.data.objects.remove(o)
    for me in [m for m in bpy.data.meshes if m.name.startswith(("Own_Crate", "Own_Float", "Own_Bucket", "Own_Floorboards", "Own_Bilge", "Own_Dry", "Own_Oar"))]:
        bpy.data.meshes.remove(me)
    renew_lanterns()
    lantern_piles()
    log_seats(world)
    lay_fire(world)
    smooth_copper()
    round_tower()
    if "LanternDock_Structure" in bpy.data.objects:
        brackets(bpy.data.objects["LanternDock_Structure"])
    if "LanternDock_Planks" in bpy.data.objects:
        deck = bpy.data.objects["LanternDock_Planks"]
        if "Plain_Deck" in bpy.data.meshes:  # worn afresh from the plain boards, so this can be run again and again
            old, deck.data = deck.data, bpy.data.meshes["Plain_Deck"].copy()
            deck["deck_worn"] = 0
            if not old.users:
                bpy.data.meshes.remove(old)
            deck.data.name = "LanternDock_Planks"
        boards = worn.wear_deck(deck)
        if not boards:
            raise ValueError("no board of the dock was found to wear")
        print(f"wore {boards} deck boards")
        plain(deck, "Plain_Deck")
    barrels()
    made = {
        "crate1": crate(1), "crate2": crate(2, (0.56, 0.42, 0.33)), "crate3": crate(3, (0.60, 0.40, 0.17)), "bucket": bucket(),
        "green": glass_float("Green", (0.035, 0.17, 0.12), 0.17), "amber": glass_float("Amber", (0.34, 0.115, 0.018), 0.13),
        "blue": glass_float("Blue", (0.035, 0.115, 0.21), 0.21),
    }
    for i, (what, x, y, z, turn) in enumerate(PLACES.get(area, [])):
        o = bpy.data.objects.new(f"Prop_{what}_{i}", made[what])
        lift = -min(v.co.z for v in made[what].vertices)
        o.location = (x, y, (ground(x, y) if z is None else z) + lift + 0.01)
        o.rotation_euler = (0, 0, turn)
        if z is None:  # lie flat on the slope
            d = 0.2
            up = Vector((ground(x - d, y) - ground(x + d, y), ground(x, y - d) - ground(x, y + d), 2 * d)).normalized()
            o.rotation_euler = (up.to_track_quat("Z", "Y").to_matrix() @ Matrix.Rotation(turn, 3, "Z")).to_euler()
        o["solid"] = "loose"
        o["density"] = DENSITY[what.rstrip("123")]
        if what.startswith("crate"):
            plain(o, f"Plain_Crate_{what[-1]}")
        world.objects.link(o)
    for name, x, y, z, turn, wide in SEATS.get(area, []):
        place_seat(world, name, (x, y, ground(x, y) if z is None else z), turn, wide)
    hand_lamps(world, HAND_LAMPS.get(area, []))
    # The boat used to be only something to read about.
    if "Use_rowboat" in bpy.data.objects:
        bpy.data.objects.remove(bpy.data.objects["Use_rowboat"])
    for o in [o for o in bpy.data.objects if not o.name.startswith(("Oar_", "Dry_"))]:
        if "Barrel" in o.name:
            o["solid"], o["density"] = "loose", 210
        elif "Rowboat" in o.name and o.type == "MESH":
            o["solid"] = "boat"
            if "bilge" not in o:
                add_floor(o)
            oars(o)
        elif o.name.startswith("stick_"):
            o["solid"], o["density"] = "loose", 500
    boards = 0
    for me in {o.data for o in bpy.data.objects if o.type == "MESH"}:
        boards += grain(me, WOOD)
    print(f"shaded {shade(list(bpy.data.objects))} shapes")
    print(f"created {len(PLACES.get(area, []))} props, grain on {boards} boards")
    bpy.context.preferences.filepaths.save_version = 0
    bpy.ops.wm.save_mainfile(compress=True)


try:
    main()
except Exception:
    traceback.print_exc()
    print("PROBLEM: the props were not finished, and nothing was saved")
    sys.stdout.flush()
    os._exit(1)
