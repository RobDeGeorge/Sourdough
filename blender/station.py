"""The lighthouse at the size of a real one, and the shell of the keeper's house.
Adds to the open .blend, or replaces what an earlier run added.

    blender --background blender/areas/twinmoon_cove.blend --python blender/station.py

Run it after the land is rebuilt and before props.py, which does the grain and
the shade. The tower is Yaquina Head, Oregon, as inspected in 1910: 28.96 m to
the ball, 7.92 m across the foot, 4.72 m at the top. The porch, Mara and
everything on it stay as they were; the tower stands 3.6 m further back.
"""

import math
import os
import random
import sys
import traceback
from pathlib import Path

import bmesh
import bpy
from mathutils import Matrix, Vector, noise

sys.path.insert(0, str(Path(__file__).resolve().parent / "lib"))
from mindtide import each, material
import porch_steps
import tower_inside

# --- where things stand. furnish.py uses the same numbers for the house.
CENTRE, TURN, FLOOR = (18.60, -33.60), math.radians(6), 6.80
LONG, DEEP = 13.40, 9.00
TOWER = (17.07, -15.88)
PORCH = (14.0, -14.0)  # the old tower's middle, which the porch is measured from
FACE = math.atan2(0.52, -0.85)  # the way the porch looks
# Along the dock, so that walking straight on stays on it, and up far enough
# for the whole tower to be in view on the right.
START_LOOKS_AT = (0.36, -8.98, 10.23)

HOUSE = Matrix.Translation((*CENTRE, FLOOR)) @ Matrix.Rotation(TURN, 4, "Z") @ Matrix.Translation((-LONG / 2, -DEEP / 2, 0))
AT_TOWER = Matrix.Translation((*TOWER, 0))
# Along the porch, x towards whoever comes up the path.
ENTRY = Matrix.Translation((*PORCH, 0)) @ Matrix.Rotation(FACE, 4, "Z")

CEILING, PLATE, PITCH, OUTER = 2.60, 2.75, math.tan(math.radians(40)), 0.35
# West, east, south, north faces of each room.
ROOMS = {
    "Great": (0.35, 7.20, 0.35, 8.65),
    "Hall": (7.32, 9.58, 3.98, 5.08),
    "Bath": (7.32, 9.58, 0.35, 3.86),
    "Mara": (7.32, 13.05, 5.20, 8.65),
    "Visitor": (9.70, 13.05, 0.35, 5.08),
}
# name, wall, middle along it, wide, high, sill, panes across and up, glass
WINDOWS = [
    ("N1", "N", 1.90, 0.95, 1.35, 0.85, 3, 4, "Glass_HouseLit"),
    ("N2", "N", 4.00, 0.95, 1.35, 0.85, 3, 4, "Glass_HouseLit"),
    ("N3", "N", 10.20, 0.95, 1.35, 0.85, 3, 4, "Glass_HouseLit"),
    ("E1", "E", 6.90, 0.95, 1.35, 0.85, 3, 4, "Glass_House"),
    ("E2", "E", 2.70, 0.95, 1.35, 0.85, 3, 4, "Glass_HouseLit"),
    ("E3", "E", 4.45, 0.60, 1.35, 0.85, 2, 4, "Glass_House"),
    ("S1", "S", 2.20, 1.20, 1.00, 1.10, 4, 3, "Glass_House"),
    ("S2", "S", 5.20, 0.95, 1.35, 0.85, 3, 4, "Glass_House"),
    ("S3", "S", 8.45, 0.60, 0.75, 1.45, 2, 2, "Glass_House"),
    ("S4", "S", 11.40, 0.95, 1.35, 0.85, 3, 4, "Glass_House"),
]
# Holes in inside walls: from, to, bottom, top. Keyed by room and wall.
DOORS = {
    ("Great", "N"): [(5.45, 6.55, 0, 2.15)],
    ("Great", "E"): [(3.98, 5.08, 0, 2.20)],
    ("Great", "W"): [(5.66, 6.74, 0, 0.89)],
    ("Hall", "W"): [(3.98, 5.08, 0, 2.20)],
    ("Hall", "S"): [(7.51, 8.49, 0, 2.09)],
    ("Bath", "N"): [(7.51, 8.49, 0, 2.09)],
    ("Hall", "N"): [(7.81, 8.79, 0, 2.09)],
    ("Mara", "S"): [(7.81, 8.79, 0, 2.09)],
    ("Hall", "E"): [(3.98, 5.08, 0, 2.09)],
    ("Visitor", "W"): [(3.98, 5.08, 0, 2.09)],
}

dice = random.Random(1905)
WORLD = None
made = []


def tint(code):
    """A colour written the way painters write it, in the light Blender counts in."""
    c = [int(code[i:i + 2], 16) / 255 for i in (0, 2, 4)]
    return tuple(v / 12.92 if v <= 0.04045 else ((v + 0.055) / 1.055) ** 2.4 for v in c)


PLAIN = {
    "Indoor_Limewash": ("E4DDCB", 0.9), "Indoor_SeaPaint": ("6F8A8C", 0.7), "Indoor_SeaPaintDark": ("40585C", 0.6),
    "Indoor_BonePaint": ("D3CAB4", 0.6), "Indoor_Slate": ("4B5058", 0.75), "Indoor_Soot": ("1B1816", 0.98), "Indoor_IronPaint": ("7F8583", 0.5),
    "Station_Lead": ("5D6166", 0.6), "Glass_House": ("2A343C", 0.06), "Glass_HouseLit": ("2A343C", 0.06),
    "Emissive_WindowFar": ("F9D49E", 0.45), "Rain_Water": ("0E1416", 0.05),
}


def paint(name):
    found = bpy.data.materials.get(name)
    if found:
        return found
    colour, rough = PLAIN.get(name, ("808080", 0.8))
    return material(name, tint(colour), rough)


# --- shapes

class Shape:
    """Faces on their way to becoming one object."""

    def __init__(self, tinted=False):
        self.bm = bmesh.new()
        self.names = []
        self.tone = self.bm.verts.layers.float_color.new("Color") if tinted else None

    def slot(self, name):
        if name not in self.names:
            self.names.append(name)
        return self.names.index(name)

    def vert(self, at, shade=1.0):
        v = self.bm.verts.new(at)
        if self.tone:
            v[self.tone] = (shade, shade, shade, 1)
        return v

    def face(self, verts, mat, toward=None):
        """`toward`: the way the face should look, for sheets that are not closed."""
        ring = []
        for v in verts:
            if v not in ring:
                ring.append(v)
        if len(ring) < 3:
            return None
        if toward is not None:
            n = sum(((a.co - ring[0].co).cross(b.co - ring[0].co) for a, b in zip(ring[1:], ring[2:])), Vector())
            if n.dot(Vector(toward)) < 0:
                ring.reverse()
        try:
            f = self.bm.faces.new(ring)
        except ValueError:
            return None
        f.material_index = self.slot(mat)
        return f

    def quad(self, points, mat, toward=None, shade=1.0):
        return self.face([self.vert(p, shade) for p in points], mat, toward)

    def sheet(self, us, vs, at, mat, toward, holes=(), shade=None):
        """A wall, with openings left in it. Holes are (u0, u1, v0, v1)."""
        us, vs = cuts(us, [h[:2] for h in holes]), cuts(vs, [h[2:] for h in holes])
        seen = {}

        def corner(u, v):
            p = Vector(at(u, v))
            key = tuple(round(c, 5) for c in p)
            if key not in seen:
                seen[key] = self.vert(p, shade(u, v) if shade else 1.0)
            return seen[key]

        for a, b in zip(us, us[1:]):
            for c, d in zip(vs, vs[1:]):
                u, v = (a + b) / 2, (c + d) / 2
                if any(h[0] < u < h[1] and h[2] < v < h[3] for h in holes):
                    continue
                self.face([corner(a, c), corner(b, c), corner(b, d), corner(a, d)], mat, toward(u, v) if callable(toward) else toward)

    def lathe(self, profile, sides, mat, middle=(0, 0), phase=0.0, closed=False, skip=()):
        """(radius, height) points, listed upwards along the outside."""
        rings = []
        for r, z in profile:
            if r < 1e-6:
                rings.append([self.vert((*middle, z))] * sides)
            else:
                rings.append([self.vert((middle[0] + r * math.cos(phase + k * math.tau / sides), middle[1] + r * math.sin(phase + k * math.tau / sides), z)) for k in range(sides)])
        pairs = list(zip(rings, rings[1:])) + ([(rings[-1], rings[0])] if closed else [])
        for a, b in pairs:
            for k in range(sides):
                if k not in skip:
                    n = (k + 1) % sides
                    self.face([a[k], a[n], b[n], b[k]], mat)

    def board(self, size, at, turn=None, bevel=0.004, mat="PBR_DarkTimber", rough=0.0018, shade=1.0):
        """One board or stone, its corners nudged so no two are alike."""
        made = bmesh.ops.create_cube(self.bm, size=1.0)["verts"]
        for v in made:
            v.co = Vector(v.co[i] * size[i] + dice.uniform(-1, 1) * rough for i in range(3))
        verts = made
        if bevel:
            out = bmesh.ops.bevel(self.bm, geom=each(e for v in made for e in v.link_edges), offset=bevel, segments=1, affect="EDGES")
            verts = each([v for f in out["faces"] for v in f.verts] + [v for v in made if v.is_valid])
        m = Matrix.Translation(at) @ (turn or Matrix())
        for v in verts:
            v.co = m @ v.co
            if self.tone:
                v[self.tone] = (shade, shade, shade, 1)
        for f in each(f for v in verts for f in v.link_faces):
            f.material_index = self.slot(mat)

    def prism(self, section, ways, mat, shade=1.0):
        """Push a closed outline along: `ways` turns (a, b) of the outline into a place, once for each end or joint."""
        rings = [[self.vert(way(a, b), shade) for a, b in section] for way in ways]
        n = len(section)
        for p, q in zip(rings, rings[1:]):
            for k in range(n):
                self.face([p[k], p[(k + 1) % n], q[(k + 1) % n], q[k]], mat)
        self.face(rings[0], mat)
        self.face(rings[-1], mat)

    def moulding(self, section, ways, mat, look):
        """The seen faces of a strip of wood along a wall: an open outline, pushed along."""
        rings = [[self.vert(way(a, b)) for a, b in section] for way in ways]
        for p, q in zip(rings, rings[1:]):
            for k in range(len(section) - 1):
                f = self.face([p[k], p[k + 1], q[k + 1], q[k]], mat)
                n = sum(((a.co - p[k].co).cross(b.co - p[k].co) for a, b in ((p[k + 1], q[k + 1]), (q[k + 1], q[k]))), Vector())
                if n.dot(Vector(look)) < 0:
                    f.normal_flip()

    def tube(self, points, radius, mat, sides=6, closed=False):
        rings, n = [], len(points)
        for i, p in enumerate(points):
            a = points[(i - 1) % n] if closed or i else p
            b = points[(i + 1) % n] if closed or i < n - 1 else p
            way = (Vector(b) - Vector(a)).normalized()
            u = way.cross(Vector((0.13, 0.27, 0.95))).normalized()
            v = way.cross(u)
            rings.append([self.vert(Vector(p) + (u * math.cos(k * math.tau / sides) + v * math.sin(k * math.tau / sides)) * radius) for k in range(sides)])
        for i in range(n if closed else n - 1):
            a, b = rings[i], rings[(i + 1) % n]
            for k in range(sides):
                self.face([a[k], a[(k + 1) % sides], b[(k + 1) % sides], b[k]], mat)
        if not closed:
            self.face(rings[0], mat)
            self.face(rings[-1], mat)

    def done(self, name, matrix, angle=35, **tags):
        """Closed pieces are turned the right way out; sheets already look where they should."""
        bm, left = self.bm, dict.fromkeys(self.bm.faces)
        while left:
            piece = [left.popitem()[0]]
            whole = True
            for f in piece:
                for e in f.edges:
                    whole &= len(e.link_faces) == 2
                    for g in e.link_faces:
                        if g in left:
                            del left[g]
                            piece.append(g)
            if whole:
                bmesh.ops.recalc_face_normals(bm, faces=piece)
        me = bpy.data.meshes.new(name)
        bm.to_mesh(me)
        bm.free()
        for n in self.names:
            me.materials.append(paint(n))
        me.shade_smooth()
        me.set_sharp_from_angle(angle=math.radians(angle))
        if self.tone:
            me.color_attributes.active_color_index = me.color_attributes.render_color_index = me.color_attributes.find("Color")
        return put(name, me, matrix, **tags)


