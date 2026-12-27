"""Shared helpers for Mindtide's Blender scripts, and props of our own making."""

import math

import bmesh
import bpy
from mathutils import Matrix, Vector


def collection(name):
    col = bpy.data.collections.get(name)
    if col is None:
        col = bpy.data.collections.new(name)
        bpy.context.scene.collection.children.link(col)
    return col


def empty(name, where, col, shape="PLAIN_AXES", size=0.5, **tags):
    o = bpy.data.objects.new(name, None)
    o.empty_display_type = shape
    o.empty_display_size = size
    o.location = where
    for key, value in tags.items():
        o[key] = value
    col.objects.link(o)
    return o


def spawn(name, at, look_at, col, id="start"):
    """The green (Y) arrow is where the player looks."""
    o = empty(name, at, col, "ARROWS", 0.8, kind="spawn", id=id)
    way = Vector(look_at) - (Vector(at) + Vector((0, 0, 1.62)))
    o.rotation_mode = "QUATERNION"
    o.rotation_quaternion = way.to_track_quat("Y", "Z")
    return o


def each(things):
    """Every one once, in the order they came. A set of mesh parts has another order in every run,
    and with it the build would come out a little different each time."""
    return list(dict.fromkeys(things))


def material(name, color, rough=0.8, metal=0.0, glow=None):
    m = bpy.data.materials.get(name)
    if m:
        return m
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    b = next(n for n in m.node_tree.nodes if n.type == "BSDF_PRINCIPLED")
    b.inputs["Base Color"].default_value = (*color, 1)
    b.inputs["Roughness"].default_value = rough
    b.inputs["Metallic"].default_value = metal
    if glow:
        b.inputs["Emission Color"].default_value = (*color, 1)
        b.inputs["Emission Strength"].default_value = glow
    return m


def finish(name, bm, materials, smooth_angle=35):
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    me = bpy.data.meshes.new(name)
    bm.to_mesh(me)
    bm.free()
    me.validate()
    for m in materials:
        me.materials.append(m)
    me.shade_smooth()
    me.set_sharp_from_angle(angle=math.radians(smooth_angle))
    return me


def _uv(bm, face, coords):
    """coords are (across, along): our plank textures have their grain along U."""
    layer = bm.loops.layers.uv.verify()
    for loop, (across, along) in zip(face.loops, coords):
        loop[layer].uv = (along, across)


def barrel_mesh(wood, iron, height=0.82, belly=0.29, ends=0.225, staves=16):
    """A coopered barrel: separate bulging staves, iron hoops, sunk heads."""
    name = "Own_Barrel"
    if name in bpy.data.meshes:
        return bpy.data.meshes[name]
    bm = bmesh.new()
    levels = 9

    def radius(t):
        return ends + (belly - ends) * math.sin(math.pi * t) ** 0.8

    for s in range(staves):
        a0 = 2 * math.pi * (s + 0.008) / staves
        a1 = 2 * math.pi * (s + 0.992) / staves
        am = (a0 + a1) / 2
        # each stave sits a hair in or out, as real ones do
        out = 0.0035 * math.sin(s * 2.7)
        rows = []
        for i in range(levels):
            t = i / (levels - 1)
            r = radius(t) + out
            row = []
            for a, bulge in ((a0, -0.006), (am, 0.0), (a1, -0.006)):
                row.append(bm.verts.new(((r + bulge) * math.cos(a), (r + bulge) * math.sin(a), t * height)))
            rows.append(row)
        for i in range(levels - 1):
            for k in range(2):
                f = bm.faces.new((rows[i][k], rows[i][k + 1], rows[i + 1][k + 1], rows[i + 1][k]))
                u = s * 0.13 + k * 0.05
                v0, v1 = i / (levels - 1) * 0.8, (i + 1) / (levels - 1) * 0.8
                _uv(bm, f, ((u, v0), (u + 0.05, v0), (u + 0.05, v1), (u, v1)))
        # rim thickness and the inside lip, top and bottom
        for i, z, inner in ((levels - 1, height, ends - 0.022), (0, 0.0, ends - 0.022)):
            lip = [bm.verts.new((inner * math.cos(a), inner * math.sin(a), z)) for a in (a0, am, a1)]
            low = [bm.verts.new((v.co.x, v.co.y, z + (-0.035 if z else 0.035))) for v in lip]
            for k in range(2):
                f = bm.faces.new((rows[i][k], rows[i][k + 1], lip[k + 1], lip[k]))
                _uv(bm, f, ((0, 0), (0.05, 0), (0.05, 0.03), (0, 0.03)))
                f = bm.faces.new((lip[k], lip[k + 1], low[k + 1], low[k]))
                _uv(bm, f, ((0, 0), (0.05, 0), (0.05, 0.03), (0, 0.03)))
    for z in (height - 0.034, 0.034):
        ring = [bm.verts.new((ends * 0.95 * math.cos(2 * math.pi * k / 32), ends * 0.95 * math.sin(2 * math.pi * k / 32), z)) for k in range(32)]
        f = bm.faces.new(ring)
        _uv(bm, f, [(v.co.x * 1.2, v.co.y * 1.2) for v in ring])
    for t in (0.07, 0.25, 0.75, 0.93):
        half = 0.018 / height
        rings = []
        for dt, lift in ((-half, 0.0), (-half, 0.006), (half, 0.006), (half, 0.0)):
            r = radius(t + dt) + lift + 0.002
            rings.append([bm.verts.new((r * math.cos(2 * math.pi * k / 40), r * math.sin(2 * math.pi * k / 40), (t + dt) * height)) for k in range(40)])
        for a, b in zip(rings, rings[1:]):
            for k in range(40):
                n = (k + 1) % 40
                f = bm.faces.new((a[k], a[n], b[n], b[k]))
                f.material_index = 1
                _uv(bm, f, ((k / 10, 0), (k / 10 + 0.1, 0), (k / 10 + 0.1, 0.04), (k / 10, 0.04)))
    return finish(name, bm, [wood, iron])


