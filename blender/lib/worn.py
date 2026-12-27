"""Things of wood that have been used: barrels, fish crates and the boards of a
dock. After reference/dock/02: uneven gaps, wavy edges, square nails, no two alike."""

import math
import random

import bmesh
import bpy
from mathutils import Matrix, Vector, noise

from mindtide import each, finish, material


def barrel(name, seed, wood, iron, height=0.82, belly=0.29, ends=0.225):
    """Staves of every width, a little in or out; hoops that slipped and sit askew."""
    r = random.Random(seed)
    bm = bmesh.new()
    levels = 9
    belly, ends = belly * r.uniform(0.97, 1.03), ends * r.uniform(0.97, 1.04)
    squash, lean = r.uniform(0.0, 0.025), r.uniform(0, math.tau)
    radius = lambda t: ends + (belly - ends) * math.sin(math.pi * min(max(t, 0), 1)) ** 0.8
    round_ = lambda a: 1 + squash * math.cos(2 * (a - lean))

    shares = [r.uniform(0.65, 1.4) for _ in range(r.randint(13, 17))]
    a, whole = r.uniform(0, 1), sum(shares)
    # A cooper cuts the rim level. Wear takes a chip out of one stave or two, no more.
    chance = random.Random(seed * 31)
    short = {n: chance.uniform(0.014, 0.034) for n in chance.sample(range(len(shares)), chance.randint(1, 2))}
    for n, share in enumerate(shares):
        b = a + math.tau * share / whole
        gap = r.uniform(0.0015, 0.0045)  # wider, and the sky shows between two staves
        angles = (a + gap, (a + b) / 2, b - gap)
        # None stands out as far as the hoops, 0.0065, or it cuts them in two.
        out, twist = (min(max(r.gauss(0, w), -2 * w), 0.0018) for w in (0.0028, 0.0022))
        long = [r.uniform(-0.007, 0.004), r.uniform(-0.001, 0.004) - short.get(n, 0.0)]
        rows = []
        for i in range(levels):
            t = i / (levels - 1)
            z = t * height + (long[0] * (1 - t) ** 4 + long[1] * t ** 4)
            rows.append([bm.verts.new((*(Vector((math.cos(q), math.sin(q))) * (radius(t) + out + twist * (k - 1) - 0.004 * abs(k - 1)) * round_(q)),
                                       z + (r.uniform(-0.004, 0.004) if i == 0 else r.uniform(-0.0015, 0.0015) if i == levels - 1 else 0))) for k, q in enumerate(angles)])
        for p, q in zip(rows, rows[1:]):
            for k in range(2):
                bm.faces.new((p[k], p[k + 1], q[k + 1], q[k]))
        for row, way in ((rows[-1], -1), (rows[0], 1)):
            inner = (ends - 0.022) / 1.0
            lip = [bm.verts.new((inner * round_(q) * math.cos(q), inner * round_(q) * math.sin(q), v.co.z)) for q, v in zip(angles, row)]
            low = [bm.verts.new(v.co + Vector((0, 0, way * 0.045))) for v in lip]
            for k in range(2):
                bm.faces.new((row[k], row[k + 1], lip[k + 1], lip[k]))
                bm.faces.new((lip[k], lip[k + 1], low[k + 1], low[k]))
        a = b
    # Heads of four or five boards, one of them sunk a little.
    for z in (height - 0.036, 0.036):
        turn, cuts = Matrix.Rotation(r.uniform(0, math.pi), 3, "Z"), [-1.0]
        while cuts[-1] < 0.8:
            cuts.append(cuts[-1] + r.uniform(0.32, 0.55))
        cuts[-1] = 1.0
        R = ends * 0.965
        for lo, hi in zip(cuts, cuts[1:]):
            lo, hi, drop = lo * R + 0.0015, hi * R - 0.0015, r.gauss(0, 0.002)
            ring = [Vector((s * math.sqrt(max(R * R - y * y, 0)), y, z + drop)) for s, ys in ((1, (0, 0.25, 0.5, 0.75, 1)), (-1, (1, 0.75, 0.5, 0.25, 0))) for y in [lo + (hi - lo) * f for f in ys]]
            verts = []
            for p in ring:
                if not verts or (p - verts[-1]).length > 1e-4 and (p - verts[0]).length > 1e-4:
                    verts.append(p)
            bm.faces.new([bm.verts.new(turn @ p) for p in verts])
    for t in (0.065, 0.24, 0.76, 0.935):
        t += r.gauss(0, 0.012)
        tilt, way = r.gauss(0, 0.010), r.uniform(0, math.tau)
        half = r.uniform(0.014, 0.020)
        rings = []
        for dz, lift in ((-half, -0.002), (-half, 0.0065), (half, 0.0065), (half, -0.002)):
            ring = []
            for k in range(36):
                q = math.tau * k / 36
                at = t + (tilt * math.cos(q - way) * belly + dz) / height
                ring.append(bm.verts.new((*(Vector((math.cos(q), math.sin(q))) * (radius(at) + lift + 0.0012 * math.sin(q * 5 + way)) * round_(q)), at * height)))
            rings.append(ring)
        for p, q in zip(rings, rings[1:]):
            for k in range(36):
                bm.faces.new((p[k], p[(k + 1) % 36], q[(k + 1) % 36], q[k])).material_index = 1
        # Where the ends of the hoop lie over each other, and the rivet through them.
        q = way + 1.3
        nail(bm, Vector((math.cos(q), math.sin(q), 0)) * (radius(t) + 0.0065) * round_(q) + Vector((0, 0, t * height + tilt * math.cos(q - way) * belly)), Vector((math.cos(q), math.sin(q), 0)), 0.007, 1, r)
    return finish(name, bm, [wood, iron], 35)


