"""The inside of the lighthouse: in at the porch door, through the oil room and
two metres of wall, up an iron stair wound round the well, through a hatch into
the lantern and out on the gallery. Photographs: reference/lighthouse-inside.

Called by station.py, whose shapes and numbers it uses (`st`). Heights are
heights above the sea; places in the tower are measured from its middle.
"""

import functools
import math
import random

import bpy
from mathutils import Matrix, Vector

from mindtide import each

FLOOR = 6.55       # the porch deck, and the same all the way in
WELL = 1.95        # the round of the wall inside, the same all the way up
TOP = 29.02        # the lantern floor
NEWEL = 1.02       # where the treads end; the well is open inside that
STEPS = 117
TURN = math.radians(10.2)     # from one tread to the next
START = math.radians(148.5 + 36)
HALF, TALL = 0.41, 2.10       # the way through the wall: half its width, its height
HATCH = 12.5       # treads that have the hatch over them
GALLERY = 7        # which of the lantern's sixteen plates is the door
BACK, FRONT, SIDE = 0.42, 2.83, 1.93   # the oil room, in the porch's own metres
LEAF = Vector((2.985, 0.115, 6.63))    # hinge of the porch door
OPEN = 97         # inwards: Mara stands outside


def rise():
    return (TOP - FLOOR) / STEPS


def end():
    return START + STEPS * TURN


def at(r, a, z):
    return Vector((r * math.cos(a), r * math.sin(a), z))


# --- the porch door, which was only a picture of one

def own_dice(make):
    """The station throws one set of dice for everything, so what is made in here
    brings its own: nothing outside changes when something inside does."""
    @functools.wraps(make)
    def made(st, *rest):
        shared, st.dice = st.dice, random.Random(make.__name__)
        try:
            return make(st, *rest)
        finally:
            st.dice = shared
    return made


def finish_door(st, me, names):
    """The pane was a square one stuck on the boards, in a round ring. Cut a round hole
    and glaze it, and give the inner side its ring, its ledges and its knob."""
    import bmesh
    dark, brass = names.index("PBR_DarkTimber"), names.index("Brass_Aged")
    square = {names.index(n) for n in ("Glass_WindowPane", "Emissive_WindowFar")}
    bm = bmesh.new()
    bm.from_mesh(me)
    bmesh.ops.delete(bm, geom=[v for v in bm.verts if v.link_faces and {f.material_index for f in v.link_faces} <= square], context="VERTS")
    bm.to_mesh(me)
    bm.free()
    middle = Vector((0.04, 0.465, 1.47))
    tool, cut = bpy.data.meshes.new("cut"), bmesh.new()
    bmesh.ops.create_cone(cut, cap_ends=True, segments=32, radius1=0.143, radius2=0.143, depth=0.5, matrix=Matrix.Translation(middle) @ Matrix.Rotation(math.pi / 2, 4, "Y"))
    for f in cut.faces:
        f.material_index = dark
    cut.to_mesh(tool)
    cut.free()
    for m in me.materials:
        tool.materials.append(m)
    leaf, drill = (bpy.data.objects.new(n, d) for n, d in (("cut_leaf", me), ("cut_drill", tool)))
    for o in (leaf, drill):
        bpy.context.scene.collection.objects.link(o)
    by = leaf.modifiers.new("hole", "BOOLEAN")
    by.operation, by.object, by.solver = "DIFFERENCE", drill, "EXACT"
    bpy.context.view_layer.update()
    bm = bmesh.new()
    bm.from_mesh(leaf.evaluated_get(bpy.context.evaluated_depsgraph_get()).to_mesh())
    for o in (leaf, drill):
        bpy.data.objects.remove(o)
    bpy.data.meshes.remove(tool)
    me.materials.append(st.paint("Glass_House"))
    glass = len(me.materials) - 1
    spot = lambda r, a, x: bm.verts.new(Vector((x, middle.y + r * math.cos(a), middle.z + r * math.sin(a))))
    turns = [k * math.tau / 32 for k in range(32)]
    for x, way in ((0.046, 1), (0.040, -1)):
        bm.faces.new([spot(0.150, a, x) for a in turns][::way]).material_index = glass

    def lathe(rows, at=None):
        rings = [[spot(r, a, x) if at is None else bm.verts.new(at + Vector((x, r * math.cos(a), r * math.sin(a)))) for a in turns] for r, x in rows]
        for p, q in zip(rings, rings[1:]):
            for k in range(32):
                f = bm.faces.new((p[k], p[(k + 1) % 32], q[(k + 1) % 32], q[k]))
                f.material_index, f.smooth = brass, True

    # Rings run from the wall outwards into the room.
    lathe([(0.186, -0.018), (0.184, -0.034), (0.172, -0.044), (0.156, -0.040), (0.142, -0.028), (0.142, 0.0)])
    lathe([(0.030, -0.018), (0.030, -0.026), (0.012, -0.030), (0.012, -0.055), (0.026, -0.062), (0.031, -0.076), (0.024, -0.090), (0.001, -0.094)], Vector((0, 0.86, 0.97)))
    for z, high in ((0.24, 0.15), (1.09, 0.13), (1.90, 0.15)):
        made = bmesh.ops.create_cube(bm, size=1.0, matrix=Matrix.Translation((-0.034, 0.465, z)) @ Matrix.Diagonal((0.032, 0.86, high, 1.0)))["verts"]
        for f in {f for v in made for f in v.link_faces}:
            f.material_index = dark
        bmesh.ops.bevel(bm, geom=each(e for v in made for e in v.link_edges), offset=0.006, segments=1, affect="EDGES", material=dark)
    bm.normal_update()
    bm.to_mesh(me)
    bm.free()