def rowboat_mesh(planks, timber, iron, length=3.7, beam=1.42, depth=0.56, strakes=6):
    """A clinker-built skiff: overlapping strakes, ribs, thwarts and oars. The
    bow points along +Y; the origin is on the waterline amidships."""
    name = "Own_Rowboat"
    if name in bpy.data.meshes:
        return bpy.data.meshes[name]
    bm = bmesh.new()
    stations = 23
    draught = 0.17

    def section(t):
        """Half-width, keel height and rail height at t = 0 (stern) .. 1 (bow)."""
        width = (0.66 + 0.34 * math.sin(math.pi * min(t / 0.9, 1.0))) if t < 0.45 else math.cos((t - 0.45) / 0.55 * math.pi / 2) ** 0.62
        keel = 0.30 * max(0.0, (t - 0.72) / 0.28) ** 2.2 + 0.05 * (1 - t) ** 3
        rail = depth + 0.20 * max(0.0, t - 0.4) ** 1.6 + 0.07 * (1 - t) ** 2
        return max(width * beam / 2, 0.02), keel, rail

    def hull(t, u, off=0.0):
        """u = 0 at the keel, 1 at the rail."""
        w, keel, rail = section(t)
        a = u * math.pi / 2
        x = w * math.sin(a) ** 0.72
        z = keel + (rail - keel) * (1 - math.cos(a)) ** 0.86
        n = Vector((math.sin(a) * 0.55 + 0.35 * u, 0, -math.cos(a))).normalized()
        return Vector((x, (t - 0.5) * length, z - draught)) + n * off

    ts = [i / (stations - 1) for i in range(stations)]
    for side in (1, -1):
        flip = lambda v: Vector((v.x * side, v.y, v.z))
        for s in range(strakes):
            u0, u1 = max(0, s / strakes - 0.02), (s + 1) / strakes
            # lower edge stands proud of the strake below
            grid = []
            for t in ts:
                grid.append([bm.verts.new(flip(hull(t, u, o))) for u, o in
                             ((u0, 0.020), ((u0 + u1) / 2, 0.012), (u1, 0.004), (u1, -0.014), ((u0 + u1) / 2, -0.006), (u0, 0.0))])
            for i in range(stations - 1):
                for k in range(6):
                    n = (k + 1) % 6
                    f = bm.faces.new((grid[i][k], grid[i + 1][k], grid[i + 1][n], grid[i][n]))
                    v = s * 0.21 + k * 0.05
                    _uv(bm, f, ((v, ts[i] * 1.8), (v, ts[i + 1] * 1.8), (v + 0.05, ts[i + 1] * 1.8), (v + 0.05, ts[i] * 1.8)))

    def bar(a, b, w, h, mat=1, up=Vector((0, 0, 1))):
        a, b = Vector(a), Vector(b)
        way = (b - a).normalized()
        side = way.cross(up).normalized()
        top = side.cross(way).normalized()
        ends_ = [[bm.verts.new(p + side * sx * w / 2 + top * sz * h / 2) for sx, sz in ((-1, -1), (1, -1), (1, 1), (-1, 1))] for p in (a, b)]
        span = (b - a).length
        for k in range(4):
            n = (k + 1) % 4
            f = bm.faces.new((ends_[0][k], ends_[0][n], ends_[1][n], ends_[1][k]))
            f.material_index = mat
            _uv(bm, f, ((0, 0), (w, 0), (w, span * 0.5), (0, span * 0.5)))
        for e in ends_:
            f = bm.faces.new(e)
            f.material_index = mat
            _uv(bm, f, ((0, 0), (w, 0), (w, h), (0, h)))

    def path(points, w, h, mat=1, up=Vector((0, 0, 1))):
        for a, b in zip(points, points[1:]):
            bar(a, b, w, h, mat, up)

    # rails, keel and stem
    for side in (1, -1):
        path([Vector((hull(t, 1).x * side, hull(t, 1).y, hull(t, 1).z + 0.012)) for t in ts], 0.06, 0.035)
    path([Vector((0, hull(t, 0).y, hull(t, 0).z - 0.03)) for t in ts], 0.05, 0.07)
    bow = hull(1, 1)
    path([Vector((0, bow.y + 0.01, hull(1, 0).z - 0.05)), Vector((0, bow.y + 0.035, bow.z + 0.09))], 0.07, 0.08, up=Vector((0, 1, 0)))
    # transom
    edge = [hull(0, u, 0.01) for u in (0, 0.2, 0.4, 0.6, 0.8, 1.0)]
    for dy in (0.0, 0.035):
        ring = [bm.verts.new((p.x, p.y - 0.01 + dy, p.z)) for p in edge] + [bm.verts.new((-p.x, p.y - 0.01 + dy, p.z)) for p in reversed(edge)]
        f = bm.faces.new(ring)
        _uv(bm, f, [(v.co.x * 0.7, v.co.z * 0.7) for v in ring])
    # ribs
    for t in (0.14, 0.26, 0.38, 0.50, 0.62, 0.74, 0.85):
        for side in (1, -1):
            path([Vector((hull(t, u, -0.022).x * side, hull(t, u, -0.022).y, hull(t, u, -0.022).z)) for u in (0.02, 0.25, 0.5, 0.75, 0.98)], 0.035, 0.026, up=Vector((0, 1, 0)))
    # floor boards
    for x in (-0.24, -0.08, 0.08, 0.24):
        bar((x, -length * 0.38, -draught + 0.10), (x, length * 0.26, -draught + 0.12), 0.14, 0.018, 0)
    # seats
    for t in (0.10, 0.42, 0.70):
        w = hull(t, 0.72).x
        z = hull(t, 0.72).z + 0.03
        y = hull(t, 0).y
        bar((-w, y, z), (w, y, z), 0.24, 0.032, 0)
    # oars laid along the seats, and the oarlocks
    for side in (1, -1):
        x = 0.27 * side
        bar((x, -1.05, 0.22), (x * 0.9, 1.05, 0.33), 0.042, 0.042)
        bar((x, -1.05, 0.22), (x * 1.02, -1.52, 0.195), 0.13, 0.018, 0)
        lock = hull(0.52, 1)
        bar((lock.x * side, lock.y, lock.z), (lock.x * side, lock.y, lock.z + 0.10), 0.03, 0.03, 2, up=Vector((0, 1, 0)))
    return finish(name, bm, [planks, timber, iron], 40)