def nail(bm, at, out, size, mat, r):
    """The head of a forged nail, hammered in not quite straight."""
    out = (out + Vector((r.gauss(0, 0.12), r.gauss(0, 0.12), r.gauss(0, 0.12)))).normalized()
    u = out.orthogonal().normalized()
    u = Matrix.Rotation(r.uniform(0, math.tau), 3, out) @ u
    v = out.cross(u)
    size *= r.uniform(0.8, 1.2)
    # Six corners, beaten by hand: four look like a dark lozenge from above.
    round_ = [Vector((math.cos(k * math.tau / 6), math.sin(k * math.tau / 6))) * r.uniform(0.9, 1.15) for k in range(6)]
    foot = [bm.verts.new(at + (u * c.x + v * c.y) * size - out * 0.003) for c in round_]
    head = [bm.verts.new(at + (u * c.x + v * c.y) * size * 0.6 + out * size * 0.45) for c in round_]
    for k in range(6):
        n = (k + 1) % 6
        bm.faces.new((foot[k], foot[n], head[n], head[k])).material_index = mat
    bm.faces.new(head).material_index = mat


def slat(bm, long, wide, thick, at, turn, r, mat=0, broken=False):
    """A thin board, its long edges wavy, its ends sawn by eye or snapped off."""
    n = max(3, round(long / 0.09))
    seed = r.uniform(0, 99)
    stop = long * (r.uniform(0.35, 0.7) if broken else 1.0)
    warp, bow = r.gauss(0, 0.004), r.gauss(0, 0.004)
    m = Matrix.Translation(at) @ turn
    rings = []
    for i in range(n + 1):
        x = stop * i / n
        u = x / long * 2 - 1
        ring = []
        for y, z in ((-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)):
            edge = 1 + 0.10 * noise.noise(Vector((x * 7, y * 5, seed)))
            jag = 0.0
            if i == n and broken:
                jag = r.uniform(-0.012, 0.012)
            elif i in (0, n):
                jag = r.uniform(-0.004, 0.004)
            ring.append(bm.verts.new(m @ Vector((x - long / 2 + jag, y * wide * edge, z * thick * r.uniform(0.85, 1.1) + bow * (1 - u * u) + warp * u * y * 2))))
        rings.append(ring)
    for p, q in zip(rings, rings[1:]):
        for k in range(4):
            bm.faces.new((p[k], p[(k + 1) % 4], q[(k + 1) % 4], q[k])).material_index = mat
    for ring in (rings[0], rings[-1]):
        bm.faces.new(ring).material_index = mat
    if broken:
        # Wood tears along its grain: splinters of every length, never a clean cut.
        low, high = -0.5, -0.5
        while high < 0.5:
            low, high = high, min(high + r.uniform(0.12, 0.34), 0.5)
            far = r.uniform(0.008, 0.030) if r.random() < 0.6 else r.uniform(0.035, 0.075)
            z = r.uniform(-0.3, 0.3)
            root = [m @ Vector((stop - long / 2 - 0.014, y * wide * 0.98, q * thick * 0.96 + bow)) for y, q in ((low, -0.5), (high, -0.5), (high, 0.5), (low, 0.5))]
            root, tip = [bm.verts.new(p) for p in root], bm.verts.new(m @ Vector((stop - long / 2 + far, (low + high) / 2 * wide, z * thick + bow)))
            for k in range(4):
                bm.faces.new((root[k], root[(k + 1) % 4], tip)).material_index = mat