def old_door(st):
    """The leaf comes off the old porch and hangs on its own hinge. Its first place
    is kept on it, so a later run can hang it again."""
    door = bpy.data.objects.get("Porch_Door")
    if door is None:
        o = bpy.data.objects["Cove_Lighthouse_Details"]
        local = st.ENTRY.inverted() @ o.matrix_world
        import bmesh
        bm = bmesh.new()
        bm.from_mesh(o.data)
        todo, leaf, gone = dict.fromkeys(bm.verts), [], []
        names = [m.name for m in o.data.materials]
        while todo:
            piece = [todo.popitem()[0]]
            for v in piece:
                for e in v.link_edges:
                    w = e.other_vert(v)
                    if w in todo:
                        del todo[w]
                        piece.append(w)
            ps = [local @ v.co for v in piece]
            lo, hi = (Vector([f(p[i] for p in ps) for i in range(3)]) for f in (min, max))
            if lo.x > 2.94 and hi.x < 3.20 and lo.y > 0.05 and hi.y < 1.12 and lo.z > 6.6 and hi.z < 8.76:
                leaf += piece
            elif 2.8 < lo.x < 2.86 and -0.1 < lo.y < 0.02 and 1.15 < hi.y < 1.25 and hi.z > 8.75:
                gone += piece  # the frame was one closed block: oil_room makes one to walk through
            elif {names[f.material_index] for v in piece for f in v.link_faces} == {"Emissive_WindowInterior"} and lo.x > 2.8 and hi.x < 3.0:
                gone += piece  # the painted room behind the window: there is a real one now
        assert leaf, "the porch door was not found"
        keep = set(leaf)
        part = bm.copy()
        part.verts.ensure_lookup_table()
        bm.verts.index_update()
        wanted = {v.index for v in keep}
        bmesh.ops.delete(part, geom=[v for v in part.verts if v.index not in wanted], context="VERTS")
        part.transform(Matrix.Translation(-LEAF) @ local)
        me = bpy.data.meshes.new("Porch_Door")
        part.to_mesh(me)
        part.free()
        for m in o.data.materials:
            me.materials.append(m)
        finish_door(st, me, names)
        bmesh.ops.delete(bm, geom=leaf + gone, context="VERTS")
        bm.to_mesh(o.data)
        bm.free()
        door = bpy.data.objects.new("Porch_Door", me)
        door["made_by"] = "porch"
        door["solid"] = "hull"
        door["swings"] = True
        st.WORLD.objects.link(door)
        print(f"the porch door hangs on its own: {len(leaf)} corners; {len(gone)} of the painted room taken out")
    door.matrix_world = st.ENTRY @ Matrix.Translation(LEAF) @ st.spin(math.radians(OPEN))


# --- the well