def log_seat_mesh(bark, wood, length=1.7, radius=0.23):
    """Half a log, flat side up, on two short rounds."""
    name = "Own_LogSeat"
    if name in bpy.data.meshes:
        return bpy.data.meshes[name]
    bm = bmesh.new()

    def round_log(a, b, r, flat=None, sides=14):
        a, b = Vector(a), Vector(b)
        way = (b - a).normalized()
        side = way.cross(Vector((0, 0, 1)) if abs(way.z) < 0.9 else Vector((1, 0, 0))).normalized()
        top = side.cross(way)
        rings = []
        for i in range(5):
            p = a.lerp(b, i / 4)
            ring = []
            for k in range(sides):
                t = 2 * math.pi * k / sides
                rr = r * (1 + 0.05 * math.sin(k * 2.3 + i * 1.7))
                x, z = math.cos(t) * rr, math.sin(t) * rr
                if flat is not None:
                    z = min(z, flat * r)
                ring.append(bm.verts.new(p + side * x + top * z))
            rings.append(ring)
        for i, (r0, r1) in enumerate(zip(rings, rings[1:])):
            for k in range(sides):
                n = (k + 1) % sides
                f = bm.faces.new((r0[k], r0[n], r1[n], r1[k]))
                cut = flat is not None and abs((r0[k].co - a).dot(top) - flat * r) < 0.004 and abs((r0[n].co - a).dot(top) - flat * r) < 0.004
                f.material_index = 1 if cut else 0
                _uv(bm, f, ((k * 0.09, i * 0.25), (k * 0.09 + 0.09, i * 0.25), (k * 0.09 + 0.09, i * 0.25 + 0.25), (k * 0.09, i * 0.25 + 0.25)))
        for ring in (rings[0], rings[-1]):
            f = bm.faces.new(ring)
            f.material_index = 1
            _uv(bm, f, [((v.co - a).dot(side), (v.co - a).dot(top)) for v in ring])

    round_log((-length / 2, 0, 0.36), (length / 2, 0, 0.36), radius, flat=0.35)
    for x in (-length * 0.30, length * 0.30):
        round_log((x, -0.26, 0.09), (x, 0.26, 0.09), 0.13)
    return finish(name, bm, [bark, wood], 40)