def crate(name, seed, size, wood, timber, iron):
    """A fish crate that has been thrown about: slats of odd widths, one snapped, one gone."""
    r = random.Random(seed * 17 + 3)
    bm = bmesh.new()
    x, y, z = size
    t = 0.014
    sides = [(side, i) for side in (-1, 1) for i in range(3)]
    snapped, gone = r.choice(sides), r.choice(sides)
    for side in (-1, 1):
        for along in (True, False):
            heights = [r.uniform(0.8, 1.2) for _ in range(3)]
            low, total = 0.0, sum(heights)
            for i, h in enumerate(heights):
                h = z * h / total
                middle, wide = low + h / 2, h - r.uniform(0.010, 0.030)
                low += h
                if along:
                    if (side, i) == gone and gone != snapped and i:
                        continue
                    turn = Matrix.Rotation(r.gauss(0, 0.014), 4, "Y") @ Matrix.Rotation(math.pi / 2, 4, "X")
                    if r.random() < 0.5:
                        turn = Matrix.Rotation(math.pi, 4, "Z") @ turn
                    slat(bm, x + r.uniform(-0.015, 0.02), wide, t, Vector((0, side * (y - t) / 2, middle)), turn, r, 0, (side, i) == snapped)
                    for e in (-1, 1):
                        nail(bm, Vector((e * (x / 2 - 0.055) + r.gauss(0, 0.004), side * y / 2, middle + r.gauss(0, 0.012))), Vector((0, side, 0)), 0.0045, 2, r)
                else:
                    turn = Matrix.Rotation(math.pi / 2, 4, "Z") @ Matrix.Rotation(r.gauss(0, 0.014), 4, "Y") @ Matrix.Rotation(math.pi / 2, 4, "X")
                    slat(bm, y - 2 * t - 0.003, wide, t, Vector((side * (x / 2 - t / 2 - 0.022), 0, middle)), turn, r)
        for e in (-1, 1):
            up = Matrix.Rotation(-math.pi / 2 + r.gauss(0, 0.015), 4, "Y")
            slat(bm, z + r.uniform(-0.02, 0.012), 0.030, 0.028, Vector((side * (x / 2 - 0.055), e * (y / 2 - t - 0.016), z / 2 + 0.004)), up, r, 1)
    across, step = -y / 2 + t, (y - 2 * t) / 4
    for i in range(4):
        slat(bm, x - 0.08, step - r.uniform(0.006, 0.022), t, Vector((0, across + step * (i + 0.5), 0.022)), Matrix.Rotation(r.gauss(0, 0.012), 4, "Z"), r)
    return finish(name, bm, [wood, timber, iron], 30)


