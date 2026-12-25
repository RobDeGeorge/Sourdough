"""Rocks, trees and driftwood of our own making, planted by blender/make_land.py.

Colour lives on the vertices. In a "Leaf" material alpha is how far the wind
moves that point; in "Rock" it is how open to the sky it is.
"""

import math
import random

import bmesh
import bpy
from mathutils import Matrix, Vector, noise

SHAPES = {"boulder": 5, "pebble": 3, "pine": 7, "bush": 5, "driftwood": 3, "stick": 6, "slab": 6}


def _finish(name, bm, material, smooth):
    me = bpy.data.meshes.new(name)
    bm.normal_update()
    bm.to_mesh(me)
    bm.free()
    m = bpy.data.materials.get(material) or bpy.data.materials.new(material)
    me.materials.append(m)
    for p in me.polygons:
        p.use_smooth = smooth
    me.color_attributes.active_color_index = 0
    me.color_attributes.render_color_index = 0
    return me


def _rock(name, rng, cuts, squash, detail):
    """A lump with flat faces sliced off it, as if split by frost."""
    bm = bmesh.new()
    bmesh.ops.create_icosphere(bm, subdivisions=detail, radius=1.0)
    paint = bm.verts.layers.float_color.new("Color")
    planes = []
    for _ in range(cuts):
        n = Vector((rng.gauss(0, 1), rng.gauss(0, 1), rng.gauss(0.15, 0.8))).normalized()
        planes.append((n, rng.uniform(0.52, 0.86)))
    for v in bm.verts:
        for n, d in planes:
            over = v.co.dot(n) - d
            if over > 0:
                v.co -= n * over
        v.co = Vector((v.co.x * squash[0], v.co.y * squash[1], v.co.z * squash[2]))
        v[paint] = (0.5, 0.5, 0.5, 0.45 + 0.55 * max(0.0, min(1.0, v.co.z / squash[2] + 0.55)))
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=0.02)
    return _finish(name, bm, "Rock", True)


def boulder(name, rng):
    return _rock(name, rng, 15, (rng.uniform(0.9, 1.3), rng.uniform(0.7, 1.0), rng.uniform(0.6, 0.95)), 4)


def pebble(name, rng):
    return _rock(name, rng, 7, (0.17, 0.13, 0.07), 2)


def _tube(bm, paint, points, radii, sides, color, sway):
    rings = []
    for i, (p, r) in enumerate(zip(points, radii)):
        way = (points[min(i + 1, len(points) - 1)] - points[max(i - 1, 0)]).normalized()
        a = way.orthogonal().normalized()
        b = way.cross(a)
        ring = []
        for k in range(sides):
            t = 2 * math.pi * k / sides
            v = bm.verts.new(p + (a * math.cos(t) + b * math.sin(t)) * r)
            light = 0.8 + 0.35 * math.sin(k * 2.4 + i)
            v[paint] = (*[c * light for c in color], sway(p))
            ring.append(v)
        rings.append(ring)
    for r0, r1 in zip(rings, rings[1:]):
        for k in range(sides):
            n = (k + 1) % sides
            bm.faces.new((r0[k], r0[n], r1[n], r1[k]))
    bm.faces.new(rings[-1])