def wall(st, s, stone):
    """The round wall, washed white over rough plaster, with deep windows."""
    windows = [(math.radians(t), z) for t, z in st.TOWER_WINDOWS]
    door = math.radians(148.5)
    half = math.asin(HALF / WELL)
    # A window is a third wider at the inside of the wall than at the sash.
    splay = math.asin(HALF * 1.32 / WELL)
    zs = [FLOOR + 0.62 * i for i in range(1, 36)]
    zs = [z for z in zs if z < 28.7] + [FLOOR, TOP - 0.025]  # up into the floor above: it runs straight past the windows, the deck runs round
    tall = st.HOLE[1]
    zs = st.cuts(zs, [(z - tall - 0.22, z + tall + 0.06) for _, z in windows] + [(FLOOR, FLOOR + TALL)])

    def column(k, z):
        quarter, i = divmod(k, 16)
        a = door - math.pi / 2 + quarter * math.pi / 2
        w = half if quarter == 1 and z <= FLOOR + TALL + 1e-6 else splay
        return a - w if i == 0 else a + w + (math.pi / 2 - 2 * w) * (i - 1) / 15

    def spot(k, z):
        a = column(k % 64, z)
        r = WELL - 0.016 * abs(st.rough(math.cos(a) * 2.6, math.sin(a) * 2.6, z * 1.3)) * (0 if k % 16 < 2 else 1)
        return at(r, a, z)

    # Darker towards the foot, where hands and boots and lamp smoke have been.
    def tone(k, z):
        return 0.80 + 0.20 * min(1, (z - FLOOR) / 1.4) + 0.06 * st.rough(k * 0.4, z * 0.9, 2.0)

    rows = [[s.vert(spot(k, z), tone(k, z)) for k in range(64)] for z in zs]
    for j, (a, b) in enumerate(zip(zs, zs[1:])):
        mid = (a + b) / 2
        for k in range(64):
            if k % 16 == 0:
                turn = door - math.pi / 2 + (k // 16) * math.pi / 2
                same = [z for t, z in windows if abs(math.remainder(t - turn, math.tau)) < 0.01]
                if any(z - tall - 0.22 < mid < z + tall + 0.06 for z in same) or (k == 16 and mid < FLOOR + TALL):
                    continue
            n = (k + 1) % 64
            s.face([rows[j][k], rows[j + 1][k], rows[j + 1][n], rows[j][n]], "Indoor_Limewash")
    # Through the thickness of the wall to each sash; the sill slopes down inwards.
    for t, z in windows:
        out, side = Vector((math.cos(t), math.sin(t), 0)), Vector((-math.sin(t), math.cos(t), 0))
        deep = st.girth(z) - 0.33
        wide = HALF * 1.32
        near = math.sqrt(WELL ** 2 - wide ** 2)
        inner = [out * near + side * u + Vector((0, 0, z + v)) for u, v in ((-wide, -tall - 0.22), (wide, -tall - 0.22), (wide, tall + 0.06), (-wide, tall + 0.06))]
        outer = [out * deep + side * u + Vector((0, 0, z + v)) for u, v in ((-HALF, -tall), (HALF, -tall), (HALF, tall), (-HALF, tall))]
        heart = out * (near + deep) / 2 + Vector((0, 0, z))
        for i in range(4):
            j = (i + 1) % 4
            for f, g in ((0, 0.5), (0.5, 1)):
                pts = [inner[i].lerp(outer[i], f), inner[j].lerp(outer[j], f), inner[j].lerp(outer[j], g), inner[i].lerp(outer[i], g)]
                s.quad(pts, "Indoor_Limewash", heart - sum(pts, Vector()) / 4)


def doorway(st, s, stone):
    """Two metres of wall to walk through, from the oil room to the foot of the stair."""
    out, side = Vector((math.cos(st.FACE), math.sin(st.FACE), 0)), Vector((-math.sin(st.FACE), math.cos(st.FACE), 0))
    near, foot = math.sqrt(WELL ** 2 - HALF ** 2) - 0.005, 3.99
    # The wall leans, and its stone foot stands out: the lining ends where each does.
    ends = lambda z: math.sqrt(st.girth(max(z, 7.09)) ** 2 - HALF ** 2) + 0.002
    far = foot
    place = lambda d, u, z: out * d + side * u + Vector((0, 0, z))
    for z0, z1 in ((0, 0.44), (0.44, 0.9), (0.9, 1.5), (1.5, TALL)):
        low, high = (ends(FLOOR + z0 + 0.001), ends(FLOOR + z1 - 0.001))
        fs = st.steps(0, 1, 0.2)
        for f, g in zip(fs, fs[1:]):
            d = lambda t, end: near + (end - near) * t
            for way in (-1, 1):
                s.quad([place(p, way * HALF, FLOOR + z) for p, z in ((d(f, low), z0), (d(g, low), z0), (d(g, high), z1), (d(f, high), z1))], "Indoor_Limewash", -side * way, 0.86 + 0.06 * z1)
            if z1 == TALL:
                s.quad([place(p, u, FLOOR + TALL) for p, u in ((d(f, high), -HALF), (d(g, high), -HALF), (d(g, high), HALF), (d(f, high), HALF))], "Indoor_Limewash", (0, 0, -1), 0.9)
    # Past the wall the foot is cut stone, and so are its cheeks, up to the coping.
    for way in (-1, 1):
        a = ends(FLOOR) - 0.01
        for z0, z1, b in ((0, 0.22, 3.985), (0.22, 0.43, 3.963)):
            s.quad([place(d, way * (HALF - 0.004), FLOOR + z) for d, z in ((a, z0), (b, z0), (b, z1), (a, z1))], "PBR_StoneSlates", -side * way, 0.8)
    # Worn flags, hollowed by feet.
    d = near
    while d < far - 0.05:
        long = min(st.dice.uniform(0.42, 0.62), far - d)
        stone.board((long - 0.012, 2 * HALF - 0.004, 0.16), place(d + long / 2, 0, FLOOR - 0.083 + st.dice.uniform(-0.004, 0.003)), st.spin(st.FACE), 0.010, "PBR_StoneSlates", 0.004)
        d += long


def ground_floor(st, stone):
    """A round of flags about a middle stone, laid like the slices of a cake."""
    stone.lathe([(WELL + 0.02, FLOOR - 0.20), (WELL + 0.02, FLOOR - 0.035), (0, FLOOR - 0.035)], 32, "Indoor_Slate")
    rings = [(0.0, 0.40, 1), (0.40, 0.92, 7), (0.92, 1.45, 11), (1.45, WELL + 0.03, 16)]
    for r0, r1, n in rings:
        shift = st.dice.uniform(0, 1)
        for k in range(n):
            lift = st.dice.uniform(-0.005, 0.004)
            a0, a1 = ((k + shift + e) * math.tau / n for e in (0, 1))
            gap0, gap1 = (0.004 / max(r, 0.05) if n > 1 else 0 for r in (r0, r1))
            arc = st.steps(0, 1, 1 / (12 if n == 1 else max(2, round(24 / n))))
            ring = [at(r1 - 0.004, a0 + gap1 + (a1 - a0 - 2 * gap1) * t, 0) for t in arc[: -1 if n == 1 else None]]
            if n > 1:
                ring += [at(r0 + 0.004, a0 + gap0 + (a1 - a0 - 2 * gap0) * t, 0) for t in reversed(arc)]
            stone.prism([(p.x, p.y) for p in ring], [lambda x, y, z=z: Vector((x, y, z)) for z in (FLOOR - 0.07, FLOOR + lift)], "PBR_StoneSlates")


# --- the stair

def stair(st, iron, rail):
    """Painted grey over and over, as iron in salt air is, or it would be gone:
    reference/lighthouse-inside/01.jpg. No two treads are worn alike."""
    up = rise()
    for i in range(STEPS - 1):
        a, z = START + i * TURN, FLOOR + (i + 1) * up
        a0, a1 = a - 0.012, a + TURN + 0.024  # each lies a little over the one below
        outer = WELL + 0.03 if z < 28.6 else 1.86
        # A plate with a rolled front edge, let into the wall.
        ring = [at(NEWEL, a0, 0), at(outer, a0, 0), at(outer, (a0 + a1) / 2, 0), at(outer, a1, 0), at(NEWEL, a1, 0)]
        iron.prism([(p.x, p.y) for p in ring], [lambda x, y, h=h: Vector((x, y, h)) for h in (z - 0.016, z)], "Indoor_IronPaint", st.dice.uniform(0.72, 1.06))
        iron.tube([at(NEWEL, a0, z - 0.012), at(outer, a0, z - 0.012)], 0.013, "Indoor_IronPaint", 5)
        # Under it a thin web, curved like a bracket, so the riser is not all air.
        iron.quad([at(NEWEL + 0.02, a1 - 0.03, z - 0.016), at(outer, a1 - 0.03, z - 0.016), at(outer, a1 - 0.03, z - 0.075), at(NEWEL + 0.02, a1 - 0.03, z - 0.045)], "Indoor_IronPaint", at(-1, a1 + math.pi / 2, 0))
        # A bar to every tread, up to the handrail.
        m = a + TURN / 2
        rail.tube([at(NEWEL + 0.025, m, z), at(NEWEL + 0.025, m, z + 0.90 + up / 2)], 0.0085, "Indoor_SeaPaintDark", 5)
    fine = 2
    helix = lambda r, off, i: at(r, START + i / fine * TURN, FLOOR + (i / fine + 0.5) * up + off)
    count = (STEPS - 1) * fine
    # The string the treads hang on, and the rail, worn bright.
    for i in range(0, count):
        p, q = helix(NEWEL, 0, i), helix(NEWEL, 0, i + 1)
        for r, look in ((NEWEL - 0.008, -1), (NEWEL + 0.006, 1)):
            a, b = p.xy.normalized() * r, q.xy.normalized() * r
            iron.quad([(*a, p.z - 0.15), (*b, q.z - 0.15), (*b, q.z + 0.10), (*a, p.z + 0.10)], "Indoor_IronPaint", (*(p.xy * look), 0))
    points = [helix(NEWEL + 0.025, 0.90 + up / 2, i) for i in range(count + 1)]
    rail.tube(points, 0.021, "Brass_Aged", 7)
    # It starts at a stout post with a ball on it.
    foot = at(NEWEL + 0.025, START - 0.03, 0)
    rail.lathe([(0.055, FLOOR), (0.055, FLOOR + 0.05), (0.032, FLOOR + 0.08), (0.028, FLOOR + 0.95), (0.042, FLOOR + 0.98), (0.030, FLOOR + 1.0), (0.052, FLOOR + 1.04), (0.052, FLOOR + 1.08), (0, FLOOR + 1.12)], 10, "Indoor_SeaPaintDark", foot[:2])
    rail.tube([Vector((foot.x, foot.y, FLOOR + 0.98)), points[0]], 0.018, "Brass_Aged", 6)


def lantern_floor(st, iron, rail):
    """Iron plates on ribs, with the hatch the stair comes up through."""
    a1 = end() + 0.02
    a0 = a1 - HATCH * TURN
    rest = math.tau - (a1 - a0)
    n = 22
    for k in range(n):
        p, q = a1 + rest * k / n + 0.0015, a1 + rest * (k + 1) / n - 0.0015
        iron.prism([tuple(at(r, a, 0).xy) for r, a in ((0.45, p), (1.97, p), (1.97, q), (0.45, q))],
                   [lambda x, y, z=z: Vector((x, y, z)) for z in (TOP - 0.03, TOP + st.dice.uniform(-0.0015, 0.0015))], "Indoor_IronPaint", st.dice.uniform(0.62, 0.92))
        if k % 3 == 0:
            iron.tube([at(0.48, p, TOP - 0.075), at(1.95, p, TOP - 0.075)], 0.030, "Indoor_IronPaint", 4)
    # A ring for the inner ends of the ribs.
    iron.tube([at(0.48, k * math.tau / 24, TOP - 0.07) for k in range(24)], 0.036, "Indoor_IronPaint", 5, closed=True)
    m = 10
    for k in range(m):
        p, q = a0 + (a1 - a0) * k / m, a0 + (a1 - a0) * (k + 1) / m
        iron.prism([tuple(at(r, a, 0).xy) for r, a in ((0.45, p), (NEWEL, p), (NEWEL, q), (0.45, q))], [lambda x, y, z=z: Vector((x, y, z)) for z in (TOP - 0.03, TOP)], "Indoor_IronPaint")
    # The ledge the hatch is cut back to.
    for k in range(m):
        p, q = a0 + (a1 - a0) * k / m, a0 + (a1 - a0) * (k + 1) / m
        iron.prism([tuple(at(r, a, 0).xy) for r, a in ((1.838, p), (1.975, p), (1.975, q), (1.838, q))], [lambda x, y, z=z: Vector((x, y, z)) for z in (TOP - 0.06, TOP + 0.004)], "Indoor_IronPaint")
    # A rail round the hole: along the well, and across the end nobody walks out of.
    r = NEWEL + 0.025
    line = [at(r, a0 + (a1 - a0) * k / 12, TOP + 0.95) for k in range(13)]
    rail.tube([at(1.86, a0, TOP + 0.95)] + line, 0.019, "Brass_Aged", 6)
    rail.tube([at(1.86, a0, TOP + 0.48)] + [p - Vector((0, 0, 0.47)) for p in line], 0.010, "Indoor_IronPaint", 5)
    for p in [at(1.86, a0, 0), at(1.45, a0, 0)] + [at(r, a0 + (a1 - a0) * k / 4, 0) for k in range(5)]:
        rail.tube([Vector((p.x, p.y, TOP)), Vector((p.x, p.y, TOP + 0.95))], 0.013, "Indoor_IronPaint", 6)


def weight(st, iron):
    """What turned the lamp before there was a motor: a weight on a wire, wound up
    by hand every few hours. It hangs down the open middle."""
    low = 17.4
    iron.tube([(0, 0, TOP - 0.03), (0, 0, low + 0.86)], 0.006, "Indoor_IronPaint", 5)
    iron.lathe([(0.0, low), (0.13, low), (0.145, low + 0.02), (0.145, low + 0.17), (0.138, low + 0.18), (0.145, low + 0.19), (0.145, low + 0.36), (0.138, low + 0.37), (0.145, low + 0.38),
                (0.145, low + 0.55), (0.13, low + 0.57), (0.03, low + 0.60), (0.022, low + 0.74), (0.036, low + 0.78), (0.03, low + 0.84), (0, low + 0.87)], 14, "Indoor_IronPaint")


# --- the lantern's own wall, from inside, and its door

@own_dice
def lantern_inside(st, iron, glass, corner):
    """`corner(k, r, z)` is station.py's: where the bars between the panes stand."""
    for k in range(16):
        if k == GALLERY:
            continue
        a, b = (corner(j, 1.885, 0) for j in (k, k + 1))
        look = -(a + b)
        for z0, z1 in ((TOP - 0.02, 29.55), (29.55, 30.085)):
            iron.quad([(a.x, a.y, z0), (b.x, b.y, z0), (b.x, b.y, z1), (a.x, a.y, z1)], "Indoor_BonePaint", look)
        iron.quad([(*(a * 1.0).xy, 30.068), (*(b * 1.0).xy, 30.068), (*(b * 1.03).xy, 30.068), (*(a * 1.03).xy, 30.068)], "Indoor_BonePaint", (0, 0, 1))
    # The door stands open against the next plate: iron below, a pane above.
    hinge, far = corner(GALLERY + 1, 1.96, 0), corner(GALLERY, 1.96, 0)
    wide = (far - hinge).length - 0.02
    shut = math.atan2(far.y - hinge.y, far.x - hinge.x)
    leaf = st.Shape()
    leaf.board((wide, 0.030, 1.02), (wide / 2, 0, TOP + 0.56), None, 0.004, "Iron_Forged", 0.0006)
    for x in (0.03, wide - 0.03):
        leaf.board((0.05, 0.034, 0.94), (x, 0, TOP + 1.52), None, 0.003, "Iron_Forged", 0.0006)
    leaf.board((wide, 0.034, 0.05), (wide / 2, 0, TOP + 1.985), None, 0.003, "Iron_Forged", 0.0006)
    leaf.tube([(wide - 0.07, -0.02, TOP + 0.98), (wide - 0.07, -0.06, TOP + 0.98), (wide - 0.17, -0.06, TOP + 0.98)], 0.010, "Brass_Aged", 6)
    leaf.done("Station_Gallery_Door", st.AT_TOWER @ Matrix.Translation(hinge) @ st.spin(shut + math.radians(158)), 25)
    # Posts that close the ends of the wall on either side of the way out.
    for j, way in ((GALLERY, -1), (GALLERY + 1, 1)):
        p = corner(j, 1.945, 0)
        turn = math.atan2(p.y, p.x)
        iron.board((0.17, 0.045, 1.10), p + Vector((-math.sin(turn), math.cos(turn), 0)) * 0.012 * way + Vector((0, 0, TOP + 0.54)), st.spin(turn), 0.004, "Iron_Forged", 0.0006)
    # What is left of the wall over the sill, to step over.
    a, b = (corner(j, 1.93, 0) for j in (GALLERY, GALLERY + 1))
    mid = (a + b) / 2
    iron.board((0.16, (b - a).length, 0.03), (mid.x, mid.y, TOP + 0.012), st.spin(math.atan2(mid.y, mid.x)), 0.006, "Iron_Forged", 0.0006)


# --- the oil room

def oil_room(st):
    """Where the lamp's oil was kept: washed walls, a board floor, a shelf of tins."""
    s, wood, things = st.Shape(True), st.Shape(), st.Shape()
    plate, pitch = 9.60, math.tan(math.radians(35))
    top = lambda y: plate + (2.05 - abs(y)) * pitch - 0.02
    door, window = (-0.04 + 0.13, 1.20 - 0.13, FLOOR, 8.74), (-1.56, -0.48, 7.50, 8.62)
    tone = lambda u, z: 0.84 + 0.16 * min(1, max(0, z - FLOOR) / 1.1)
    rows = st.steps(FLOOR, plate, 0.5)
    s.sheet(st.steps(-SIDE, SIDE, 0.45), rows, lambda y, z: (FRONT, y, z), "Indoor_Limewash", (-1, 0, 0), [door, window], tone)
    s.sheet(st.steps(-SIDE, SIDE, 0.32), [0, 0.5, 1], lambda y, f: (FRONT, y, plate + f * (top(y) - plate)), "Indoor_Limewash", (-1, 0, 0))
    for way in (-1, 1):
        s.sheet(st.steps(-0.95, FRONT, 0.45), rows, lambda x, z: (x, way * (SIDE - 0.010 * abs(st.rough(x * 1.7, z * 1.7, way))), z), "Indoor_Limewash", (0, -way, 0), (), tone)
    # From the frames to the inner face.
    for (y0, y1, z0, z1), under in ((door, False), (window, True)):
        loop = [((y0, z0), (y0, z1)), ((y0, z1), (y1, z1)), ((y1, z1), (y1, z0))] + ([((y1, z0), (y0, z0))] if under else [])
        for (a, b), (c, d) in loop:
            pts = [Vector((x, y, z)) for x, y, z in ((FRONT, a, b), (FRONT, c, d), (2.935, c, d), (2.935, a, b))]
            s.quad(pts, "Indoor_Limewash", Vector((2.88, (y0 + y1) / 2, (z0 + z1) / 2)) - sum(pts, Vector()) / 4, 0.9)
    # The porch door's frame: two posts, a head, and a sill worn low.
    for y in (0.035, 1.125):
        wood.board((0.215, 0.11, 2.20), (2.94, y, FLOOR + 1.10), None, 0.006)
    wood.board((0.215, 1.20, 0.10), (2.94, 0.58, FLOOR + 2.235), None, 0.006)
    wood.board((0.20, 0.98, 0.05), (2.94, 0.58, FLOOR + 0.006), None, 0.012)
    # Boards from the old ones to the foot of the tower.
    x = 1.72
    while x > BACK:
        w = min(st.dice.uniform(0.17, 0.24), x - BACK + 0.02)
        wood.board((w - 0.008, 2 * SIDE + 0.04, 0.05), (x - w / 2, 0, FLOOR - 0.026 + st.dice.uniform(-0.002, 0.002)), None, 0.004, "PBR_DockPlanks", 0.0015)
        x -= w
    # A bench along the far side with a shelf over it, tins and a can on them.
    wall_y = -SIDE + 0.02
    for z, deep in ((7.36, 0.46), (8.05, 0.24), (8.44, 0.24)):
        wood.board((1.75, deep, 0.035), (1.48, wall_y + deep / 2, z), None, 0.004)
        for x in (0.75, 2.2):
            if deep < 0.3:
                wood.board((0.04, deep - 0.03, 0.035), (x, wall_y + deep / 2, z - 0.035), None, 0.003)
                wood.board((0.04, 0.035, 0.22), (x, wall_y + 0.02, z - 0.12), None, 0.003)
    for x in (0.68, 2.28):
        for y in (wall_y + 0.05, wall_y + 0.41):
            wood.board((0.06, 0.06, 0.80), (x, y, 6.95), None, 0.004)
    dice = st.dice
    x = 0.74
    while x < 2.2:  # oil tins, some with their spouts, none quite straight
        r, h = dice.uniform(0.055, 0.085), dice.uniform(0.17, 0.27)
        y, z = wall_y + 0.12 + dice.uniform(-0.015, 0.02), 8.068
        metal = dice.choice(["Brass_Aged", "Indoor_IronPaint", "Copper_Patina"])
        neck = r * 0.32
        things.lathe([(0, z), (r, z), (r * 1.03, z + 0.008), (r, z + 0.016), (r, z + h * 0.70), (r * 1.025, z + h * 0.71), (r * 1.025, z + h * 0.725), (r * 0.985, z + h * 0.74)]
                     + [(neck + (r * 0.985 - neck) * math.cos(t), z + h * (0.74 + 0.17 * math.sin(t))) for t in (0.3, 0.6, 0.9, 1.2, 1.45)]
                     + [(neck, z + h * 0.93), (neck, z + h * 0.985), (neck * 1.22, z + h * 0.99), (neck * 1.25, z + h * 1.01), (neck * 1.1, z + h * 1.03), (0, z + h * 1.035)], 28, metal, (x, y))
        x += 2 * r + dice.uniform(0.03, 0.16)
    # The can that was carried up every night, with its long spout.
    c, z = (1.95, wall_y + 0.25), 7.378
    things.lathe([(0, z), (0.12, z), (0.125, z + 0.01), (0.12, z + 0.205), (0.124, z + 0.21), (0.124, z + 0.22), (0.118, z + 0.226)]
                 + [(0.046 + 0.072 * math.cos(t), z + 0.226 + 0.085 * math.sin(t)) for t in (0.25, 0.5, 0.75, 1.0, 1.25, 1.45)]
                 + [(0.045, z + 0.33), (0.045, z + 0.355), (0.052, z + 0.358), (0.052, z + 0.372), (0.04, z + 0.380), (0.012, z + 0.384), (0.012, z + 0.394), (0.017, z + 0.402), (0.010, z + 0.412), (0, z + 0.414)], 40, "Brass_Aged", c)
    bent = lambda ps: [tuple(0.5 * (2 * b[i] + (d[i] - a[i]) * t + (2 * a[i] - 5 * b[i] + 4 * d[i] - e[i]) * t * t + (3 * b[i] - a[i] - 3 * d[i] + e[i]) * t ** 3) for i in range(3))
                       for a, b, d, e in zip([ps[0]] + ps, ps, ps[1:], ps[2:] + [ps[-1]]) for t in (0, 0.2, 0.4, 0.6, 0.8)] + [ps[-1]]
    things.tube(bent([(c[0] - 0.11, c[1], z + 0.05), (c[0] - 0.21, c[1], z + 0.17), (c[0] - 0.27, c[1], z + 0.33), (c[0] - 0.32, c[1], z + 0.36)]), 0.012, "Brass_Aged", 12)
    things.tube(bent([(c[0] + 0.046, c[1], z + 0.33), (c[0] + 0.13, c[1], z + 0.35), (c[0] + 0.18, c[1], z + 0.24), (c[0] + 0.12, c[1], z + 0.08)]), 0.009, "Brass_Aged", 10)
    # Pegs by the way through, and a coil of line on one.
    wood.board((0.022, 0.95, 0.11), (FRONT - 0.012, 1.52, 8.36), None, 0.004)
    for y in (1.18, 1.52, 1.86):
        wood.tube([(FRONT - 0.02, y, 8.35), (FRONT - 0.12, y, 8.385)], 0.012, "PBR_DarkTimber", 6)
    for k in range(5):
        r = 0.17 + 0.012 * k
        things.tube([(FRONT - 0.045 - 0.014 * k + 0.01 * math.sin(3 * a), 1.52 + r * 0.72 * math.sin(a), 8.17 + r * math.cos(a) - 0.05 * k * 0.3) for a in (j * math.tau / 20 for j in range(20))], 0.0085, "Rope_Net", 5, closed=True)
    # Kerb stones on the strip of deck that runs back along the wall outside.
    kerb, x = st.Shape(), 1.60
    while x < 2.90:
        long = min(dice.uniform(0.34, 0.52), 2.94 - x)
        kerb.board((long - 0.012, 0.235, 0.12), (x + long / 2, 2.175 + dice.uniform(-0.008, 0.008), FLOOR + 0.012 + dice.uniform(-0.006, 0.006)), st.spin(dice.uniform(-0.02, 0.02)), 0.014, "PBR_StoneSlates", 0.006)
        x += long
    kerb.done("Station_Porch_Kerb", st.ENTRY)
    s.done("Station_Oil_Walls", st.ENTRY)
    wood.done("Station_Oil_Boards", st.ENTRY)
    things.done("Station_Oil_Things", st.ENTRY, solid="none")


def lamps(st):
    """The last two lamps an area may have: 24, and the great one counts (`MAX_LAMPS` in air.rs)."""
    old = bpy.data.objects["Door_WallLantern"]
    size = old.matrix_world.to_scale().x
    iron = st.Shape()

    def hang(name, spot, out, watts):
        """`spot` is on the wall; `out` the way off it."""
        out = Vector(out).normalized()
        flame = Vector(spot) + out * 0.24
        d = bpy.data.lights.new(name, "POINT")
        d.color, d.energy, d.shadow_soft_size = (1.0, 0.68, 0.30), watts, 0.06
        things = bpy.data.collections.get("Things") or st.WORLD
        st.put(name, d, Matrix.Translation(flame), things, kind="light", flicker=1.0)
        hook = flame + Vector((0, 0, 0.196 * size))
        st.put("Tower_" + name.split("_")[1].title() + "_Lantern", old.data, Matrix.Translation(hook) @ st.spin(0.3) @ Matrix.Scale(size, 4), solid="none", hang=True)
        wall = Vector(spot)
        iron.tube([Vector((wall.x, wall.y, hook.z - 0.09)), Vector((*(wall + out * 0.10).xy, hook.z + 0.03)), Vector((*(wall + out * 0.20).xy, hook.z + 0.045)), Vector((*(wall + out * 0.243).xy, hook.z + 0.004))], 0.009, "Iron_Forged", 6)

    p = lambda x, y, z: st.ENTRY @ Vector((x, y, z))
    hang("tower_oil", p(1.5, SIDE, 8.55), p(0, -1, 0) - p(0, 0, 0), 55)
    middle = Vector((*st.TOWER, 0))
    # On the wall over the stair, half way up, clear of whoever climbs past and of the windows.
    a = START + 42 * TURN
    hang("tower_stair", middle + at(WELL - 0.02, a, FLOOR + 42 * rise() + 2.45), -at(1, a, 0), 95)
    iron.done("Station_Tower_Brackets", Matrix(), solid="none")


@own_dice
def build(st):
    old_door(st)
    # The gallery page that E used to open here: the door itself opens now.
    for o in [o for o in bpy.data.objects if o.get("kind") == "interact" and o.get("id", o.name) == "lighthouse_door"]:
        bpy.data.objects.remove(o)
    s, stone, iron, rail, line = st.Shape(True), st.Shape(), st.Shape(True), st.Shape(), st.Shape()
    wall(st, s, stone)
    doorway(st, s, stone)
    ground_floor(st, stone)
    stair(st, iron, rail)
    lantern_floor(st, iron, rail)
    weight(st, line)
    s.done("Station_Well", st.AT_TOWER, 40)
    stone.done("Station_Well_Floor", st.AT_TOWER)
    iron.done("Station_Stair", st.AT_TOWER, 30)
    rail.done("Station_Stair_Rail", st.AT_TOWER, 40)
    line.done("Station_Lamp_Weight", st.AT_TOWER, solid="none")
    oil_room(st)
    lamps(st)