def put(name, data, matrix, where=None, **tags):
    o = bpy.data.objects.new(name, data)
    o.matrix_world = matrix
    o["made_by"] = "station"
    for k, v in tags.items():
        o[k] = v
    (where or WORLD).objects.link(o)
    made.append(o)
    return o


def cuts(points, holes=()):
    """Sorted, with the edges of the holes among them and nothing right beside those."""
    edges = {round(e, 5) for h in holes for e in h if min(points) - 1e-6 <= e <= max(points) + 1e-6}
    ends = {round(min(points), 5), round(max(points), 5)}
    keep = [p for p in points if all(abs(p - e) > 0.012 for e in edges | ends)]
    return sorted({round(p, 5) for p in keep} | edges | ends)


def steps(a, b, most):
    n = max(1, math.ceil((b - a) / most - 1e-6))
    return [a + (b - a) * i / n for i in range(n + 1)]


def rough(*p, size=1.0):
    return noise.noise(Vector((*p, 0, 0)[:3]) / size)


def spin(a):
    return Matrix.Rotation(a, 4, "Z")


# --- the old tower goes

def take_down():
    """The first run takes the old tower out of the porch's object. What a later run finds is already gone."""
    gone = []
    for o in [o for o in bpy.data.objects if o.get("made_by") == "station"]:
        data = o.data
        bpy.data.objects.remove(o)
        if data and data.users == 0 and isinstance(data, bpy.types.Mesh):
            bpy.data.meshes.remove(data)
        elif data and data.users == 0 and isinstance(data, bpy.types.PointLight):
            bpy.data.lights.remove(data)
    old = bpy.data.objects.get("Cove_Lighthouse_Tower")
    if old:
        gone.append("Cove_Lighthouse_Tower: all of it")
        bpy.data.objects.remove(old)
    o = bpy.data.objects["Cove_Lighthouse_Details"]
    bm = bmesh.new()
    bm.from_mesh(o.data)
    names = [m.name for m in o.data.materials]
    todo, cut, count = dict.fromkeys(bm.verts), [], {}
    while todo:
        piece = [todo.popitem()[0]]
        for v in piece:
            for e in v.link_edges:
                w = e.other_vert(v)
                if w in todo:
                    del todo[w]
                    piece.append(w)
        low = min((o.matrix_world @ v.co).z for v in piece)
        mats = {names[f.material_index] for v in piece for f in v.link_faces}
        what = None
        if low > 17:
            what = "gallery, lantern, lens and dome"
        elif low > 11:
            what = "tower windows"
        elif "Roof_SlateShingle" in mats:
            what = "porch roof (built again, ending at the wall)"
        elif "Trim_Terracotta" in mats:
            what = "terracotta beam"
        elif "PBR_LighthouseStucco" in mats:
            what = "entry room walls (built again, longer)"
        if what:
            cut += piece
            count[what] = count.get(what, 0) + 1
    bmesh.ops.delete(bm, geom=cut, context="VERTS")
    # The round window in the porch door stops lighting the ground.
    far = paint("Emissive_WindowFar")
    if far.name not in [m.name for m in o.data.materials]:
        o.data.materials.append(far)
    slot = [m.name for m in o.data.materials].index(far.name)
    inside = names.index("Emissive_WindowInterior")
    for f in bm.faces:
        if f.material_index == inside and max(e.calc_length() for e in f.edges) < 0.5 and f.calc_center_median().x < 11.2:
            f.material_index = slot
    bm.to_mesh(o.data)
    bm.free()
    for line in gone + [f"Cove_Lighthouse_Details: {n} pieces, {what}" for what, n in sorted(count.items())]:
        print("removed", line)


# --- the tower

LOW, HIGH = 7.10, 28.20


def girth(z):
    """The tower's radius at a height."""
    return 3.70 - 1.34 * (z - LOW) / (HIGH - LOW)


TOWER_WINDOWS = [(238.5, 10.2), (328.5, 13.0), (58.5, 15.8), (148.5, 18.6), (238.5, 21.4), (328.5, 24.2), (148.5, 27.0)]
HOLE = (0.41, 0.735)  # half the opening, across and up: a 0.69 x 1.37 sash and its frame