def pine(name, rng):
    """A shore pine: bare leaning trunk, flat clouds of needles held downwind."""
    bm = bmesh.new()
    paint = bm.verts.layers.float_color.new("Color")
    tall = rng.uniform(4.2, 9.0)
    lean = rng.uniform(0.4, 2.4)
    low = rng.uniform(0.28, 0.55)  # where the first limb leaves the trunk
    limbs = rng.randint(5, 9)
    bark = (0.105, 0.062, 0.058)
    sway = lambda p: max(0.0, p.z / tall) ** 2 * 0.5

    def trunk(t):
        bend = math.sin(t * 5 + tall) * 0.22 * t
        return Vector((lean * t**1.6 + bend, 0.35 * math.sin(t * 3.4 + lean) * t, tall * t - 0.25))

    ts = [i / 10 for i in range(11)]
    _tube(bm, paint, [trunk(t) for t in ts], [0.21 * (1 - t) ** 0.8 + 0.035 + 0.14 * max(0, 0.1 - t) * 10 for t in ts], 7, bark, sway)

    pads = [(trunk(1.0) + Vector((0.1, 0, 0.1)), 1.25)]
    for i in range(limbs):
        t = low + (0.96 - low) * i / limbs + rng.uniform(-0.03, 0.03)
        start = trunk(t)
        side = rng.uniform(-1.9, 1.9) if i % 4 else math.pi + rng.uniform(-0.5, 0.5)
        reach = (1.0 - t) * 2.6 + rng.uniform(0.7, 1.2)
        if abs(side) > 2:
            reach *= 0.6  # the windward side stays short
        way = Vector((math.cos(side), math.sin(side), 0.28))
        end = start + way * reach
        mid = start.lerp(end, 0.5) + Vector((0, 0, -0.1))
        _tube(bm, paint, [start, mid, end], [0.07, 0.05, 0.025], 5, bark, sway)
        pads.append((end + Vector((0, 0, 0.1)), rng.uniform(0.85, 1.25) * (1.25 - t * 0.35)))

    dark, light = Vector((0.018, 0.045, 0.045)), Vector((0.085, 0.125, 0.060))
    for c, r in pads:
        flat = Vector((r * 1.12, r, r * 0.46))
        # A dark body, so the clump is never see-through.
        core = bmesh.ops.create_icosphere(bm, subdivisions=2, radius=1.0)["verts"]
        for v in core:
            d = v.co.copy()
            lump = 0.80 + 0.22 * noise.noise(d * 2.3 + c)
            v.co = c + Vector((d.x * flat.x, d.y * flat.y, max(d.z, -0.35) * flat.z)) * lump
            tone = dark.lerp(light, max(0.0, min(1.0, d.z * 0.5 + 0.12)))
            v[paint] = (*tone, sway(v.co) + 0.12)
        # Needles in tufts, combed outwards, up and downwind.
        for _ in range(int(300 * r)):
            u, h = rng.uniform(0, 2 * math.pi), rng.uniform(-0.25, 1.0)
            ring = math.sqrt(max(0.0, 1 - h * h))
            d = Vector((ring * math.cos(u), ring * math.sin(u), h))
            root = c + Vector((d.x * flat.x, d.y * flat.y, d.z * flat.z)) * 0.80
            way = Vector((d.x + 0.30, d.y, d.z * 0.55 + 0.30)).normalized()
            across = way.cross(Vector((rng.gauss(0, 1), rng.gauss(0, 1), rng.gauss(0, 1)))).normalized()
            long, wide = rng.uniform(0.20, 0.38) * r, rng.uniform(0.022, 0.045)
            tone = dark.lerp(light, max(0.0, min(1.0, 0.18 + h * 0.62 + rng.uniform(-0.12, 0.2))))
            tip = root + way * long
            vs = [bm.verts.new(p) for p in (root - across * wide, root + across * wide, tip)]
            for v, k, s in zip(vs, (0.7, 0.7, 1.25), (0.10, 0.10, 0.30)):
                v[paint] = (*(tone * k), sway(tip) + s)
            bm.faces.new(vs)
    me = _finish(name, bm, "Leaf_Pine", True)
    return me


