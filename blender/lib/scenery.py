"""Rocks, trees and driftwood of our own making, planted by blender/make_land.py.

Colour lives on the vertices. In a "Leaf" material alpha is how far the wind
moves that point; in "Rock" it is how open to the sky it is.
"""

import math
import random

import bmesh
import bpy
from mathutils import Matrix, Vector, noise

SHAPES = {"boulder": 5, "pebble": 3, "pine": 4, "driftwood": 3}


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
    return _rock(name, rng, 15, (rng.uniform(0.9, 1.3), rng.uniform(0.7, 1.0), rng.uniform(0.6, 0.95)), 3)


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
    tall = rng.uniform(5.5, 7.5)
    lean = rng.uniform(0.9, 2.0)
    bark = (0.105, 0.062, 0.058)
    sway = lambda p: max(0.0, p.z / tall) ** 2 * 0.5

    def trunk(t):
        bend = math.sin(t * 5 + tall) * 0.22 * t
        return Vector((lean * t**1.6 + bend, 0.35 * math.sin(t * 3.4 + lean) * t, tall * t - 0.25))

    ts = [i / 10 for i in range(11)]
    _tube(bm, paint, [trunk(t) for t in ts], [0.21 * (1 - t) ** 0.8 + 0.035 + 0.14 * max(0, 0.1 - t) * 10 for t in ts], 7, bark, sway)

    pads = [(trunk(1.0) + Vector((0.1, 0, 0.1)), 1.25)]
    for i in range(rng.randint(5, 7)):
        t = 0.48 + 0.48 * i / 6 + rng.uniform(-0.03, 0.03)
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
        flat = Vector((r * 1.12, r, r * 0.36))
        # A dark body, so the clump is never see-through.
        core = bmesh.ops.create_icosphere(bm, subdivisions=2, radius=1.0)["verts"]
        for v in core:
            d = v.co.copy()
            lump = 0.80 + 0.22 * noise.noise(d * 2.3 + c)
            v.co = c + Vector((d.x * flat.x, d.y * flat.y, max(d.z, -0.35) * flat.z)) * lump
            tone = dark.lerp(light, max(0.0, min(1.0, d.z * 0.5 + 0.12)))
            v[paint] = (*tone, sway(v.co) + 0.12)
        # Needles in tufts, combed outwards, up and downwind.
        for _ in range(int(150 * r)):
            u, h = rng.uniform(0, 2 * math.pi), rng.uniform(-0.25, 1.0)
            ring = math.sqrt(max(0.0, 1 - h * h))
            d = Vector((ring * math.cos(u), ring * math.sin(u), h))
            root = c + Vector((d.x * flat.x, d.y * flat.y, d.z * flat.z)) * 0.80
            way = Vector((d.x + 0.30, d.y, d.z * 0.55 + 0.30)).normalized()
            across = way.cross(Vector((rng.gauss(0, 1), rng.gauss(0, 1), rng.gauss(0, 1)))).normalized()
            long, wide = rng.uniform(0.22, 0.42) * r, rng.uniform(0.045, 0.085)
            tone = dark.lerp(light, max(0.0, min(1.0, 0.18 + h * 0.62 + rng.uniform(-0.12, 0.2))))
            tip = root + way * long
            vs = [bm.verts.new(p) for p in (root - across * wide, root + across * wide, tip)]
            for v, k, s in zip(vs, (0.7, 0.7, 1.25), (0.10, 0.10, 0.30)):
                v[paint] = (*(tone * k), sway(tip) + s)
            bm.faces.new(vs)
    me = _finish(name, bm, "Leaf_Pine", True)
    return me


def driftwood(name, rng):
    bm = bmesh.new()
    paint = bm.verts.layers.float_color.new("Color")
    grey = (0.33, 0.27, 0.25)
    long = rng.uniform(1.6, 2.8)
    pts = [Vector((long * (t - 0.5), 0.18 * math.sin(t * 4 + long), 0.10 + 0.16 * t * t)) for t in (0, 0.2, 0.4, 0.6, 0.8, 1.0)]
    _tube(bm, paint, pts, [0.05, 0.11, 0.13, 0.12, 0.09, 0.03], 7, grey, lambda p: 0.0)
    for t, s in ((2, 1), (3, -1), (4, 1)):
        a = pts[t]
        way = Vector((rng.uniform(0.2, 0.5), s * rng.uniform(0.3, 0.6), rng.uniform(0.15, 0.5)))
        _tube(bm, paint, [a, a + way * 0.6, a + way + Vector((0, 0, 0.12))], [0.055, 0.035, 0.01], 5, grey, lambda p: 0.0)
    return _finish(name, bm, "Leaf_Wood", True)


SOLID = {
    "boulder": {"solid": "hull"},
    "pebble": {"solid": "none"},
    "pine": {"solid": "trunk", "trunk_radius": 0.24, "trunk_height": 4.0},
    "driftwood": {"solid": "none"},
}


def plant(things):
    """Replace everything planted last time. Each shape is one mesh, used many times."""
    col = bpy.data.collections.get("Scatter")
    if col is None:
        col = bpy.data.collections.new("Scatter")
        bpy.data.collections["World"].children.link(col)
    for o in list(col.objects):
        bpy.data.objects.remove(o)
    makers = {"boulder": boulder, "pebble": pebble, "pine": pine, "driftwood": driftwood}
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
            spin = (turn - math.pi) * 0.13 if group.kind == "pine" else turn
            tip = 0.0 if group.kind in ("pine", "driftwood") else (turn % 0.5) - 0.25
            o.matrix_world = Matrix.LocRotScale(Vector((x, y, z)), Matrix.Rotation(spin, 3, "Z") @ Matrix.Rotation(tip, 3, "X"), Vector((size,) * 3))
            for k, v in SOLID[group.kind].items():
                o[k] = v
            col.objects.link(o)
            count += 1
    return count