def tower_wall(s):
    """64 sides. The columns of points part to make room for the windows, which stand over each other a quarter turn apart."""
    zs = [LOW - 0.12]
    zs += [LOW + 1.06 * i for i in range(1, 20)] + [HIGH, 28.45, 28.80]
    door = tower_inside.FLOOR + tower_inside.TALL
    zs = cuts(zs, [(z - HOLE[1], z + HOLE[1]) for _, z in TOWER_WINDOWS] + [(LOW - 0.12, door)])

    def column(k, z):
        quarter, i = divmod(k, 16)
        start = math.radians(58.5 + 90 * quarter)
        half = math.asin(HOLE[0] / girth(min(z, HIGH)))
        if i == 0:
            return start - half
        return start + half + (math.pi / 2 - 2 * half) * (i - 1) / 15

    def at(k, z):
        a, r = column(k % 64, z), girth(min(z, HIGH))
        # Laid by eye, course by course; true at the windows and where stone meets it.
        r += 0.012 * rough(math.cos(a) * 1.6, math.sin(a) * 1.6, z * 0.5) * (0 if k % 16 < 2 else 1)
        return Vector((r * math.cos(a), r * math.sin(a), z))

    rows = [[s.vert(at(k, z)) for k in range(64)] for z in zs]
    for j, (a, b) in enumerate(zip(zs, zs[1:])):
        for k in range(64):
            if k % 16 == 0 and any(abs(math.radians(w) - math.radians(58.5 + 90 * (k // 16))) < 0.01 and abs((a + b) / 2 - z) < HOLE[1] for w, z in TOWER_WINDOWS):
                continue
            if k == 16 and a < door - 0.01:
                continue  # the way in from the oil room
            n = (k + 1) % 64
            s.face([rows[j][k], rows[j][n], rows[j + 1][n], rows[j + 1][k]], "PBR_LighthouseStucco")


def tower_window(s, stone, wood, turn, z):
    a = math.radians(turn)
    out, side = Vector((math.cos(a), math.sin(a), 0)), Vector((-math.sin(a), math.cos(a), 0))
    lean = Matrix((side, -out, (0, 0, 1))).transposed().to_4x4()  # x along the wall, y into it
    half, tall = HOLE
    deep = girth(z) - 0.28
    place = lambda u, d, v: out * d + side * u + Vector((0, 0, z + v))
    ring = []
    for u, v in ((-half, -tall), (half, -tall), (half, tall), (-half, tall)):
        r = girth(z + v)
        ring.append((place(u, math.sqrt(r * r - u * u), v), place(u, deep, v)))
    for (p, q), (p2, q2) in zip(ring, ring[1:] + ring[:1]):
        mid = (p + q + p2 + q2) / 4
        s.quad([p, p2, q2, q], "PBR_LighthouseStucco", Vector((0, 0, z)) + out * mid.dot(out) - mid)
    # Dressed stone round it, long and short by turns, a little proud of the wash.
    for way in (-1, 1):
        for i in range(5):
            wide, high = (0.25, 0.15)[i % 2], 2 * tall / 5
            v = -tall + high * (i + 0.5)
            r = girth(z + v)
            tip = way * (half + wide / 2) / r
            stone.board((wide, 0.12, high - 0.012), out * (r - 0.030) * math.cos(tip) + side * (r - 0.030) * math.sin(tip) + Vector((0, 0, z + v)),
                        spin(tip) @ lean, 0, "PBR_StoneSlates", 0.009)
    r = girth(z + tall)
    for way in (-1, 1):
        tip = way * (half + 0.22) / 2 / r
        stone.board((half + 0.215, 0.15, 0.20), out * (r - 0.040) * math.cos(tip) + side * (r - 0.040) * math.sin(tip) + Vector((0, 0, z + tall + 0.10)), spin(tip) @ lean, 0, "PBR_StoneSlates", 0.006)
    stone.board((2 * half + 0.22, 0.36, 0.11), place(0, girth(z - tall) - 0.115, -tall - 0.045), lean @ Matrix.Rotation(-0.06, 4, "X"), 0, "PBR_StoneSlates", 0.009)
    # The sash: two panes across and four up.
    bar = lambda w, h, u, v, d=0.05: wood.board((w, d, h), place(u, deep + 0.035, v), lean, 0)
    for way in (-1, 1):
        bar(0.06, 2 * tall, way * (half - 0.03), 0)
        bar(2 * half, 0.06, 0, way * (tall - 0.03), 0.055)
    bar(0.026, 2 * tall - 0.1, 0, 0, 0.034)
    for i in (-1, 0, 1):
        bar(2 * half - 0.1, 0.046 if i == 0 else 0.024, 0, i * tall / 2, 0.042 if i == 0 else 0.03)
    wood.quad([place(u, deep + 0.025, v) for u, v in ((-half, -tall), (half, -tall), (half, tall), (-half, tall))], "Emissive_WindowFar", out)


def build_tower():
    wall, stone, wood = Shape(), Shape(), Shape()
    tower_wall(wall)
    for turn, z in TOWER_WINDOWS:
        tower_window(wall, stone, wood, turn, z)

    # The foot: eight sides, one of them looking the way of the porch.
    flat, eight = 7.92 / 2, math.tau / 8
    corner = flat / math.cos(eight / 2)

    def edge(k, t, off, z):
        a, b = (Vector((math.cos(FACE + (k + e) * eight), math.sin(FACE + (k + e) * eight), 0)) * (corner + off) for e in (-0.5, 0.5))
        p = a.lerp(b, t)
        p.z = z
        return p

    for k in range(8):
        out = Vector((math.cos(FACE + k * eight), math.sin(FACE + k * eight), 0))
        stone.sheet(steps(0, 1, 0.12), [4.3, 5.6, 6.2, 6.45, 6.72, 6.98],
                    lambda u, z: edge(k, u, 0.05 * (6.98 - min(z, 6.98)) / 0.5 if z > 6.4 else 0.055, z)
                    + out * (0.012 * rough(u * 9 + k * 7, z * 4) if 0.01 < u < 0.99 else 0), "PBR_StoneSlates", out,
                    [(0.375, 0.625, tower_inside.FLOOR - 0.02, 6.98)] if k == 0 else ())
        if k == 0:
            dice.random()  # for the third stone that was here, so all that is made later stays as it was
        # Coping stones, three to a side, with a fall to shed the rain.
        # On the side of the porch, two, with the way in between them.
        for t0, t1 in ((0, 0.375), (0.625, 1)) if k == 0 else [(i / 3 + (0.004 if i else 0), (i + 1) / 3 - (0.004 if i < 2 else 0)) for i in range(3)]:
            lift = dice.uniform(-0.006, 0.006)
            # Beside the way in they are cut square to it, not to the middle of the tower.
            square = lambda t, off: t if t in (0, 1) or k else 0.5 + math.copysign(0.418 / (2 * (corner + off) * math.sin(eight / 2)), t - 0.5)
            pts = [edge(k, square(t, off), off, z) for z, off in ((6.97, 0.05), (7.09 + lift, 0.045)) for t in (t0, t1)]
            inner = [edge(k, square(t, -0.62), -0.62, z) for z in (6.97, 7.155) for t in (t0, t1)]
            ring = [stone.vert(p) for p in (pts[0], pts[1], inner[1], inner[0], pts[2], pts[3], inner[3], inner[2])]
            first = len(stone.bm.faces)
            fs = [stone.face([ring[j] for j in q], "PBR_StoneSlates") for q in ((0, 1, 2, 3), (4, 5, 6, 7), (0, 1, 5, 4), (1, 2, 6, 5), (2, 3, 7, 6), (3, 0, 4, 7))]
            bmesh.ops.bevel(stone.bm, geom=each(e for f in fs for e in f.edges), offset=0.014, segments=1, affect="EDGES")
    # A band under the brackets, the brackets, and the deck they carry.
    stone.lathe([(2.30, 27.80), (2.42, 27.82), (2.47, 27.88), (2.47, 27.97), (2.40, 28.04), (2.30, 28.06)], 48, "PBR_StoneSlates", closed=True)
    curl = [(2.28, 28.06), (2.44, 28.10), (2.56, 28.20), (2.66, 28.36), (2.84, 28.46), (3.02, 28.52), (3.12, 28.62), (3.14, 28.81), (2.28, 28.81)]
    for k in range(16):
        turn = spin(FACE + (k + 0.5) * math.tau / 16)
        stone.prism(curl, [lambda a, b, w=w: turn @ Vector((a, w, b)) for w in (-0.125, 0.125)], "PBR_StoneSlates")
    stone.lathe([(2.30, 28.80), (3.16, 28.80), (3.19, 28.84), (3.27, 28.86), (3.35, 28.90), (3.35, 28.97), (3.32, 29.00), (1.955, 29.02), (1.955, 28.80)], 48, "PBR_StoneSlates", closed=True)
    wall.done("Station_Tower", AT_TOWER, 30)
    stone.done("Station_Tower_Stone", AT_TOWER)
    wood.done("Station_Tower_Sashes", AT_TOWER, solid="none")


def build_lantern():
    iron, glass, lens, copper, fence = Shape(), Shape(), Shape(), Shape(), Shape()
    door = (tower_inside.GALLERY,)
    ring = lambda r, z, n=48: [(r * math.cos(k * math.tau / n), r * math.sin(k * math.tau / n), z) for k in range(n)]
    # The gallery rail.
    for k in range(16):
        a = FACE + k * math.tau / 16
        p = Vector((3.22 * math.cos(a), 3.22 * math.sin(a), 0))
        fence.tube([p + Vector((0, 0, z)) for z in (28.98, 30.07)], 0.021, "Iron_Forged", 6)
        fence.lathe([(0, 30.05), (0.037, 30.09), (0, 30.14)], 6, "Iron_Forged", p[:2])
        for i in (1, 2, 3):
            b = a + i * math.tau / 64
            fence.tube([(3.22 * math.cos(b), 3.22 * math.sin(b), z) for z in (29.10, 30.03)], 0.0085, "Iron_Forged", 4)
    for z, r in ((29.10, 0.013), (30.04, 0.020)):
        fence.tube(ring(3.22, z), r, "Iron_Forged", 4, closed=True)
    # Iron wall of sixteen plates, with a door on the side away from the sea path.
    turn = FACE + math.tau / 32
    iron.lathe([(1.97, 29.0), (1.97, 29.10), (1.93, 29.13), (1.93, 29.93), (1.99, 29.97), (2.03, 30.02), (2.03, 30.07), (1.84, 30.10)], 16, "Iron_Forged", phase=turn, skip=door)
    corner = lambda k, r, z: Vector((r * math.cos(turn + k * math.tau / 16), r * math.sin(turn + k * math.tau / 16), z))
    for k in range(16):
        iron.tube([corner(k, 1.935, 29.1), corner(k, 1.935, 29.95)], 0.024, "Iron_Forged", 5)
        iron.tube([corner(k, 1.845, 30.08), corner(k, 1.845, 33.02)], 0.026, "Iron_Forged", 5)
    for z in (30.10, 31.06, 32.03, 32.98):
        if z > 30.5:
            iron.tube([corner(k, 1.845, z) for k in range(16)], 0.022, "Iron_Forged", 5, closed=True)
        else:
            iron.tube([corner(door[0] + 1 + k, 1.845, z) for k in range(16)], 0.022, "Iron_Forged", 5)
    glass.lathe([(1.835, 30.09), (1.835, 31.06)], 16, "Glass_LanternRoom", phase=turn, skip=door)
    glass.lathe([(1.835, 31.06), (1.835, 33.0)], 16, "Glass_LanternRoom", phase=turn)
    tower_inside.lantern_inside(sys.modules[__name__], iron, glass, corner)
    # Under the roof, a plate; over the glass, the gutter.
    iron.lathe([(0, 33.0), (1.90, 32.99), (2.08, 33.0), (2.15, 33.05), (2.17, 33.14), (2.12, 33.17), (2.05, 33.15), (0, 33.20)], 16, "Iron_Forged", phase=turn)
    copper.lathe([(2.10, 33.15), (1.86, 33.30), (1.52, 33.55), (1.12, 33.88), (0.76, 34.20), (0.46, 34.44), (0.27, 34.56), (0.20, 34.62)], 16, "Copper_Patina", phase=turn)
    for k in range(16):
        copper.tube([corner(k, r + 0.004, z + 0.012) for r, z in ((2.12, 33.15), (1.86, 33.30), (1.52, 33.55), (1.12, 33.88), (0.76, 34.20), (0.46, 34.44), (0.24, 34.57))], 0.020, "Copper_Patina", 4)
    copper.lathe([(0.25, 34.54), (0.20, 34.62), (0.17, 34.70), (0.17, 34.84), (0.24, 34.88), (0.24, 34.93), (0.14, 34.95), (0.14, 34.96)]
                 + [(0.265 * math.sin(t), 35.195 - 0.265 * math.cos(t)) for t in (0.75, 1.1, 1.5, 1.9, 2.3, 2.7, 2.95)] + [(0, 35.46)], 14, "Copper_Patina")
    iron.tube([(0, 0, 35.44), (0, 0, 36.05), (0, 0, 36.66)], 0.016, "Iron_Forged", 5)
    # A first order lens, taller than a man: rings of glass stepped like a beehive.
    out, z, peaks = [(0.66, 30.30)], 30.30, [(0.79, 30.26)]
    for r, high, bulge in ((0.76, 0.17, 0.05), (0.81, 0.17, 0.05), (0.86, 0.17, 0.05), (0.90, 0.16, 0.045), (0.92, 0.16, 0.05), (0.93, 0.20, 0.06), (0.92, 0.16, 0.05),
                           (0.89, 0.15, 0.05), (0.84, 0.15, 0.055), (0.78, 0.15, 0.055), (0.71, 0.15, 0.055), (0.63, 0.15, 0.055), (0.54, 0.15, 0.055), (0.45, 0.14, 0.05)):
        # A prism with one long face and one short, and a dark gap to the next.
        out += [(r - 0.02, z + 0.006), (r + bulge, z + high * 0.36), (r + bulge * 0.35, z + high - 0.016), (r - 0.03, z + high - 0.006)]
        peaks.append((r + bulge + 0.013, z + high * 0.36))
        z += high
    out.append((0.30, z))
    lens.lathe(out, 48, "Emissive_Fresnel")
    lens.lathe([(0.37, z - 0.01), (0.36, z + 0.04), (0.14, z + 0.09), (0.05, z + 0.19), (0, z + 0.20)], 16, "Brass_Aged")
    peaks.append((0.34, z + 0.03))
    for k in range(8):
        a = k * math.tau / 8
        # The frame holds the glass from outside: reference/lighthouse-inside/10.jpg.
        lens.tube([(math.cos(a) * r, math.sin(a) * r, h) for r, h in peaks], 0.015, "Indoor_SeaPaintDark", 6)
    for n in (5, 7):
        r, h = peaks[n][0] + 0.013, peaks[n][1]
        lens.tube([(r * math.cos(k * math.tau / 48), r * math.sin(k * math.tau / 48), h) for k in range(48)], 0.017, "Indoor_SeaPaintDark", 5, closed=True)
    lens.lathe([(0.55, 29.02), (0.55, 29.12), (0.30, 29.20), (0.26, 29.9), (0.34, 30.12), (0.80, 30.20), (0.82, 30.22), (0.82, 30.27), (0.80, 30.29), (0, 30.30)], 32, "Brass_Aged")
    fence.done("Station_Gallery_Rail", AT_TOWER)
    iron.done("Station_Lantern_Iron", AT_TOWER)
    glass.done("Station_Lantern_Glass", AT_TOWER, 10)
    lens.done("Station_Lens", AT_TOWER, 50)
    copper.done("Station_Lantern_Roof", AT_TOWER, 20, solid="none")
    for name, by in (("Light_BeaconCore", None), ("Light_BeaconSpot", None), ("Lighthouse_BeaconMist", None)):
        o = bpy.data.objects.get(name)
        if o is None:
            continue
        # Only the first is read by the game. The others are for Blender's own pictures, and go with it.
        if name == "Light_BeaconCore":
            by = Vector((*TOWER, 31.50)) - o.matrix_world.translation
            shift = by
        o.matrix_world = Matrix.Translation(shift) @ o.matrix_world


# --- roofs, for the house and for the entry room

def lay_slates(name, matrix, slopes, seed, ridge=None):
    """Real slates over a roof, laid from the eaves up: broad and long below, small
    by the ridge. Each has its own width, thickness, chips and lie, and a few have
    slipped. A slope is (x0, x1, how far it runs down, at, bare): `at(x, d)` is the
    place `d` metres down from the ridge, `bare(x, d)` where none lie.
    u is 30 and the slate's own number; v is metres below the tail of the one above,
    and 1 on the broken edges: kind 14 in painted.wesl."""
    r = random.Random(seed)
    P, F, U = [], [], []

    def face(points, uvs):
        F.append(tuple(range(len(P), len(P) + len(points))))
        P.extend(points)
        U.extend((u, 1.0 - v) for u, v in uvs)  # glTF counts from the other end

    for x0, x1, run, at, bare in slopes:
        tail, first = run + 0.025, True
        while tail > 0.10:
            show = (0.135 + 0.085 * tail / run) * r.uniform(0.95, 1.05)
            x = x0 - r.uniform(0.0, 0.12)
            while x < x1 - 0.03:
                w = r.uniform(0.15, 0.33) * (0.75 + 0.35 * tail / run)
                a, b = max(x, x0), min(x + w, x1)
                x += w
                if b - a < 0.05 or bare(a, b, tail):
                    continue
                middle = (a + b) / 2
                down = (at(middle, tail) - at(middle, tail - 0.2)).normalized()
                over = Vector((0, 1, 0)) if abs(down.x) > 0.5 else Vector((1, 0, 0))
                up = over.cross(down).normalized()
                # On one slope of two the corners run the other way round, and would look down.
                turned = up.z < 0
                up = -up if turned else up
                slid = r.uniform(0.02, 0.07) if r.random() < 0.02 else r.uniform(-0.009, 0.009)
                skew = r.gauss(0, 0.012) + (r.uniform(-0.10, 0.10) if slid > 0.02 else 0)
                thick, lift = r.uniform(0.009, 0.019), r.uniform(0.003, 0.012) + (0.012 if first else 0) + (r.uniform(0.006, 0.020) if r.random() < 0.10 else 0)
                roll = r.gauss(0, 0.012)
                gap = r.uniform(0.001, 0.005)
                long = min(show * 1.25, tail)
                half = (b - a) / 2 - gap
                own = 30.0 + r.random()

                def spot(e, back, high):
                    """`e` across it from -1 to 1, `back` metres up from its tail."""
                    t = back / long
                    q = at(middle, tail - back) + over * (e * half + skew * back) + down * (slid + skew * e * half)
                    return q + up * (0.006 + high + (lift + thick * 0.8) * (1 - t) + roll * e * half * (1 - t))

                nick = [r.uniform(0.012, 0.045) if r.random() < 0.22 else 0.002 for _ in range(2)]
                edge = [(-1, nick[0]), (-1 + 2 * nick[0] / half * r.uniform(0.3, 0.6), r.uniform(0, 0.004)), (r.uniform(-0.3, 0.3), r.uniform(-0.004, 0.006)),
                        (1 - 2 * nick[1] / half * r.uniform(0.3, 0.6), r.uniform(0, 0.004)), (1, nick[1])]
                rim = [(-1, long)] + edge + [(1, long)]
                top = [spot(e, k, 0.0) for e, k in rim]
                low = [spot(e, k, -thick) for e, k in rim]
                way = 1 if turned else -1
                face(top[::way], [(own, show - k) for _, k in rim][::way])
                for i in range(len(rim) - 1):
                    face([top[i + 1], top[i], low[i], low[i + 1]][::way], [(own, 1.0)] * 4)
            tail, first = tail - show, False
    if ridge:
        # Along the top thick slabs lean against each other in pairs, worn round where they
        # meet. `ridge` is (x0, x1, pitch, crest): `crest(x)` is the top of the roof there.
        # A pair is two slates with a number each, for the game may leave out the far slope.
        x0, x1, pitch, crest = ridge

        def facing(points, uv, out):
            n = (points[1] - points[0]).cross(points[2] - points[0])
            face(points if n.dot(out) > 0 else points[::-1], [uv] * len(points))

        x = x0
        while x < x1 - 0.05:
            b = x + r.uniform(0.27, 0.56)
            b = x1 if x1 - b < 0.22 else b
            sit, tip, off = r.uniform(0.0, 0.010), r.uniform(-0.022, 0.022), r.uniform(-0.008, 0.008)
            for way in (-1, 1):
                own, wide, thick = 30.0 + r.random(), r.uniform(0.165, 0.205), r.uniform(0.024, 0.036)
                ends = (x + 0.003 + r.uniform(0, 0.004), b - 0.003 - r.uniform(0, 0.004))
                along, across = 5, (0.0, 0.045, 0.110, 1.0)
                nick = [r.uniform(0.0, 0.016) + (r.uniform(0.012, 0.035) if r.random() < 0.18 else 0) for _ in range(along)]
                top, low = [], []
                for i in range(along):
                    e = i / (along - 1)
                    at = ends[0] + (ends[1] - ends[0]) * e
                    c = crest(at) + Vector((0, off, 0.030 + sit + tip * (e - 0.5)))
                    worn = 0.005 if i in (0, along - 1) else 0.0  # ends rounded off
                    down = [k if k < 1 else wide - nick[i] for k in across]
                    line = [c + Vector((0, way * k, 0.026 - pitch * (math.hypot(k, 0.030)) - worn + r.uniform(-0.0018, 0.0018))) for k in down]
                    if way == 1:
                        line[0] = joint[i]  # both slabs of a pair share the line where they meet
                    top.append(line)
                    low.append([q - Vector((0, 0, thick)) for q in line])
                joint = [line[0] for line in top]
                out = Vector((0, way * pitch, 1))
                for i in range(along - 1):
                    for k in range(len(across) - 1):
                        facing([top[i][k], top[i + 1][k], top[i + 1][k + 1], top[i][k + 1]], (own, 0.2), out)
                    facing([top[i][-1], top[i + 1][-1], low[i + 1][-1], low[i][-1]], (own, 1.0), Vector((0, way, 0)))
                for i, to in ((0, -1), (along - 1, 1)):
                    for k in range(len(across) - 1):
                        facing([top[i][k], top[i][k + 1], low[i][k + 1], low[i][k]], (own, 1.0), Vector((to, 0, 0)))
            x = b
    me = bpy.data.meshes.new(name)
    me.from_pydata(P, [], F)
    me.uv_layers.new(name="UVMap").data.foreach_set("uv", [c for uv in U for c in uv])
    # Every top, the ridge's too, is marked by its second number.
    if any(p.normal.z < 0 for p in me.polygons if all(U[i][1] > 0.3 for i in F[p.index])):
        raise SystemExit(f"PROBLEM: {name} has slates that look down, and those are never drawn")
    me.materials.append(paint("Roof_SlateShingle"))
    print(f"{name}: {sum(len(f) == 7 for f in F)} slates")
    return put(name, me, matrix, solid="none")


def slate_roof(slates, wood, x0, x1, mid, half, plate, pitch, over, thick, sag, tails=None, gap=None, cols=12, lay=None):
    """Two slopes over walls `half` from the ridge, whose tops are at `plate`. It
    sags in the middle and waves a little, as old rafters let it. `gap` leaves
    the eaves off between two places on the far side, for a hood."""
    out = half + over
    slope = math.sqrt(1 + pitch * pitch)

    def under(x, s):
        t = (x - x0) / (x1 - x0)
        dip = sag * math.sin(math.pi * t) * (1 - 0.6 * abs(s) / out)
        wave = 0.014 * rough(x * 0.55, s * 0.8, 3.7) * min(1, 4 * t, 4 * (1 - t))
        return plate + (half - abs(s)) * pitch - dip + wave

    xs = steps(x0, x1, 0.62)
    ss = [-out + 2 * out * i / cols for i in range(cols + 1)]
    top = [[slates.vert((x, mid + s, under(x, s) + thick * slope)) for s in ss] for x in xs]
    low = [[slates.vert((x, mid + s, under(x, s))) for s in ss] for x in xs]
    skin = "Roof_SlateShingle"
    for i in range(len(xs) - 1):
        for j in range(cols):
            slates.face([top[i][j], top[i + 1][j], top[i + 1][j + 1], top[i][j + 1]], skin)
            slates.face([low[i][j], low[i + 1][j], low[i + 1][j + 1], low[i][j + 1]], skin)
        for j in (0, cols):
            slates.face([top[i][j], top[i + 1][j], low[i + 1][j], low[i][j]], skin)
    for i in (0, -1):
        for j in range(cols):
            slates.face([top[i][j], top[i][j + 1], low[i][j + 1], low[i][j]], skin)
    # The last course hangs past the edge, each slate at its own length.
    for way in (-1, 1):
        lie = Matrix.Rotation(-way * math.atan(pitch), 4, "X")
        x = x0 + 0.005
        while x < x1 - 0.06:
            w = min(dice.uniform(0.21, 0.31), x1 - x)
            if not (gap and way == 1 and gap[0] < x + w / 2 < gap[1]):
                s = out - 0.09 + dice.uniform(0, 0.022)
                c = Vector((x + w / 2, mid + way * s, under(x + w / 2, s) + thick * slope + 0.002))
                slates.board((w - 0.006, 0.25, 0.014), c, lie @ Matrix.Rotation(dice.uniform(-0.02, 0.02), 4, "Z"), 0, skin, 0.003)
            x += w
        for x in tails or ():
            if gap and way == 1 and gap[0] < x < gap[1]:
                continue
            a, b = half - 0.10, out - 0.03
            pts = [(s, under(x, s) + d) for s, d in ((a, 0.01), (b, 0.01), (b, -0.075), (b - 0.05, -0.10), (a, -0.10))]
            wood.prism([(way * s, z) for s, z in pts], [lambda p, q, e=e: Vector((x + e, mid + p, q)) for e in (-0.032, 0.032)], "PBR_DarkTimber")
    if lay:
        name, matrix, seed = lay

        def slope_at(way):
            return lambda x, d: Vector((x, mid + way * d / slope, under(x, d / slope) + thick * slope))

        lay_slates(name, matrix, [(x0 + 0.004, x1 - 0.004, out * slope, slope_at(way),
                                   lambda a, b, d, way=way: bool(gap) and way == 1 and d > (out - 0.12) * slope and a < gap[1] and b > gap[0]) for way in (-1, 1)], seed,
                   ridge=(x0 - 0.01, x1 + 0.01, pitch, lambda x: Vector((x, mid, under(x, 0) + thick * slope))))
    # The bed of lime under the ridge slabs of `lay_slates`, seen only between them.
    n = max(2, round((x1 - x0) / 0.46))
    for i in range(n):
        a, b = x0 + (x1 - x0) * i / n + 0.004, x0 + (x1 - x0) * (i + 1) / n - 0.004
        h, tip, off = dice.uniform(-0.004, 0.006), dice.uniform(-0.02, 0.02), dice.uniform(-0.006, 0.006)
        w = 0.14
        peak = thick * slope
        line = [(-w, -w * pitch - 0.012), (-w, -w * pitch + 0.006), (-0.03, 0.006), (0.03, 0.006), (w, -w * pitch + 0.006), (w, -w * pitch - 0.012), (0, -0.03)]
        slates.prism(line, [lambda p, q, x=x, e=e: Vector((x, mid + p + off, under(x, 0) + peak + q + h + e * tip)) for x, e in ((a, -0.4), (b, 0.4))], "PBR_StoneSlates")
    return under


def bargeboards(wood, x, mid, half, over, plate, pitch, deep=0.18, face=1):
    """Two boards up the edge of a gable, meeting under the ridge."""
    out = half + over + 0.02
    long = math.hypot(out, out * pitch)
    for way in (-1, 1):
        middle = Vector((x + face * 0.016, mid + way * out / 2, plate + (half - out / 2) * pitch + 0.02))
        wood.board((0.032, long - 0.01, deep), middle, Matrix.Rotation(-way * math.atan(pitch), 4, "X"), 0.006)


# --- the entry room behind the porch, where the oil used to be kept

def build_entry():
    wall, slates, wood = Shape(), Shape(), Shape()
    front, back, half, plate, pitch = 2.925, -1.00, 2.05, 9.60, math.tan(math.radians(35))
    foot, r = 5.9, 0.05
    lime = "PBR_LighthouseStucco"
    rows = steps(foot, 6.5, 0.6) + steps(6.5, plate, 0.45)[1:]
    # The front stays dead flat: the old door and window frames stand in it.
    # Behind the door and the window it is open, now that there is a room.
    wall.sheet(steps(-half + r, half - r, 0.4), rows, lambda y, z: (front, y, z), lime, (1, 0, 0),
               [(0.09, 1.07, tower_inside.FLOOR - 0.01, 8.74), (-1.56, -0.48, 7.50, 8.62)])
    for way in (-1, 1):
        wall.sheet(steps(back, front - r, 0.4), rows,
                   lambda x, z: (x, way * (half + 0.012 * rough(x, z, 5 + way) * min(1, 3 * (front - r - x))), z), lime, (0, way, 0))
        wall.sheet([i * math.pi / 8 for i in range(5)], rows,
                   lambda a, z: (front - r + r * math.sin(a), way * (half - r + r * math.cos(a)), z), lime, lambda a, z: (math.sin(a), way * math.cos(a), 0))
    top = lambda y: plate + (half - abs(y)) * pitch
    wall.sheet(steps(-half, half, 0.35), [0, 0.35, 0.7, 1], lambda y, f: (front, y, plate + f * (top(y) - plate)), lime, (1, 0, 0))
    under = slate_roof(slates, wood, -1.30, front + 0.17, 0, half, plate, pitch, 0.25, 0.10, 0.015, [0.1 + 0.55 * i for i in range(5)], cols=6, lay=("Slates_Entry", ENTRY, 41))
    bargeboards(wood, front + 0.17, 0, half, 0.25, plate, pitch, 0.16)
    # Lead, where the slates meet the round of the tower.
    away = math.hypot(TOWER[0] - PORCH[0], TOWER[1] - PORCH[1])
    line = []
    for i in range(25):
        y = -2.3 + 4.6 * i / 24
        z = under(0.5, y) + 0.135
        line.append((-away + math.sqrt(girth(z) ** 2 - y * y) + 0.01, y, z))
    slates.tube(line, 0.045, "Station_Lead", 6)
    # The porch roof again, ending at the wall instead of inside the old tower.
    a0, a1, tilt = front - 0.005, 4.82, math.tan(math.radians(17.5))
    mid = lambda a: 9.76 + (3.15 - a) * tilt
    ys, al = steps(-2.49, 2.49, 0.42), steps(a0, a1, 0.4)
    droop = lambda a, y: 0.025 * math.sin(math.pi * (y + 2.49) / 4.98) * (a - a0) / (a1 - a0) + 0.01 * rough(a, y, 9)
    faces = [[[slates.vert((a, y, mid(a) - droop(a, y) + up)) for y in ys] for a in al] for up in (0.06, -0.03)]
    skin = "Roof_SlateShingle"
    for i in range(len(al) - 1):
        for j in range(len(ys) - 1):
            for g in faces:
                slates.face([g[i][j], g[i + 1][j], g[i + 1][j + 1], g[i][j + 1]], skin)
        for j in (0, -1):
            slates.face([faces[0][i][j], faces[0][i + 1][j], faces[1][i + 1][j], faces[1][i][j]], skin)
    for i in (0, -1):
        for j in range(len(ys) - 1):
            slates.face([faces[0][i][j], faces[0][i][j + 1], faces[1][i][j + 1], faces[1][i][j]], skin)
    y, lie = -2.49, Matrix.Rotation(math.atan(tilt), 4, "Y")
    while y < 2.45:
        w = min(dice.uniform(0.17, 0.25), 2.50 - y)
        a = a1 - 0.09 + dice.uniform(0, 0.022)
        slates.board((0.25, w - 0.006, 0.014), (a, y + w / 2, mid(a) - droop(a, y) + 0.071), lie, 0, skin, 0.003)
        y += w
    flat = math.sqrt(1 + tilt * tilt)
    lay_slates("Slates_Porch", ENTRY, [(-2.485, 2.485, (a1 - a0) * flat, lambda y, d: Vector((a0 + d / flat, y, mid(a0 + d / flat) - droop(a0 + d / flat, y) + 0.06)), lambda a, b, d: False)], 43)
    slates.tube([(front + 0.02, y, mid(front) + 0.075) for y in steps(-2.45, 2.45, 0.6)], 0.032, "Station_Lead", 6)
    # Rafters on show below it, clear of the lantern's hook.
    for y in (-2.30, -1.62, -0.92, -0.25, 0.30, 1.0, 1.65, 2.30):
        a, b = front - 0.02, a1 - 0.05
        wood.board((b - a, 0.065, 0.085), ((a + b) / 2, y, mid((a + b) / 2) - 0.085), lie, 0.005)
    wall.done("Station_Entry_Walls", ENTRY)
    slates.done("Station_Entry_Roof", ENTRY, solid="mesh")
    wood.done("Station_Entry_Timber", ENTRY, solid="none")


# --- the house, in its own metres: x east and y north from the south-west corner, z up from the floor

OUT = {"N": Vector((0, 1, 0)), "S": Vector((0, -1, 0)), "E": Vector((1, 0, 0)), "W": Vector((-1, 0, 0))}


def on(wall, u, d, z):
    """A spot `u` along an outside wall and `d` in from its outer face."""
    return Vector({"N": (u, DEEP - d, z), "S": (u, d, z), "E": (LONG - d, u, z), "W": (d, u, z)}[wall])


def sized(wall, along, through, tall):
    return (along, through, tall) if wall in "NS" else (through, along, tall)


def outside_holes(wall):
    found = [(c - w / 2, c + w / 2, sill, sill + h) for _, on_, c, w, h, sill, *_ in WINDOWS if on_ == wall]
    return found + ([DOORS["Great", "N"][0]] if wall == "N" else [])


def build_walls():
    wall, stone = Shape(), Shape()
    lime, r = "PBR_LighthouseStucco", 0.05
    zs = steps(0, PLATE, 0.56)
    for wall_name, out in OUT.items():
        long = LONG if wall_name in "NS" else DEEP
        holes = outside_holes(wall_name)

        def skin(u, z, name=wall_name, long=long, holes=holes):
            # Hand laid and many times washed, but true where frames and corners meet it.
            near = min([abs(u - r), abs(long - r - u)] + [max(h[0] - u, u - h[1], h[2] - z, z - h[3], 0) for h in holes])
            return on(name, u, -0.016 * rough(u * 0.9, z * 0.9, ord(name)) * min(1, near / 0.3, (PLATE - z) / 0.5), z)

        wall.sheet(steps(r, long - r, 0.62), zs, skin, lime, out, holes)
        if wall_name in "EW":
            rise = lambda y: (DEEP / 2 - abs(y - DEEP / 2)) * PITCH
            wall.sheet(steps(0, DEEP, 0.62), [0, 0.25, 0.5, 0.75, 1], lambda y, f, n=wall_name: on(n, y, 0, PLATE + f * rise(y)), lime, out)
        # Soft corners, worn round by lime and weather.
        nxt = {"N": "E", "E": "S", "S": "W", "W": "N"}[wall_name]
        o2 = OUT[nxt]
        c = Vector((LONG if (out + o2).x > 0 else 0, DEEP if (out + o2).y > 0 else 0, 0)) - (out + o2) * r
        wall.sheet([i * math.pi / 8 for i in range(5)], zs, lambda a, z: c + (out * math.cos(a) + o2 * math.sin(a)) * r + Vector((0, 0, z)),
                   lime, lambda a, z: out * math.cos(a) + o2 * math.sin(a))
        # The plinth: laid stone, thicker than the wall, its top sloped to shed water.
        for a, b in zip([(0.075, -0.95), (0.07, -0.40), (0.065, -0.05), (0.02, 0.012)], [(0.07, -0.40), (0.065, -0.05), (0.02, 0.012), (-0.02, 0.012)]):
            def strip(u, f, a=a, b=b, n=wall_name, long=long):
                p, z = a[0] + (b[0] - a[0]) * f, a[1] + (b[1] - a[1]) * f
                u = -p + u * (long + 2 * p)
                edge = min(1, 4 * u, 4 * (long - u)) if 0 < u < long else 0
                return on(n, u, -p - 0.014 * rough(u * 2.3, z * 2.3, ord(n)) * max(edge, 0) * (z < 0), z)
            stone.sheet(steps(0, 1, 0.6 / long), [0, 1], strip, "PBR_StoneSlates", out * 0.7 + Vector((0, 0, 0.7 if a[1] > -0.1 else 0)))
        # What the thickness of the wall shows, outside the frames.
        for h in holes:
            door = h[2] == 0
            deep = 0.22 if door else 0.10
            loop = [(h[0], h[2]), (h[0], h[3]), (h[1], h[3]), (h[1], h[2])]
            mid = Vector(on(wall_name, (h[0] + h[1]) / 2, deep / 2, (h[2] + h[3]) / 2))
            for p, q in zip(loop, loop[1:] + ([] if door else loop[:1])):
                pts = [on(wall_name, p[0], 0, p[1]), on(wall_name, q[0], 0, q[1]), on(wall_name, q[0], deep, q[1]), on(wall_name, p[0], deep, p[1])]
                wall.quad(pts, lime, mid - sum(pts, Vector()) / 4)
            if door:
                stone.board((h[1] - h[0] + 0.02, 0.42, 0.12), on("N", (h[0] + h[1]) / 2, 0.145, -0.062), None, 0.012, "PBR_StoneSlates", 0.003)
            else:
                stone.board(sized(wall_name, h[1] - h[0] + 0.16, 0.20, 0.085), on(wall_name, (h[0] + h[1]) / 2, 0.038, h[2] - 0.040), None, 0.012, "PBR_StoneSlates", 0.005)
    wall.done("House_Walls", HOUSE)
    stone.done("House_Plinth", HOUSE)


def build_windows():
    wood, panes, inner = Shape(), Shape(), Shape(True)
    for name, wall, c, w, h, sill, across, up, glass in WINDOWS:
        a, b, t = c - w / 2, c + w / 2, sill + h
        bar = lambda wide, tall, u, z, d, thick: wood.board(sized(wall, wide, thick, tall), on(wall, u, d, z), None, 0.004 if thick > 0.04 else 0, rough=0.001)
        for u in (a + 0.03, b - 0.03):
            bar(0.06, h, u, sill + h / 2, 0.135, 0.07)
        for z in (sill + 0.035, t - 0.03):
            bar(w - 0.12, 0.07 if z < t - 0.1 else 0.06, c, z, 0.135, 0.066)
        for i in range(1, across):
            bar(0.022, h - 0.12, a + 0.06 + (w - 0.12) * i / across, sill + h / 2, 0.130, 0.032)
        for i in range(1, up):
            meet = i * 2 == up
            bar(w - 0.12, 0.045 if meet else 0.022, c, sill + 0.065 + (h - 0.125) * i / up, 0.132 if meet else 0.130, 0.046 if meet else 0.030)
        panes.quad([on(wall, u, 0.128, z) for u, z in ((a + 0.04, sill + 0.04), (b - 0.04, sill + 0.04), (b - 0.04, t - 0.04), (a + 0.04, t - 0.04))], glass, OUT[wall])
        # Inside: limewashed sides, a deep board to put things on, and a plain surround.
        inside = -OUT[wall]
        mid = on(wall, c, 0.26, sill + h / 2)
        for (u0, z0), (u1, z1) in (((a, sill), (a, t)), ((a, t), (b, t)), ((b, t), (b, sill))):
            for f0, f1 in ((0, 0.5), (0.5, 1)):
                p, q = (u0 + (u1 - u0) * f0, z0 + (z1 - z0) * f0), (u0 + (u1 - u0) * f1, z0 + (z1 - z0) * f1)
                pts = [on(wall, p[0], 0.165, p[1]), on(wall, q[0], 0.165, q[1]), on(wall, q[0], OUTER, q[1]), on(wall, p[0], OUTER, p[1])]
                inner.quad(pts, "Indoor_Limewash", mid - sum(pts, Vector()) / 4)
        inner.board(sized(wall, w + 0.18, 0.235, 0.032), on(wall, c, 0.165 + 0.1175, sill + 0.004), None, 0.006, "Indoor_BonePaint", 0.001)
        for u in (a - 0.035, b + 0.035):
            inner.board(sized(wall, 0.07, 0.020, h - 0.01), on(wall, u, OUTER + 0.009, sill + h / 2 + 0.01), None, 0, "Indoor_SeaPaint", 0.001)
        inner.board(sized(wall, w + 0.18, 0.024, 0.085), on(wall, c, OUTER + 0.011, t + 0.043), None, 0, "Indoor_SeaPaint", 0.001)
        inner.board(sized(wall, w + 0.08, 0.016, 0.06), on(wall, c, OUTER + 0.007, sill - 0.045), None, 0, "Indoor_SeaPaint", 0.001)
    wood.done("House_Sashes", HOUSE, solid="none")
    # Flat, single, looking out: from inside they are not drawn at all. Solid, so nothing is thrown through.
    panes.done("House_Panes", HOUSE)
    inner.done("House_Window_Trim", HOUSE, solid="none")


def room_walls(room):
    """Each wall of a room: name, where it stands, from, to, a way to place things on it, and which way it looks."""
    x0, x1, y0, y1 = ROOMS[room]
    return [("S", x0, x1, lambda u, d, z: Vector((u, y0 + d, z)), Vector((0, 1, 0))),
            ("N", x0, x1, lambda u, d, z: Vector((u, y1 - d, z)), Vector((0, -1, 0))),
            ("W", y0, y1, lambda u, d, z: Vector((x0 + d, u, z)), Vector((1, 0, 0))),
            ("E", y0, y1, lambda u, d, z: Vector((x1 - d, u, z)), Vector((-1, 0, 0)))]


def on_outside(room, wall):
    x0, x1, y0, y1 = ROOMS[room]
    return {"S": y0 == OUTER, "N": y1 == DEEP - OUTER, "W": x0 == OUTER, "E": x1 == LONG - OUTER}[wall]


def spans(a, b, holes):
    """What is left of a to b between the holes."""
    out, at = [], a
    for h0, h1 in sorted(holes):
        if h0 - at > 0.03:
            out.append((at, h0))
        at = max(at, h1)
    return out + ([(at, b)] if b - at > 0.03 else [])


DADO = 1.10


def build_rooms():
    for room in ROOMS:
        s = Shape(True)
        x0, x1, y0, y1 = ROOMS[room]
        for wall, a, b, at, look in room_walls(room):
            holes = list(DOORS.get((room, wall), []))
            if on_outside(room, wall):
                holes += [h for h in outside_holes(wall) if h[2] > 0 and a < (h[0] + h[1]) / 2 < b]
            # Narrow upright boards with a groove between, up to the rail.
            low = [h for h in holes if h[2] < DADO]
            n = max(1, round((b - a) / 0.13))
            wide, sunk, us = (b - a) / n, set(), [a, b]
            for i in range(1, n):
                e = a + i * wide
                if all(abs(e - h) > 0.02 for k in low for h in k[:2]):
                    us += [e - 0.005, e, e + 0.005]
                    sunk.add(round(e, 4))
            tones = [dice.uniform(0.93, 1.05) for _ in range(n + 1)]
            clip = [(max(h[0], a), min(h[1], b), h[2], min(h[3], DADO)) for h in low]
            # Points this close together must not be thinned out, so the sheet gets its own list.
            edges = {round(e, 5) for h in clip for e in h[:2]}
            us = sorted({round(u, 5) for u in us} | edges)
            vs = cuts(steps(0, DADO, 0.55), [h[2:] for h in clip])
            boards(s, us, vs, lambda u, z: at(u, -0.005 if round(u, 4) in sunk else 0, z), "Indoor_SeaPaint", look, clip,
                   lambda u: tones[min(n, int((u - a) / wide))])
            high = [(max(h[0], a), min(h[1], b), max(h[2], DADO), h[3]) for h in holes if h[3] > DADO]
            s.sheet(steps(a, b, 0.4), steps(DADO, CEILING, 0.38), lambda u, z: at(u, 0, z), "Indoor_Limewash", look, high,
                    lambda u, z: 0.97 + 0.05 * rough(u * 1.3, z * 1.3, len(room)))
            # Skirting, rail, and a small cove under the ceiling.
            gaps = [(h[0] - 0.07, h[1] + 0.07) for h in holes]
            doors = [(h[0] - 0.07, h[1] + 0.07) for h in holes if h[2] == 0]
            for section, where, up in (([(0.018, 0), (0.018, 0.115), (0, 0.13)], doors, Vector((0, 0, 0.3))),
                                   ([(0, DADO - 0.035), (0.030, DADO - 0.008), (0.030, DADO + 0.012), (0, DADO + 0.018)],
                                    [g for g, h in zip(gaps, holes) if h[2] < DADO + 0.09 and h[3] > DADO], None)):
                for u0, u1 in spans(a, b, where):
                    if up is None:
                        s.moulding(section[2:], [lambda d, z, u=u: at(u, d, z) for u in steps(u0, u1, 0.42)], "Indoor_SeaPaint", (0, 0, 1))
                        s.moulding(section[:3], [lambda d, z, u=u: at(u, d, z) for u in steps(u0, u1, 0.42)], "Indoor_SeaPaint", look)
                    else:
                        s.moulding(section, [lambda d, z, u=u: at(u, d, z) for u in steps(u0, u1, 0.42)], "Indoor_SeaPaint", look + up)
            for u0, u1 in spans(a, b, []):
                s.moulding([(0, CEILING - 0.055), (0.055, CEILING)], [lambda d, z, u=u: at(u, d, z) for u in steps(u0, u1, 0.42)], "Indoor_BonePaint", look - Vector((0, 0, 1)))
        # The ceiling: painted boards from end to end.
        n = max(1, round((y1 - y0) / 0.30))
        wide, sunk, vs = (y1 - y0) / n, set(), [y0, y1]
        for i in range(1, n):
            e = y0 + i * wide
            vs += [e - 0.005, e, e + 0.005]
            sunk.add(round(e, 4))
        tones = [dice.uniform(0.95, 1.03) for _ in range(n + 1)]
        boards(s, sorted({round(v, 5) for v in vs}), steps(x0, x1, 0.50), lambda y, x: Vector((x, y, CEILING + (0.006 if round(y, 4) in sunk else 0))),
               "Indoor_BonePaint", (0, 0, -1), (), lambda y: tones[min(n, int((y - y0) / wide))])
        if room == "Great":
            firebox(s)
        s.done(f"House_{room}_Room", HOUSE, 25)


def boards(s, us, vs, at, mat, look, holes, tone):
    """A boarded sheet: like Shape.sheet, but no point is left out and every board has its own tone."""
    seen = {}

    def corner(u, v, shade):
        key = (u, v, shade)
        if key not in seen:
            seen[key] = s.vert(at(u, v), shade)
        return seen[key]

    for a, b in zip(us, us[1:]):
        shade = tone((a + b) / 2)
        for c, d in zip(vs, vs[1:]):
            if any(h[0] < (a + b) / 2 < h[1] and h[2] < (c + d) / 2 < h[3] for h in holes):
                continue
            s.face([corner(a, c, shade), corner(b, c, shade), corner(b, d, shade), corner(a, d, shade)], mat, look)


def firebox(s):
    """The hollow in the west wall. The dressed stone round it belongs to the furniture."""
    a, b, top, back = 5.66, 6.74, 0.89, 0.06
    a2, b2, top2 = a + 0.14, b - 0.14, top - 0.10
    inside = Vector((0.2, (a + b) / 2, 0.4))
    f = [(OUTER, a, 0), (OUTER, b, 0), (OUTER, b, top), (OUTER, a, top)]
    k = [(back, a2, 0), (back, b2, 0), (back, b2, top2), (back, a2, top2)]
    for i in range(4):
        j = (i + 1) % 4
        pts = [Vector(p) for p in (f[i], f[j], k[j], k[i])]
        s.quad(pts, "Indoor_Soot", inside - sum(pts, Vector()) / 4)
    s.quad([Vector(p) for p in k], "Indoor_Soot", (1, 0, 0))


KITCHEN = 3.60  # slate south of this, boards north of it


def build_floors():
    wood, slate = Shape(), Shape(True)

    def plank(x0, x1, y0, y1):
        """The top of one floorboard and its worn edges. Nobody sees the rest."""
        e, d = 0.004, 0.006
        lift = dice.uniform(-0.0015, 0.0015)
        ys = [(y0 + 0.001, -d), (y0 + e, lift), (y1 - e, lift), (y1 - 0.001, -d)]
        xs = steps(x0 + 0.001, x1 - 0.001, 0.42)
        rows = [[wood.vert((x, y, z)) for y, z in ys] for x in xs]
        for p, q in zip(rows, rows[1:]):
            for k in range(3):
                wood.face([p[k], p[k + 1], q[k + 1], q[k]], "PBR_DockPlanks", (0, 0, 1))

    for x0, x1, y0, y1 in ((0.35, 7.20, KITCHEN + 0.04, 8.65), (7.32, 9.58, 3.98, 5.08), ROOMS["Mara"], ROOMS["Visitor"]):
        n = round((y1 - y0) / 0.24)
        for i in range(n):
            a, b = y0 + (y1 - y0) * i / n, y0 + (y1 - y0) * (i + 1) / n
            x = x0
            while x < x1 - 1e-6:
                end = x + dice.uniform(1.7, 3.4)
                end = x1 if end > x1 - 0.9 else end
                plank(x, end, a, b)
                x = end
    # Something dark under the joints, so that neither light nor a footstep falls through.
    for x0, x1, y0, y1 in ((0.35, 7.20, KITCHEN, 8.65), (7.20, 9.70, 3.98, 5.08), ROOMS["Mara"], ROOMS["Visitor"]):
        wood.sheet(steps(x0, x1, 1.2), steps(y0, y1, 1.2), lambda u, v: (u, v, -0.008), "PBR_DarkTimber", (0, 0, 1))
    # Where one floor meets another.
    tread = lambda x, y, w, d: wood.board((w, d, 0.030), (x, y, -0.011), None, 0.004, "PBR_DarkTimber", 0.0008)
    tread(3.775, KITCHEN + 0.02, 6.85, 0.045)
    tread(8.00, 3.92, 0.96, 0.124)
    tread(8.30, 5.14, 0.96, 0.124)
    tread(7.26, 4.53, 0.124, 1.10)
    tread(9.64, 4.53, 0.124, 1.10)

    for x0, x1, y0, y1 in ((0.35, 7.20, 0.35, KITCHEN), ROOMS["Bath"]):
        y, row = y0, 0
        while y < y1 - 1e-6:
            deep = dice.uniform(0.38, 0.52)
            y2 = y1 if y + deep > y1 - 0.25 else y + deep
            x = x0 - (0.22 if row % 2 else 0)
            while x < x1 - 1e-6:
                x2 = x + dice.uniform(0.42, 0.62)
                x2 = x1 if x2 > x1 - 0.22 else x2
                a = max(x, x0)
                if x2 - a > 0.05:
                    flag(slate, a, x2, y, y2)
                x = x2
            y, row = y2, row + 1
    # Lime between the flags.
    for x0, x1, y0, y1 in ((0.35, 7.20, 0.35, KITCHEN), ROOMS["Bath"]):
        slate.sheet(steps(x0, x1, 0.9), steps(y0, y1, 0.9), lambda u, v: (u, v, -0.007), "Indoor_Slate", (0, 0, 1), shade=lambda u, v: 1.9)
    wood.done("House_Boards", HOUSE, 25)
    slate.done("House_Slates", HOUSE, 25)


def flag(s, x0, x1, y0, y1):
    """A slate flagstone, its edges chipped and hollowed by feet."""
    g, e, shade = 0.005, 0.012, dice.uniform(0.72, 1.22)
    j = lambda: dice.uniform(-0.004, 0.004)
    lift = dice.uniform(-0.002, 0.002)
    foot = [Vector((x, y, -0.007)) for x, y in ((x0 + g, y0 + g), (x1 - g, y0 + g), (x1 - g, y1 - g), (x0 + g, y1 - g))]
    top = [Vector((x + j(), y + j(), lift + j() * 0.25)) for x, y in ((x0 + g + e, y0 + g + e), (x1 - g - e, y0 + g + e), (x1 - g - e, y1 - g - e), (x0 + g + e, y1 - g - e))]
    f, t = [s.vert(p, shade * 0.8) for p in foot], [s.vert(p, shade * dice.uniform(0.92, 1.08)) for p in top]
    middle = s.vert(sum(top, Vector()) / 4 - Vector((0, 0, 0.002)), shade * 1.06)
    for k in range(4):
        n = (k + 1) % 4
        s.face([f[k], f[n], t[n], t[k]], "Indoor_Slate", (0, 0, 1))
        s.face([t[k], t[n], middle], "Indoor_Slate", (0, 0, 1))


def leaf(name, hinge, wide, tall, shut, open_, thick_way):
    """A boarded door on its own hinge. It lies along +x from there when at 0
    degrees; `shut` and `open_` say where it stands. `thick_way` puts its
    thickness to the side of y that is inside the frame."""
    s = Shape(True)
    front = name == "Front"
    t, body = 0.030, "Indoor_SeaPaintDark"
    y = lambda d: thick_way * d
    n = 6 if wide > 0.93 else 5
    for i in range(n):
        w = (wide - 0.012) / n
        s.board((w - 0.004, t, tall - 0.018), (0.006 + w * (i + 0.5), y(0.030), tall / 2 + 0.004), None, 0.005, body, 0.001, dice.uniform(0.9, 1.1))
    # Ledges and a brace on the hinge side of the thickness, away from the stop.
    for z in (0.24, 1.06, tall - 0.24):
        s.board((wide - 0.10, 0.020, 0.13), (wide / 2, y(0.006), z), None, 0, body, 0.001, 0.95)
    for z0, z1 in ((0.31, 0.99), (1.13, tall - 0.31)):
        a, b = Vector((0.09, 0, z0)), Vector((wide - 0.09, 0, z1))
        turn = -math.atan2(b.z - a.z, b.x - a.x)
        s.board(((b - a).length - 0.03, 0.018, 0.10), ((a.x + b.x) / 2, y(0.006), (z0 + z1) / 2), Matrix.Rotation(turn, 4, "Y"), 0, body, 0.001, 0.95)
    for z in (0.24, tall - 0.24):
        s.board((wide * 0.62, 0.007, 0.034), (wide * 0.31, y(0.0485), z), None, 0, "Iron_Forged", 0.0006)
        s.tube([(0.0, y(0.050), z - 0.045), (0.0, y(0.050), z + 0.045)], 0.010, "Iron_Forged", 6)
    # A thumb latch: plate and bow outside, a bar inside.
    x = wide - 0.075
    for d, way in ((0.046, 1), (-0.004, -1)):
        s.board((0.040, 0.006, 0.17), (x, y(d), 1.02), None, 0, "Iron_Forged", 0.0004)
        s.tube([(x, y(d), 0.95), (x, y(d + way * 0.040), 0.975), (x, y(d + way * 0.044), 1.02), (x, y(d + way * 0.040), 1.065), (x, y(d), 1.09)], 0.0075, "Brass_Aged" if front else "Iron_Forged", 5)
    o = s.done(f"House_Door_{name}", HOUSE @ Matrix.Translation(hinge) @ spin(math.radians(open_)), 25, solid="hull")
    o["shut"] = float(shut)  # degrees, in the house's frame, for the day doors work
    o["open"] = float(open_)


def build_doors():
    wood, trim = Shape(), Shape(True)
    # The front door's frame stands at the inner face; its leaf shuts against it.
    for x in (5.4875, 6.5125):
        wood.board((0.075, 0.13, 2.15), (x, 8.715, 1.075), None, 0.006)
    wood.board((0.95, 0.13, 0.10), (6.0, 8.715, 2.10), None, 0.006)
    for x in (5.415, 6.585):
        trim.board((0.09, 0.022, 2.14), (x, 8.640, 1.07), None, 0.005, "Indoor_SeaPaint", 0.001)
    trim.board((1.30, 0.026, 0.10), (6.0, 8.638, 2.19), None, 0.005, "Indoor_SeaPaint", 0.001)
    # Inside doors: lining through the wall, and a surround on both sides.
    for axis, c, clear, side, mid, head in (("x", 8.00, 0.90, 0.04, 3.92, 2.09), ("x", 8.30, 0.90, 0.04, 5.14, 2.09), ("y", 4.53, 0.92, 0.09, 9.64, 2.09)):
        flat = (lambda a, d, z: (a, d, z)) if axis == "x" else (lambda a, d, z: (d, a, z))
        for way in (-1, 1):
            trim.board(flat(side, 0.136, head), flat(c + way * (clear + side) / 2, mid, head / 2), None, 0, "Indoor_SeaPaint", 0.001)
        trim.board(flat(clear, 0.136, 0.04), flat(c, mid, head - 0.02), None, 0, "Indoor_SeaPaint", 0.001)
        for face in (-1, 1):
            d = mid + face * 0.068
            # The hall is as wide as its end door, so there is no room for a surround there.
            if axis == "y" and face == -1:
                trim.board(flat(1.10, 0.020, 0.075), flat(c, d, head + 0.0375), None, 0.004, "Indoor_SeaPaint", 0.001)
                continue
            for way in (-1, 1):
                a = c + way * ((clear + side * 2) / 2 + 0.02)
                if axis == "y" and way == 1:
                    continue
                trim.board(flat(0.075, 0.020, head), flat(a, d, head / 2), None, 0.004, "Indoor_SeaPaint", 0.001)
            trim.board(flat(clear + 2 * side + 0.14 * (axis == "x"), 0.024, 0.085), flat(c, d, head + 0.042), None, 0.004, "Indoor_SeaPaint", 0.001)
    # The hall opens from the great room without a door.
    trim.quad([(7.20, 3.98, 2.20), (7.32, 3.98, 2.20), (7.32, 5.08, 2.20), (7.20, 5.08, 2.20)], "Indoor_SeaPaint", (0, 0, -1))
    for y, way in ((3.98, 1), (5.08, -1)):
        trim.quad([(7.20, y, 0), (7.32, y, 0), (7.32, y, 2.20), (7.20, y, 2.20)], "Indoor_SeaPaint", (0, way, 0))
        trim.board((0.022, 0.075, 2.20), (7.192, y - way * 0.0375, 1.10), None, 0.004, "Indoor_SeaPaint", 0.001)
    trim.board((0.026, 1.27, 0.09), (7.190, 4.53, 2.245), None, 0.004, "Indoor_SeaPaint", 0.001)
    # Three beams carry the ceiling; the lamp over the table hangs from the middle one.
    for x in (1.95, 3.90, 5.85):
        w, h = 0.085, 0.165
        line = [(-w, 0), (-w, -h + 0.018), (-w + 0.018, -h), (w - 0.018, -h), (w, -h + 0.018), (w, 0)]
        wood.prism(line, [lambda p, q, y=y: Vector((x + p + 0.006 * rough(y, x), y, CEILING + q + 0.006 * rough(y * 0.7, x, 4))) for y in steps(0.36, 8.64, 0.42)], "PBR_DarkTimber")
    wood.done("House_Beams", HOUSE)
    trim.done("House_Door_Trim", HOUSE, 25)
    leaf("Front", (6.475, 8.65, 0), 0.95, 2.05, 180, 275, -1)
    leaf("Bath", (7.55, 3.86, 0), 0.90, 2.05, 0, -90, 1)
    leaf("Mara", (7.85, 5.20, 0), 0.90, 2.05, 0, 90, -1)
    leaf("Visitor", (9.70, 4.99, 0), 0.92, 2.05, -90, 0, -1)


HOOD = (5.00, 7.00)


def build_roof():
    slates, wood, iron = Shape(), Shape(), Shape()
    tails = [0.25 + 0.6145 * i for i in range(22)]
    under = slate_roof(slates, wood, -0.20, LONG + 0.20, DEEP / 2, DEEP / 2, PLATE, PITCH, 0.30, 0.115, 0.045, tails, HOOD, lay=("Slates_House", HOUSE, 42))
    for x, face in ((-0.20, -1), (LONG + 0.20, 1)):
        bargeboards(wood, x, DEEP / 2, DEEP / 2, 0.30, PLATE, PITCH, 0.19, face)
    # Over the front door the slates run on at a flatter pitch, on two brackets.
    ya, yb, za, fall = 9.02, 10.12, 2.70, 0.32
    top = lambda x, y: za - (y - ya) * fall - 0.012 * math.sin(math.pi * (x - HOOD[0]) / 2) + 0.006 * rough(x * 2, y * 2)
    xs, ys = steps(*HOOD, 0.4), steps(ya, yb, 0.28)
    faces = [[[slates.vert((x, y, top(x, y) - d)) for y in ys] for x in xs] for d in (0, 0.075)]
    skin = "Roof_SlateShingle"
    for i in range(len(xs) - 1):
        for j in range(len(ys) - 1):
            for g in faces:
                slates.face([g[i][j], g[i + 1][j], g[i + 1][j + 1], g[i][j + 1]], skin)
        for j in (0, -1):
            slates.face([faces[0][i][j], faces[0][i + 1][j], faces[1][i + 1][j], faces[1][i][j]], skin)
    for i in (0, -1):
        for j in range(len(ys) - 1):
            slates.face([faces[0][i][j], faces[0][i][j + 1], faces[1][i][j + 1], faces[1][i][j]], skin)
    lie = Matrix.Rotation(-math.atan(fall), 4, "X")
    x = HOOD[0]
    while x < HOOD[1] - 0.05:
        w = min(dice.uniform(0.17, 0.25), HOOD[1] - x)
        y = yb - 0.09 + dice.uniform(0, 0.02)
        slates.board((w - 0.006, 0.25, 0.014), (x + w / 2, y, top(x + w / 2, y) + 0.010), lie, 0, skin, 0.003)
        x += w
    for x in HOOD:
        wood.board((0.030, 1.08, 0.13), (x + (0.014 if x > 6 else -0.014), 9.58, top(x, 9.58) - 0.05), lie, 0.005)
    wood.board((1.94, 0.075, 0.095), (6.0, 9.99, top(6.0, 9.99) - 0.122), None, 0.008)
    for x in (5.36, 6.64):
        # A post on the wall, an arm, and one sawn curve between them.
        wood.board((0.075, 0.075, 1.02), (x, 9.040, 1.86), None, 0.008)
        wood.board((0.070, 1.00, 0.080), (x, 9.50, 2.27), None, 0.008)
        bend = [(9.07 + 0.80 * (1 - math.cos(t)), 1.42 + 0.80 * math.sin(t)) for t in [i * math.pi / 2 / 7 for i in range(8)]]
        ring = [(y - 0.028, z + 0.028) for y, z in bend] + [(y + 0.028, z - 0.028) for y, z in reversed(bend)]
        for k in range(7):
            piece = [ring[k], ring[k + 1], ring[-k - 2], ring[-k - 1]]
            wood.prism(piece, [lambda p, q, e=e: Vector((x + e, p, q)) for e in (-0.028, 0.028)], "PBR_DarkTimber")
    # Gutters: half round, on the fall, broken by the hood; and what leads down.
    half = [(math.cos(t) * 0.062, math.sin(t) * 0.062) for t in [math.pi + i * math.pi / 6 for i in range(7)]]
    inner = [(p * 0.88, q * 0.88) for p, q in reversed(half)]
    drop = lambda x, y: under(x, DEEP / 2 + 0.30) + 0.055
    for y, runs in ((9.362, ((-0.18, HOOD[0] - 0.04, -1), (HOOD[1] + 0.04, LONG + 0.18, 1))), (-0.362, ((-0.18, LONG + 0.18, 1),))):
        for a, b, low in runs:
            tilt = lambda x: -0.035 * ((b - x) if low < 0 else (x - a)) / (b - a)
            iron.prism(half + inner, [lambda p, q, x=x: Vector((x, y + p, drop(x, y) + tilt(x) + q)) for x in steps(a, b, 1.8)], "Iron_Forged")
            for x in steps(a + 0.3, b - 0.3, 1.25):
                wide = -1 if y > 0 else 1
                iron.tube([(x, y + wide * 0.066, drop(x, y) + tilt(x) - 0.02), (x, y, drop(x, y) + tilt(x) - 0.070), (x, y - wide * 0.066, drop(x, y) + tilt(x) - 0.02)], 0.008, "Iron_Forged", 4)
    for x, foot in ((0.12, 0.05), (LONG - 0.30, 0.86)):
        z = drop(x, 9.36) - 0.09
        iron.tube([(x, 9.362, z + 0.03), (x, 9.355, z - 0.06), (x, 9.20, z - 0.22), (x, 9.085, z - 0.34), (x, 9.075, z - 0.5), (x, 9.075, foot + 0.12), (x, 9.12, foot + 0.02), (x, 9.24, foot - 0.03)], 0.036, "Iron_Forged", 8)
        for h in (0.95 if foot < 0.5 else 1.25, 1.85):
            iron.board((0.11, 0.05, 0.03), (x, 9.045, h), None, 0.004, "Iron_Forged")
    # The bath heater's pipe comes out through the wall and turns up past the eaves.
    fx, fz = 7.56, 2.20
    ring = [[iron.vert((fx + r * math.cos(k * math.tau / 14), -d, fz + r * math.sin(k * math.tau / 14))) for k in range(14)] for r, d in ((0.11, -0.01), (0.105, 0.012), (0.045, 0.018))]
    for p, q in zip(ring, ring[1:]):
        for k in range(14):
            iron.face([p[k], p[(k + 1) % 14], q[(k + 1) % 14], q[k]], "Iron_Forged", (0, -1, 0.001))
    iron.tube([(fx, 0.30, fz), (fx, -0.02, fz), (fx, -0.36, fz), (fx, -0.45, fz + 0.03), (fx, -0.49, fz + 0.12), (fx, -0.49, 3.30)], 0.05, "Iron_Forged", 10)
    iron.lathe([(0.055, 3.22), (0.062, 3.23), (0.062, 3.26), (0.052, 3.27)], 10, "Iron_Forged", (fx, -0.49))
    iron.lathe([(0.115, 3.36), (0.115, 3.37), (0.0, 3.45)], 12, "Iron_Forged", (fx, -0.49))
    for k in range(3):
        a = k * math.tau / 3
        iron.tube([(fx + 0.046 * math.cos(a), -0.49 + 0.046 * math.sin(a), 3.25), (fx + 0.07 * math.cos(a), -0.49 + 0.07 * math.sin(a), 3.38)], 0.005, "Iron_Forged", 4)
    slates.done("House_Roof", HOUSE)
    wood.done("House_Roof_Timber", HOUSE, solid="none")
    iron.done("House_Iron", HOUSE, solid="none")


def build_chimney():
    stone, pots, lead = Shape(), Shape(), Shape()
    # Rings of points going up: the breast on the gable, its shoulders, the stack, two courses standing out.
    levels = [(-0.95, 0.07, 0), (-0.45, 0.06, 0), (0.0, 0.05, 0), (0.05, 0.0, 0)] + [(z, 0.0, 0) for z in (0.45, 0.9, 1.35, 1.8, 2.25, 2.7, 3.0, 3.3)]
    levels += [(3.43, 0.0, 0.33), (3.57, 0.0, 0.67), (3.70, 0.0, 1)] + [(z, 0.0, 1) for z in (4.2, 4.7, 5.2, 5.7, 6.2, 6.7, 7.16)]
    levels += [(7.17, 0.05, 1), (7.30, 0.055, 1), (7.31, 0.09, 1), (7.44, 0.09, 1), (7.55, 0.02, 1)]
    rings = []
    for z, out, f in levels:
        x0, x1 = -0.30 - out, 0.03 + 0.37 * f + (out if f else 0)
        y0, y1 = 5.25 + 0.47 * f - out, 7.15 - 0.47 * f + out
        c = 0.03
        sides = []
        for a, b in (((x0 + c, y0), (x1 - c, y0)), ((x1, y0 + c), (x1, y1 - c)), ((x1 - c, y1), (x0 + c, y1)), ((x0, y1 - c), (x0, y0 + c))):
            n = 4 if abs(b[1] - a[1]) > abs(b[0] - a[0]) else 2
            sides += [(a[0] + (b[0] - a[0]) * i / n, a[1] + (b[1] - a[1]) * i / n) for i in range(n + 1)]
        ring = []
        for k, (x, y) in enumerate(sides):
            push = 0.018 * rough(k * 1.7, z * 1.9, 6)
            way = Vector((x - (x0 + x1) / 2, y - (y0 + y1) / 2, 0)).normalized()
            ring.append(stone.vert(Vector((x, y, z + 0.010 * rough(k, z * 3))) + way * push))
        rings.append(ring)
    n = len(rings[0])
    for p, q in zip(rings, rings[1:]):
        for k in range(n):
            stone.face([p[k], p[(k + 1) % n], q[(k + 1) % n], q[k]], "PBR_StoneSlates")
    stone.face(rings[0], "PBR_StoneSlates")
    stone.face(rings[-1], "PBR_StoneSlates")
    for y, h, r in ((5.98, 0.35, 0.125), (6.42, 0.32, 0.115)):
        pots.lathe([(r + 0.02, 7.50), (r + 0.015, 7.58), (r, 7.62), (r * 0.92, 7.55 + h * 0.75), (r * 0.98, 7.55 + h * 0.84), (r * 1.12, 7.55 + h * 0.88), (r * 1.12, 7.55 + h * 0.96),
                    (r * 0.98, 7.55 + h), (r * 0.78, 7.55 + h), (r * 0.74, 7.60), (0, 7.58)], 14, "Trim_Terracotta", (0.05, y))
        pots.lathe([(r + 0.11, 7.52), (r + 0.06, 7.575), (r + 0.015, 7.60)], 18, "Station_Lead", (0.05, y))
    # Lead where the stack comes through the slates, stepped up the slope.
    peak = lambda y: PLATE + (DEEP / 2 - abs(y - DEEP / 2)) * PITCH + 0.115 * math.sqrt(1 + PITCH * PITCH)
    lie = Matrix.Rotation(-math.atan(PITCH), 4, "X")
    long = 0.96 * math.sqrt(1 + PITCH * PITCH)
    lead.board((0.10, long + 0.18, 0.014), (0.45, 6.20, peak(6.20) + 0.008), lie, 0.003, "Station_Lead")
    for i in range(4):
        y = 5.84 + 0.24 * i
        lead.board((0.012, 0.235, 0.24), (0.418, y, peak(y) + 0.10), None, 0.002, "Station_Lead")
    lead.board((0.74, 0.012, 0.18), (0.05, 6.702, peak(6.68) + 0.08), None, 0.002, "Station_Lead")
    lead.board((0.80, 0.20, 0.014), (0.10, 6.80, peak(6.80) + 0.012), lie, 0.003, "Station_Lead")
    stone.done("House_Chimney", HOUSE, 40)
    pots.done("House_Chimney_Pots", HOUSE, solid="none")
    lead.done("House_Chimney_Lead", HOUSE, solid="none")


def build_outside():
    stone, wood, logs, slates = Shape(), Shape(), Shape(), Shape()
    # The front step: three slabs across the landing, two for the step below.
    laid = lambda x0, x1, y0, y1, z0, z1: stone.board((x1 - x0 - 0.008, y1 - y0 - 0.008, z1 - z0), ((x0 + x1) / 2, (y0 + y1) / 2, (z0 + z1) / 2), None, 0.016, "PBR_StoneSlates", 0.007)
    for x0, x1 in ((4.90, 5.58), (5.58, 6.41), (6.41, 7.10)):
        laid(x0, x1, 9.03, 9.74, -0.17, -0.02)
    for x0, x1 in ((4.90, 5.95), (5.95, 7.10)):
        laid(x0, x1, 9.74, 10.40, -0.17, -0.02)
    laid(4.95, 7.05, 9.05, 10.36, -0.75, -0.16)
    for x0, x1 in ((4.90, 6.12), (6.12, 7.10)):
        laid(x0, x1, 10.36, 10.76, -0.75, -0.15)
    # The wood store: two posts, a boarded side at each end, a slate top, and this winter's logs.
    a, b, out = 2.90, 4.60, -0.80  # between the two windows
    for x in (a + 0.04, b - 0.04):
        wood.board((0.08, 0.08, 1.98), (x, out + 0.05, 0.60), None, 0.008)
        wood.board((0.06, 0.06, 2.24), (x, -0.045, 0.74), None, 0.008)
        for i in range(8):
            wood.board((0.022, 0.70, 0.155), (x + (0.045 if x > 3.5 else -0.045), -0.40, -0.14 + i * 0.168), Matrix.Rotation(dice.uniform(-0.012, 0.012), 4, "X"), 0.004, "PBR_DockPlanks")
    fall = 0.42
    top = lambda y: 1.96 + (y + 0.05) * fall
    wood.board((b - a + 0.10, 0.07, 0.10), ((a + b) / 2, out + 0.05, top(out + 0.05) - 0.075), None, 0.008)
    lie = Matrix.Rotation(math.atan(fall), 4, "X")
    slates.board((b - a + 0.12, 1.02, 0.045), ((a + b) / 2, -0.46, top(-0.46)), lie, 0, "Roof_SlateShingle", 0.004)
    x = a - 0.06
    while x < b + 0.02:
        w = min(dice.uniform(0.17, 0.25), b + 0.06 - x)
        y = out - 0.06 - dice.uniform(0, 0.02)
        slates.board((w - 0.006, 0.25, 0.013), (x + w / 2, y, top(y) + 0.032), lie, 0, "Roof_SlateShingle", 0.003)
        x += w
    slates.tube([(x, -0.015, top(-0.01) + 0.035) for x in steps(a - 0.05, b + 0.05, 0.5)], 0.030, "Station_Lead", 5)
    # Split logs stacked end out, bigger ones low down.
    z, row = -0.24, 0
    while z < 0.95:
        x = a + 0.12 + (0.06 if row % 2 else 0)
        while x < b - 0.12:
            r = dice.uniform(0.050, 0.078) * (1.12 - 0.12 * z)
            if not (row > 7 and x > 3.9 + dice.uniform(-0.1, 0.1)):
                kind, turn = dice.choice((3, 5, 6, 7)), dice.uniform(0, 6)
                line = []
                for k in range(kind):
                    t = turn + k * math.tau / kind
                    q = r * (1.18 if kind == 3 else 1) * dice.uniform(0.88, 1.08)
                    line.append((q * math.cos(t), q * math.sin(t)))
                y0, y1 = out + dice.uniform(0.10, 0.17), -0.10
                skew = dice.uniform(-0.02, 0.02)
                logs.prism(line, [lambda p, q, y=y, e=e: Vector((x + r + p + e * skew, y, z + r + q)) for y, e in ((y0, 0), (y1, 1))], "PBR_DockPlanks" if kind == 3 or dice.random() < 0.4 else "PBR_DarkTimber")
            x += 2 * r * 0.98
        z += 0.112
        row += 1
    stone.done("House_Step", HOUSE)
    wood.done("House_Woodstore", HOUSE)
    logs.done("House_Woodstore_Logs", HOUSE, 25, solid="hull")
    slates.done("House_Woodstore_Roof", HOUSE)
    # Roof water goes into a butt by the north-east corner, as at the real station.
    butt, at = Shape(), HOUSE @ Matrix.Translation((LONG - 0.30, 9.46, -0.30))
    tall, n = 0.92, 14
    belly = lambda t: 0.255 + 0.055 * math.sin(math.pi * t) ** 0.8
    for k in range(n):
        a0, a1 = (k + 0.012) * math.tau / n, (k + 0.988) * math.tau / n
        off = 0.003 * math.sin(k * 2.7)
        out = [[butt.vert(((belly(t) + off) * math.cos(a), (belly(t) + off) * math.sin(a), t * tall)) for a in (a0, a1)] for t in (0, 0.25, 0.5, 0.75, 1)]
        lip = [butt.vert((0.232 * math.cos(a), 0.232 * math.sin(a), z)) for z in (tall, tall - 0.06) for a in (a0, a1)]
        for p, q in zip(out, out[1:]):
            butt.face([p[0], p[1], q[1], q[0]], "PBR_DockPlanks")
        butt.face([out[-1][0], out[-1][1], lip[1], lip[0]], "PBR_DockPlanks")
        butt.face([lip[0], lip[1], lip[3], lip[2]], "PBR_DockPlanks")
    for t in (0.08, 0.30, 0.70, 0.92):
        butt.lathe([(belly(t - 0.018), (t - 0.018) * tall), (belly(t - 0.018) + 0.010, (t - 0.017) * tall), (belly(t + 0.018) + 0.010, (t + 0.017) * tall), (belly(t + 0.018), (t + 0.018) * tall)], 20, "Iron_Forged")
    butt.done("House_Rain_Butt", at, solid="hull")
    water = Shape()
    water.quad([(0.235 * math.cos(k * math.tau / 14), 0.235 * math.sin(k * math.tau / 14), 0.868) for k in range(14)], "Rain_Water", (0, 0, 1))
    water.done("House_Rain_Water", at, solid="none")


def lamp(name, at, colour, watts, **tags):
    d = bpy.data.lights.new(name, "POINT")
    d.color, d.energy, d.shadow_soft_size = colour, watts, 0.06
    things = bpy.data.collections.get("Things") or WORLD
    return put(name, d, Matrix.Translation(HOUSE @ Vector(at)), things, kind="light", **tags)


def build_lamps():
    lamp("house_fireplace", (0.62, 6.20, 0.42), (1.0, 0.44, 0.14), 110, embers=3, flicker=1.0)
    lamp("house_door", (5.15, 9.25, 1.95), (1.0, 0.68, 0.30), 60, flicker=1.0)
    # Its lantern is the one every lamp here has. props.py knows it by the end of its name.
    old = bpy.data.objects["Door_WallLantern"]
    size = old.matrix_world.to_scale().x
    hook = Vector((5.15, 9.25, 1.95 + 0.196 * size))
    put("House_Door_Lantern", old.data, HOUSE @ Matrix.Translation(hook) @ spin(0.5) @ Matrix.Scale(size, 4), solid="none", hang=True)
    iron = Shape()
    iron.board((0.045, 0.012, 0.20), (5.15, 9.006, hook.z - 0.02), None, 0.003, "Iron_Forged")
    iron.tube([(5.15, 9.0, hook.z - 0.08), (5.15, 9.09, hook.z + 0.030), (5.15, 9.19, hook.z + 0.052), (5.15, 9.262, hook.z + 0.040), (5.15, 9.278, hook.z + 0.012), (5.15, 9.262, hook.z - 0.010), (5.15, 9.240, hook.z - 0.004)], 0.009, "Iron_Forged", 6)
    iron.done("House_Door_Bracket", HOUSE, solid="none")


def look_up():
    """Whoever steps off the boat sees the whole tower."""
    for o in bpy.context.scene.objects:
        if o.get("kind") == "spawn" and o.get("id") == "start":
            way = Vector(START_LOOKS_AT) - (o.matrix_world.translation + Vector((0, 0, 1.62)))
            o.rotation_mode = "QUATERNION"
            o.rotation_quaternion = way.to_track_quat("Y", "Z")


def main():
    global WORLD
    WORLD = bpy.data.collections["World"]
    take_down()
    for build in (build_tower, build_lantern, build_entry, build_walls, build_windows, build_rooms, build_floors, build_doors,
                  build_roof, build_chimney, build_outside, build_lamps):
        build()
    tower_inside.build(sys.modules[__name__])
    porch_steps.build(sys.modules[__name__])
    look_up()
    bpy.context.view_layer.update()
    total = 0
    for o in made:
        if o.type == "MESH":
            n = sum(len(p.vertices) - 2 for p in o.data.polygons)
            total += n
            print(f"  {o.name}: {n} triangles")
    print(f"created the station: {len(made)} objects, {total} triangles")
    bpy.ops.outliner.orphans_purge(do_recursive=True)
    bpy.context.preferences.filepaths.save_version = 0
    bpy.ops.wm.save_mainfile(compress=True)


try:
    main()
except Exception:
    traceback.print_exc()
    print("PROBLEM: the station was not built, and nothing was saved")
    sys.stdout.flush()
    os._exit(1)