def bush(name, rng):
    """Gorse and its like: a low mound cut to shape by the wind, sparks of flower on it."""
    bm = bmesh.new()
    paint = bm.verts.layers.float_color.new("Color")
    dark, light = Vector((0.020, 0.036, 0.026)), Vector((0.088, 0.115, 0.046))
    mounds = [(Vector((rng.uniform(-0.5, 0.6), rng.uniform(-0.4, 0.4), 0.0)), rng.uniform(0.45, 0.75)) for _ in range(rng.randint(3, 5))]
    for c, r in mounds:
        c.z = r * 0.30
        core = bmesh.ops.create_icosphere(bm, subdivisions=2, radius=1.0)["verts"]
        for v in core:
            d = v.co.copy()
            v.co = c + Vector((d.x * 1.1, d.y, max(d.z, -0.5) * 0.62)) * r * (0.80 + 0.2 * noise.noise(d * 2.6 + c * 3))
            v[paint] = (*dark.lerp(light, max(0.0, d.z * 0.45)), max(0.0, d.z) * 0.12)
        for _ in range(int(330 * r)):
            u, h = rng.uniform(0, 2 * math.pi), rng.uniform(-0.2, 1.0)
            ring = math.sqrt(max(0.0, 1 - h * h))
            d = Vector((ring * math.cos(u), ring * math.sin(u), h))
            root = c + Vector((d.x * 1.1, d.y, d.z * 0.62)) * r * 0.82
            way = Vector((d.x + 0.35, d.y, d.z * 0.7 + 0.35)).normalized()
            across = way.cross(Vector((rng.gauss(0, 1), rng.gauss(0, 1), rng.gauss(0, 1)))).normalized()
            long, wide = rng.uniform(0.10, 0.22), rng.uniform(0.016, 0.034)
            tone = dark.lerp(light, max(0.0, min(1.0, 0.15 + h * 0.6 + rng.uniform(-0.1, 0.25))))
            if h > 0.25 and rng.random() < 0.10:
                tone, long, wide = Vector((0.42, 0.27, 0.035)), 0.05, 0.03
            tip = root + way * long
            for v, k, s in zip([bm.verts.new(p) for p in (root - across * wide, root + across * wide, tip)], (0.7, 0.7, 1.25), (0.05, 0.05, 0.18)):
                v[paint] = (*(tone * k), s)
            bm.faces.new(bm.verts[:][-3:])
    return _finish(name, bm, "Leaf_Bush", True)


def driftwood(name, rng):
    """A bleached trunk that came ashore with its roots still on."""
    bm = bmesh.new()
    paint = bm.verts.layers.float_color.new("Color")
    grey = (0.46, 0.40, 0.37)
    long = rng.uniform(2.6, 4.2)
    still = lambda p: 0.0
    n = 12
    pts = [Vector((long * (i / n - 0.5), 0.14 * math.sin(i * 0.7 + long), 0.13 + 0.10 * math.sin(i * 0.45))) for i in range(n + 1)]
    radii = [0.06 + 0.13 * (i / n) + 0.012 * math.sin(i * 2.6) for i in range(n + 1)]
    _tube(bm, paint, pts, radii, 10, grey, still)
    for i in (3, 5, 7, 8):
        s = rng.choice((-1, 1))
        way = Vector((-rng.uniform(0.2, 0.5), s * rng.uniform(0.25, 0.5), rng.uniform(0.1, 0.45)))
        a = pts[i]
        _tube(bm, paint, [a, a + way * 0.6, a + way], [0.05, 0.035, 0.018], 5, grey, still)
    # The root ball: a fan of twisted, tapering arms.
    hub = pts[-1]
    for k in range(17):
        t = 2 * math.pi * k / 17 + rng.uniform(-0.15, 0.15)
        reach = rng.uniform(0.45, 0.85)
        out = Vector((rng.uniform(0.25, 0.9), math.cos(t), math.sin(t) * 0.85 + 0.12)).normalized()
        bend = Vector((rng.gauss(0, 0.12), rng.gauss(0, 0.12), rng.gauss(0, 0.12)))
        arm = [hub + Vector((-0.12, 0, 0)), hub + out * reach * 0.4, hub + out * reach * 0.75 + bend, hub + out * reach + bend * 2]
        for p in arm:
            p.z = max(p.z, 0.0)
        _tube(bm, paint, arm, [0.10, 0.075, 0.042, 0.010], 6, grey, still)
    return _finish(name, bm, "Leaf_Wood", True)


def stick(name, rng):
    """What the tide leaves in lines along the beach."""
    bm = bmesh.new()
    paint = bm.verts.layers.float_color.new("Color")
    grey = (0.36, 0.31, 0.285)
    long = rng.uniform(0.35, 1.0)
    pts = [Vector((long * (i / 5 - 0.5), 0.05 * math.sin(i * 1.4 + long * 9), 0.018 + 0.02 * (i % 2))) for i in range(6)]
    _tube(bm, paint, pts, [0.010, 0.018, 0.021, 0.018, 0.013, 0.005], 5, grey, lambda p: 0.0)
    a = pts[3]
    _tube(bm, paint, [a, a + Vector((0.09, 0.10, 0.03)), a + Vector((0.2, 0.15, 0.03))], [0.012, 0.009, 0.004], 4, grey, lambda p: 0.0)
    return _finish(name, bm, "Leaf_Wood", True)