def wear_deck(o, seed=7):
    """Deck boards as in reference/dock/02. Works on the boards the dock came with,
    once: each gets its own length, width, lie, a wavy edge, and its nails."""
    if o.get("deck_worn"):
        return 0
    r = random.Random(seed)
    me = o.data
    iron = next((i for i, m in enumerate(me.materials) if m and m.name.startswith("Iron_Forged")), None)
    if iron is None:  # the nails
        iron = len(me.materials)
        me.materials.append(material("Iron_Forged", (0.02, 0.02, 0.022), 0.6, 0.8))
    plank = {i for i, m in enumerate(me.materials) if m and m.name.startswith("PBR_DockPlanks")}
    bm = bmesh.new()
    bm.from_mesh(me)
    bm.transform(o.matrix_world)
    left, boards = dict.fromkeys(f for f in bm.faces if f.material_index in plank), []
    found = 0
    while left:
        part = [left.popitem()[0]]
        for f in part:
            for g in each(g for e in f.edges for g in e.link_faces if g in left):
                del left[g]
                part.append(g)
        found += 1
        verts = each(v for f in part for v in f.verts)
        lo = Vector([min(v.co[i] for v in verts) for i in range(3)])
        hi = Vector([max(v.co[i] for v in verts) for i in range(3)])
        d = hi - lo
        flat = max(d.x, d.y) > 1.0 and 0.08 < min(d.x, d.y) < 0.45 and d.z < 0.13
        if flat:
            boards.append((part, lo, hi))
    if not boards:
        bm.free()
        return 0
    deck = sorted(b[2].z for b in boards)[len(boards) // 2]
    worn = 0
    for part, lo, hi in boards:
        if abs(hi.z - deck) > 0.14:
            continue  # a beam underneath
        long = 0 if hi.x - lo.x > hi.y - lo.y else 1
        wide = 1 - long
        span = hi[long] - lo[long]
        geom = each([*part, *(e for f in part for e in f.edges), *(v for f in part for v in f.verts)])
        n = max(3, round(span / 0.30))
        for i in range(1, n):
            at, way = Vector((0, 0, 0)), Vector((0, 0, 0))
            at[long], way[long] = lo[long] + span * i / n, 1
            cut = bmesh.ops.bisect_plane(bm, geom=[g for g in geom if g.is_valid], plane_co=at, plane_no=way)
            geom = each([*(g for g in geom if g.is_valid), *cut["geom"], *cut["geom_cut"]])
        middle, own = (lo + hi) / 2, r.uniform(0, 99)
        yaw, roll, lift = r.gauss(0, 0.0045), r.gauss(0, 0.018), r.gauss(0, 0.0025)
        narrow, ends = r.uniform(0.90, 1.0), (r.gauss(0, 0.022), r.gauss(0, 0.022))
        cup = r.uniform(-0.004, 0.002)
        for v in [g for g in geom if isinstance(g, bmesh.types.BMVert) and g.is_valid]:
            a, b = v.co[long] - middle[long], v.co[wide] - middle[wide]
            t, s = 2 * a / span, 2 * b / (hi[wide] - lo[wide])
            if abs(t) > 0.97:
                v.co[long] += ends[t > 0] + 0.006 * noise.noise(Vector((b * 30, own, 1)))
            edge = narrow * (1 - 0.055 * (0.5 + 0.5 * noise.noise(Vector((a * 3.5, own + (s > 0) * 9, 0)))) * abs(s))
            v.co[wide] = middle[wide] + b * edge + yaw * a
            v.co.z += lift + roll * b + cup * (1 - s * s) + 0.0035 * noise.noise(Vector((a * 2.0, b * 6, own))) * min(1, 3 * (1 - abs(t)) + 0.3)
        # Two nails over the beam near each end, hardly ever in line.
        for e in (-1, 1):
            for k in (-1, 1):
                if r.random() < 0.06:
                    continue  # rusted away
                at = Vector((0, 0, hi.z + lift + 0.001))
                at[long] = middle[long] + e * (span / 2 - min(0.16, span * 0.1)) + r.gauss(0, 0.014)
                at[wide] = middle[wide] + k * (hi[wide] - lo[wide]) * r.uniform(0.17, 0.30) + yaw * (at[long] - middle[long])
                at.z += roll * (at[wide] - middle[wide])
                nail(bm, at, Vector((0, 0, 1)), 0.0062, iron, r)
        worn += 1
    if worn < found:
        raise ValueError(f"{found - worn} of the {found} boards of {o.name} would stay as they were")
    bm.transform(o.matrix_world.inverted())
    bm.normal_update()
    bm.to_mesh(me)
    bm.free()
    o["deck_worn"] = 1
    return worn