def slab(name, rng):
    """A flat paving stone with an uneven outline and worn edges."""
    bm = bmesh.new()
    paint = bm.verts.layers.float_color.new("Color")
    sides = rng.randint(7, 9)
    turn = rng.uniform(0, 6)
    line = [(turn + 2 * math.pi * (k + rng.uniform(-0.28, 0.28)) / sides, rng.uniform(0.84, 1.0)) for k in range(sides)]
    rings = []
    # Down from the middle of the top, over a worn edge, to below the ground.
    for shrink, z, light in ((0.45, 0.047, 1.0), (0.80, 0.045, 1.0), (0.94, 0.034, 1.0), (1.0, 0.008, 0.8), (0.98, -0.16, 0.4)):
        ring = []
        for (t0, r0), (t1, r1) in zip(line, line[1:] + [(line[0][0] + 2 * math.pi, line[0][1])]):
            for j in range(3):
                a = Vector((math.cos(t0) * r0, math.sin(t0) * r0))
                b = Vector((math.cos(t1) * r1, math.sin(t1) * r1))
                q = a.lerp(b, (j + 0.15) / 3.0)
                v = bm.verts.new((q.x * 0.42 * shrink, q.y * 0.33 * shrink, z + 0.006 * noise.noise(Vector((q.x * 2, q.y * 2, turn)))))
                v[paint] = (0.0, 0.5, 0.5, light)  # no red: walked on, so no moss
                ring.append(v)
        rings.append(ring)
    for r0, r1 in zip(rings, rings[1:]):
        for k in range(len(r0)):
            n = (k + 1) % len(r0)
            bm.faces.new((r0[k], r1[k], r1[n], r0[n]))
    bm.faces.new(rings[0])
    return _finish(name, bm, "Rock", True)


SOLID = {
    "boulder": {"solid": "hull"},
    "pebble": {"solid": "none"},
    "pine": {"solid": "trunk", "trunk_radius": 0.24, "trunk_height": 4.0},
    "bush": {"solid": "none"},
    "driftwood": {"solid": "hull"},
    "stick": {"solid": "loose", "density": 500},
    "slab": {"solid": "hull"},
}


def plant(things):
    """Replace everything planted last time. Each shape is one mesh, used many times."""
    col = bpy.data.collections.get("Scatter")
    if col is None:
        col = bpy.data.collections.new("Scatter")
        bpy.data.collections["World"].children.link(col)
    for o in list(col.objects):
        bpy.data.objects.remove(o)
    makers = {"boulder": boulder, "pebble": pebble, "pine": pine, "bush": bush, "driftwood": driftwood, "stick": stick, "slab": slab}
    count = 0
    shapes = {}
    for group in things:
        for x, y, z, turn, size in group.spots:
            which = count % SHAPES[group.kind]
            key = f"{group.kind}_{which + 1}"
            if key not in shapes:
                old = bpy.data.meshes.get(key)
                if old:
                    old.name = key + "_old"
                shapes[key] = makers[group.kind](key, random.Random(which * 71 + len(group.kind)))
            o = bpy.data.objects.new(f"{key}_{count:03d}", shapes[key])
            # Trees keep to the wind; stones lie any way up they like.
            spin = (turn - math.pi) * 0.13 if group.kind in ("pine", "bush") else turn
            tip = 0.0 if group.kind in ("pine", "bush", "driftwood", "stick", "slab") else (turn % 0.5) - 0.25
            o.matrix_world = Matrix.LocRotScale(Vector((x, y, z)), Matrix.Rotation(spin, 3, "Z") @ Matrix.Rotation(tip, 3, "X"), Vector((size,) * 3))
            for k, v in SOLID[group.kind].items():
                o[k] = v
            col.objects.link(o)
            count += 1
    return count
