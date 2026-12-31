"""Three sketches for a second ship, sister to the Petrel but moved quite differently: strider, skimmer, drifter. Simple shapes to choose from, not models.

    python blender/ship2.py strider|skimmer|drifter|all front|side|above|angle|low|row [quick]      # one picture in assets_src/models/ship2/pictures

Metres, bow to +y, x to the right, z up, the ground at 0. Tools and measures of the hull are the Petrel's own (blender/petrel.py)."""
import ast, math, pathlib, sys
import bpy
import numpy as np
from mathutils import Matrix, Vector

HERE = pathlib.Path(__file__).resolve().parent; sys.path[:0] = [str(HERE / "clothes"), str(HERE / "oilskins")]
import fit, kit
kit.fresh(); mats, INWARD, BITS, rng = {}, [], {}, np.random.default_rng(5)
source = (HERE / "petrel.py").read_text()
for part in ast.parse(source).body:                         # her tools, without building her
    if getattr(part, "name", "") in ("Part", "through", "lines", "side", "bottom", "outward", "section", "wing"): exec(compile(ast.Module([part], []), "petrel.py", "exec"))
SOFT, RIM, KNOTS = .78, math.radians(58), None


def paint(name, rgb, rough=.5, metal=0., glow=0., alpha=1.):
    m = bpy.data.materials.new(name); m.use_nodes = True; b = next(n for n in m.node_tree.nodes if n.type == "BSDF_PRINCIPLED"); b.inputs["Base Color"].default_value = (*rgb, 1); b.inputs["Roughness"].default_value = rough; b.inputs["Metallic"].default_value = metal; b.inputs["Alpha"].default_value = alpha
    if glow: b.inputs["Emission Color"].default_value = (*rgb, 1); b.inputs["Emission Strength"].default_value = glow
    mats[name] = m


for a in (("cream", (.60, .565, .49), .55), ("navy", (.030, .062, .125), .45), ("brass", (.50, .32, .12), .36, .9), ("iron", (.055, .056, .06), .55, .7), ("glass", (.55, .66, .68), .05, 0, 0, .13), ("lamp", (1., .72, .38), .3, 0, 4.), ("flame", (.16, .38, 1.), .3, 0, 5.)): paint(*a)
flat = lambda i, j: (i * .1, j * .1); DEG = math.radians
Petrel_Cream = "cream"


class Boat:
    """A hull through rows of (y, half width, crown, chine, keel), as the Petrel's."""
    def __init__(s, rows): s.k = np.array(rows, float); s.a, s.b = s.k[0, 0], s.k[-1, 0]
    def on(s):
        global KNOTS
        KNOTS = s.k; return s
    def skin(s, part, hole=None, stripe=16, seams=.5, top=90):
        s.on(); ys = np.unique(np.round(np.r_[np.linspace(s.a, s.b, 60), list(hole or [])], 4)); ups = [DEG(a) for a in sorted({0, 5, 10, stripe, 24, 32, 40, 49, 58, 66, 74, 82, 90}) if a <= top]; rim = ups.index(RIM) if hole else 99; cut = ups.index(DEG(stripe))
        for sx in (1, -1):
            f = lambda p: Vector((p.x * sx, p.y, p.z))
            part.grid([[f(bottom(y, t)) for t in np.linspace(0, 1, 8)] for y in ys], flat, "navy", flip=sx < 0)
            part.grid([[f(side(y, a)) for a in ups] for y in ys], flat, lambda i, j: "navy" if j < cut else "cream", flip=sx < 0, skip=(lambda i, j: j >= rim and ys[i] >= hole[0] - 1e-3 and ys[i + 1] <= hole[1] + 1e-3) if hole else None)
            for a, r in ((0, .020), (stripe, .014)): part.tube([f(side(y, DEG(a)) + outward(y, max(DEG(a), .03)) * .004) for y in np.linspace(s.a + .05, s.b - .05, 40)], r, "brass", 6)
            for y in np.arange(s.a + seams * .7, s.b - .15, seams):                                        # where one plate laps the next
                top_ = RIM if hole and hole[0] < y < hole[1] else DEG(top); part.tube([f(side(y, a)) for a in np.linspace(DEG(stripe + 2), top_, 14)], .0065, "cream", 5)
        for y, n in ((s.a, -1), (s.b, 1)):
            p = [bottom(y, t) for t in np.linspace(0, 1, 5)] + [side(y, a) for a in ups[1:]]; part.poly(p + [Vector((-q.x, q.y, q.z)) for q in p[-2:0:-1]], "cream", normal=(0, n, 0))
    def port(s, part, y, a, r=.13):
        s.on()
        for sx in (1, -1): q, n = side(y, DEG(a)), outward(y, DEG(a)); q, n = Vector((q.x * sx, q.y, q.z)), Vector((n.x * sx, n.y, n.z)); part.disc(q + n * .012, n, r, "lamp"); part.ring(q + n * .012, n, r, .022, "brass")
    def inside(s, part, hole, floor):
        s.on(); ys = np.linspace(*hole, 12)
        for sx in (1, -1): part.grid([[Vector((q.x * sx, q.y, max(q.z, floor))) for q in (side(y, a, .045) for a in np.linspace(0, RIM, 7))] for y in ys], flat, "iron", flip=sx > 0)
        def reach(y): w, _, c, k = lines(y); return w * min(1, max(0, (floor - k) / (c - k))) ** .74 - .05        # where the floor meets the bottom
        part.grid([[Vector((x * reach(y), y, floor)) for x in (-1, 1)] for y in ys], flat, "iron", flip=True)
        for y, n in ((hole[0], 1), (hole[1], -1)): p = [side(y, a, .04) for a in np.linspace(0, math.pi / 2, 9)]; part.poly([Vector((q.x, y, q.z)) for q in p] + [Vector((-q.x, y, q.z)) for q in p[::-1]] , "iron", normal=(0, n, 0))
        for sx in (1, -1): part.tube([Vector((side(y, RIM).x * sx, y, side(y, RIM).z)) for y in ys], .024, "brass", 6)
    def cage(s, part, hole, high, hoops=5):
        s.on(); a, b = hole; lift = lambda y: high * max(0, math.sin(math.pi * ((y - a) / (b - a)) ** .8)) ** .55 + .02
        def dome(y, w): r = side(y, RIM); c = math.cos(w); return Vector((math.copysign(abs(c) ** .85, c) * r.x, y, r.z + lift(y) * math.sin(w) ** .8 if math.sin(w) > 0 else r.z))
        ys = np.linspace(a, b, 26); part.grid([[dome(y, w) for w in np.linspace(0, math.pi, 25)] for y in ys], flat, "glass", flip=True)
        for y in np.linspace(a, b, hoops + 2)[1:-1]: part.tube([dome(y, w) for w in np.linspace(0, math.pi, 25)], .017, "cream", 6)
        for w in (50, 90, 130): part.tube([dome(y, DEG(w)) for y in ys], .014, "cream", 6)


def jet(part, at, r, long, way=(0, -1, 0), burn=.8):
    """An engine like hers: navy lip, cream barrel, brass rings, blue fire behind."""
    q = Part("jet"); L = long
    q.lathe([(L * .5, r * .78), (L * .53, r * .92), (L * .46, r), (L * .05, r * 1.02)], "navy", flip=True); q.lathe([(L * .05, r * 1.02), (-L * .3, r * .92), (-L * .42, r * .78)], "cream", flip=True); q.lathe([(-L * .42, r * .78), (-L * .56, r * .6)], "iron", flip=True); q.lathe([(L * .34, r * .3), (L * .47, r * .2), (L * .54, 0)], "brass"); q.disc((0, L * .33, 0), (0, 1, 0), r * .8, "iron"); q.disc((0, -L * .53, 0), (0, -1, 0), r * .56, "flame")
    for k in range(9): a = k * math.tau / 9; q.poly([(math.cos(a) * r * .2, L * .4, math.sin(a) * r * .2), (math.cos(a) * r * .78, L * .4, math.sin(a) * r * .78), (math.cos(a + .32) * r * .78, L * .36, math.sin(a + .32) * r * .78), (math.cos(a + .32) * r * .2, L * .36, math.sin(a + .32) * r * .2)], "iron", normal=(0, 1, 0))
    for y in (.44, .05, -.41): q.ring((0, L * y, 0), (0, 1, 0), r * (1.0 if y > 0 else .80), .014, "brass")
    if burn: q.lathe([(-L * .53, r * .50), (-L * .53 - burn * .35, r * .36), (-L * .53 - burn, .004)], "flame", 20, flip=True)
    t = Vector((0, -1, 0)).rotation_difference(Vector(way)).to_matrix(); n = len(part.v); part.v += [tuple(Vector(at) + t @ Vector(v)) for v in q.v]; part.f += [[n + i for i in f] for f in q.f]; part.uv += q.uv; part.m += q.m; part.smooth += q.smooth


def person(pose, hip, turn=0.):
    """The sailor's dummy at 1.72 m; `hip` is where the middle between the hip joints goes, or None: on the ground at (x, y)."""
    old = set(bpy.data.objects); arm, d = fit.dummy("sailor"); fit.pose(arm, pose); P, _, T = fit.bent(d); high = fit.still(d)[0][:, 2].max(); mid = (arm.matrix_world @ arm.pose.bones["thigh_r"].head + arm.matrix_world @ arm.pose.bones["thigh_l"].head) / 2; k = 1.72 / high
    P = (P - np.array(mid)) * k; me = bpy.data.meshes.new("person"); me.from_pydata(P.tolist(), [], T.tolist()); me.shade_smooth()
    for o in [o for o in bpy.data.objects if o not in old]: bpy.data.objects.remove(o)
    me.materials.append(mats["skin"]); o = kit.put("person", me); hip = Vector(hip) if len(hip) == 3 else Vector((*hip, -P[:, 2].min())); o.matrix_world = Matrix.Translation(hip) @ Matrix.Rotation(turn, 4, "Z"); return o


paint("skin", (.20, .21, .22), .8)
fit.POSES["ride"] = {"spine_1": [("x", -22)], "spine_2": [("x", -8)], "head": [("x", 22)], "thigh_r": [("x", 62), ("y", -20)], "thigh_l": [("x", 62), ("y", 20)], "shin_r": [("x", -92)], "shin_l": [("x", -92)], "upper_r": [("y", 34), ("x", 62)], "upper_l": [("y", -34), ("x", 62)], "fore_r": [("x", 14)], "fore_l": [("x", 14)]}
fit.POSES["steer"] = {"upper_r": [("y", 34), ("x", 48)], "upper_l": [("y", -34), ("x", 48)], "fore_r": [("x", 34)], "fore_l": [("x", 34)]}


def ladder(part, top, foot, half=.18, wide=(0, 1, 0)):
    top, foot, w = Vector(top), Vector(foot), Vector(wide) * half
    for s in (1, -1): part.tube([top + w * s, foot + w * s], .018, "iron", 7)
    for t in np.linspace(.06, .97, max(2, int((top - foot).length / .27))): p = top.lerp(foot, t); part.tube([p - w, p + w], .015, "brass", 7)


def strider(low=False):
    down = 2.02 if low else 0; b = Boat([(y, w, c - down, h - down, k - down) for y, w, c, h, k in ((-2.0, .34, 4.02, 3.60, 3.38), (-1.6, .74, 4.24, 3.34, 2.96), (-.7, 1.08, 4.36, 3.16, 2.68), (.4, 1.12, 4.24, 3.14, 2.62), (1.3, .96, 4.04, 3.18, 2.70), (2.0, .60, 3.84, 3.32, 2.98), (2.38, .24, 3.70, 3.44, 3.28), (2.46, .08, 3.63, 3.50, 3.46))]); hole = (-.55, 1.72); z = 3.0 - down
    p = Part("strider"); b.skin(p, hole, seams=.45); b.inside(p, hole, z); b.cage(p, hole, .62); b.port(p, -.95, 36, .14); b.port(p, -1.40, 36, .11)
    p.lathe([(2.30, .19), (2.50, .18), (2.56, .15)], "brass", at=(0, 0, 3.56 - down)); p.disc((0, 2.55, 3.56 - down), (0, 1, 0), .145, "lamp")
    for m, s in (((0, .02, z + .26), (.50, .50, .30)), ((0, -.30, z + .72), (.50, .12, .75))): p.slab(m, s, "navy", .05)
    p.slab((0, 1.25, z + .72), (1.2, .16, .30), "navy", .04); p.tube([(0, .62, z), (0, .70, z + .55)], .02, "iron")
    for x in (-.35, 0, .35): p.disc((x, 1.165, z + .75), (0, -1, 0), .09, "lamp"); p.ring((x, 1.165, z + .75), (0, -1, 0), .09, .01, "brass")
    for s in (1, -1): p.tube([(s * .42, -1.55, 3.95 - down), (s * .74, -1.75, 4.02 - down)], .09, "navy"); jet(p, (s * .84, -1.85, 4.04 - down), .27, .95, (0, -.86, -.5), 0 if low else .55)
    # four legs: hip, knee held high, broad foot
    A, B = 1.78, 3.35; feet = {(1, 1): (2.85, 2.75, .0), (-1, 1): (-2.75, 1.75, .0), (1, -1): (2.80, -1.75, .0), (-1, -1): (-2.90, -2.75, .0)}
    if not low: feet[(1, 1)] = (2.75, 3.05, .62)                                   # one foot on a rock
    for (sx, sy), f in feet.items():
        root = Vector((sx * .98, .10 + sy * 1.05, 3.42 - down)); ankle = Vector(f) + Vector((0, 0, .30)); d = ankle - root; far = d.length; out = Vector((d.x, d.y, 0)).normalized(); t = math.acos(max(-1, min(1, (A * A + far * far - B * B) / (2 * A * far)))); flat_ = math.hypot(d.x, d.y); e = math.atan2(d.z, flat_) + t; knee = root + out * A * math.cos(e) + Vector((0, 0, A * math.sin(e)))
        across = out.cross(Vector((0, 0, 1))); p.tube([root - out * .22, root + out * .10], .23, "iron", 20); p.tube([root - across * .20, root + across * .20], .21, "navy", 22)
        for q, r, w in ((root, .21, .20), (knee, .19, .17)):
            for s in (1, -1): p.ring(q + across * w * s, across, r, .016, "brass", 24); p.disc(q + across * (w + .004) * s, across * s, r, "navy")
        p.tube([knee - across * .17, knee + across * .17], .19, "navy", 22); th = [root.lerp(knee, k) for k in np.linspace(.08, .94, 9)]; p.tube(th, [.13 + .075 * math.sin(math.pi * k) for k in np.linspace(.1, .85, 9)], "cream", 14, flat=1.15)
        sh = [knee.lerp(ankle, k) for k in np.linspace(.03, .58, 8)]; p.tube(sh, [.15 - .055 * k for k in np.linspace(0, 1, 8)], "cream", 12); p.ring(sh[-1], ankle - knee, .097, .017, "brass", 18); p.tube([knee.lerp(ankle, .5), ankle], .062, "iron", 12)
        up = (Vector((0, 0, 1)) - (ankle - knee).normalized() * (ankle - knee).normalized().z).normalized(); under = root.lerp(knee, .55) + Vector((0, 0, -.16)); p.tube([under, knee.lerp(ankle, .30)], .030, "iron", 8); p.tube([under, under.lerp(knee.lerp(ankle, .30), .55)], .050, "brass", 10)
        p.lathe([(0, .0), (0, .40), (.05, .47), (.11, .45), (.17, .22), (.30, .10), (.34, 0)], "iron", 24, "z", at=f); p.ring(Vector(f) + Vector((0, 0, .10)), (0, 0, 1), .45, .022, "brass")
    if not low: ladder(p, (-1.10, .75, 3.55), (-1.30, .75, 2.30))
    else: ladder(p, (-1.10, .75, 1.60), (-1.34, .75, .05))
    p.make(); person("seated", (0, .12, z + .50)); extra = []
    if not low: r = Part("rock"); r.lathe([(0, .95), (.3, .86), (.52, .62), (.62, .40), (.62, 0)], "stone", 9, "z", at=(2.75, 3.05, 0), smooth=False, wob=.12); r.make()


def skimmer():
    b = Boat([(-1.9, .30, 1.78, 1.48, 1.28), (-1.2, .44, 1.74, 1.36, 1.10), (0, .46, 1.60, 1.30, 1.00), (.9, .42, 1.64, 1.31, 1.02), (1.6, .32, 1.58, 1.34, 1.10), (2.2, .16, 1.44, 1.34, 1.22), (2.42, .05, 1.36, 1.32, 1.28)])
    p = Part("skimmer"); b.skin(p, seams=.42); b.port(p, -1.25, 32, .09); b.port(p, 1.12, 32, .075)
    p.lathe([(2.20, .13), (2.42, .125), (2.46, .10)], "brass", at=(0, 0, 1.40)); p.disc((0, 2.455, 1.40), (0, 1, 0), .10, "lamp")
    P = [(0, -1.02, 1.93), (0, -.78, 1.86), (0, -.45, 1.80), (0, -.05, 1.755), (0, .28, 1.75), (0, .50, 1.80)]; p.tube(P, [.17, .20, .205, .20, .17, .10], "navy", 14, flat=.55)       # one long saddle for two
    for s in (1, -1):
        p.slab((s * .39, .55, 1.62), (.07, .42, .26), "navy", .03); p.slab((s * .56, -.02, 1.17), (.26, 1.35, .035), "iron", .012); p.tube([(s * .68, -.70, 1.20), (s * .68, .66, 1.20)], .016, "brass"); p.tube([(s * .30, -.62, 1.12), (s * .60, -.62, 1.15)], .02, "iron"); p.tube([(s * .30, .56, 1.12), (s * .60, .56, 1.15)], .02, "iron")
        p.tube([(s * .10, 1.02, 1.62), (s * .16, .90, 2.08), (s * .20, .86, 2.22), (s * .42, .72, 2.25)], .019, "brass"); p.tube([(s * .30, .80, 2.236), (s * .44, .71, 2.25)], .026, "iron")
        o = Boat([(-1.0, .05, 1.20, 1.14, 1.10), (-.7, .13, 1.26, 1.10, 1.01), (.1, .19, 1.28, 1.08, .97), (.9, .14, 1.25, 1.10, 1.01), (1.45, .04, 1.18, 1.14, 1.11)]); q = Part("float"); o.skin(q, seams=.4); q.lathe([(-.02, .0), (-.02, .11), (.03, .13)], "flame", 20, "z", at=(0, .55, .985)); q.lathe([(-.02, .0), (-.02, .11), (.03, .13)], "flame", 20, "z", at=(0, -.4, .985)); n = len(p.v); p.v += [(x + s * 1.38, y - .15, z - .02) for x, y, z in q.v]; p.f += [[n + i for i in f] for f in q.f]; p.uv += q.uv; p.m += q.m; p.smooth += q.smooth
        for y in (.75, -.75): wing(p, [(s * .36, y, 1.42, .36, .085), (s * .85, y - .05, 1.52, .32, .075), (s * 1.38, y - .10, 1.24, .28, .07)], "cream", 10)
        p.tube([(s * .16, -1.45, 1.70), (s * .30, -1.62, 1.86)], .035, "iron")
    p.grid([[Vector((x, 1.22 - .55 * h * h + .28 * (1 - (x / .34) ** 2) * (1 - h), 1.63 + .52 * h)) for x in np.linspace(-.34, .34, 11)] for h in np.linspace(0, 1, 7)], flat, "glass"); p.tube([(x, .67, 2.15) for x in np.linspace(-.34, .34, 9)], .012, "brass")
    jet(p, (0, -1.95, 1.96), .44, 1.55, burn=1.1); wing(p, [(0, -1.5, 2.34, .75, .07), (0, -1.72, 2.62, .52, .06), (0, -1.86, 2.86, .34, .05)], "navy", 10, tip=.08); o = p.make()
    return [o, person("ride", (0, .02, 1.99))]


def drifter():
    p = Part("drifter"); rows = np.array([(-2.75, .62, 1.62, .95, .72), (-2.2, .92, 1.50, .72, .42), (-1.0, 1.12, 1.38, .56, .22), (.4, 1.12, 1.36, .55, .20), (1.5, .90, 1.46, .66, .32), (2.3, .50, 1.66, .92, .62), (2.85, .10, 1.90, 1.30, 1.16)]); deck = .92
    R = through(rows, 48); L = [r for r in R]
    for s in (1, -1):
        hullrow = lambda r: [Vector((s * r[1] * .84 * t, r[0], r[4] + (r[3] - r[4]) * t ** 1.5)) for t in np.linspace(0, 1, 6)]; up = lambda r, i=0.: [Vector((s * (r[1] * (.84 + .16 * math.sin(t * math.pi / 2)) - i), r[0], r[3] + (r[2] - r[3]) * t)) for t in np.linspace(0, 1, 7)]
        p.grid([hullrow(r) for r in L], flat, "navy", flip=s < 0); p.grid([up(r) for r in L], flat, lambda i, j: "navy" if j < 1 else "cream", flip=s < 0); p.grid([up(r, .05) for r in L], flat, "cream", flip=s > 0)
        for k, rad in ((1, .014), (6, .034)): p.tube([up(r)[k] for r in L], rad, "brass", 7)
        for r in L[3:-3:5]: p.tube([v for v in up(r)[1:]], .008, "cream", 5)
        for y in (-1.75, -.95, -.15, .65): r = L[int(np.argmin(abs(R[:, 0] - y)))]; q = up(r)[3]; n = Vector((s, 0, -.16)).normalized(); p.disc(q + n * .015, n, .13, "lamp"); p.ring(q + n * .015, n, .13, .022, "brass")
        rail = [up(r)[6] for r in L if -2.6 < r[0] < 2.55]
        for i, q in enumerate(rail[::4]):
            if s < 0 and -.75 < q.y < .15: continue                               # here one comes aboard
            p.tube([q, q + Vector((0, 0, .56))], .016, "brass", 7)
        for h in (.30, .56):
            for part_ in ([rail] if s > 0 else [[q for q in rail if q.y < -.62], [q for q in rail if q.y > .02]]): p.tube([q + Vector((0, 0, h)) for q in part_], .018 if h > .5 else .010, "brass", 7)
    p.poly([Vector((x, L[0][0], z)) for x, z in ((-.62, 1.62), (.62, 1.62), (.52, .95), (0, .72), (-.52, .95))], "cream", normal=(0, -1, 0)); p.tube([(-.62, -2.75, 2.18), (.62, -2.75, 2.18)], .018, "brass")
    D = [r for r in L if r[3] < deck + .1 and -2.6 < r[0] < 2.1]; p.grid([[Vector((x * (r[1] * .93 - .04), r[0], deck)) for x in (-1, 1)] for r in D], flat, "iron", flip=True)
    for x in np.arange(-.95, 1, .16): ys = [r[0] for r in D if abs(x) < r[1] * .92 - .06]; p.slab((x, (ys[0] + ys[-1]) / 2, deck + .012), (.145, ys[-1] - ys[0], .024), "deck", .006)
    ladder(p, (-1.15, -.30, 1.38), (-1.42, -.30, .02)); p.slab((-1.02, -.30, 1.14), (.22, .42, .03), "iron")
    # wheel, stove, bench
    p.tube([(0, 1.28, deck), (0, 1.28, deck + .98)], .045, "brass"); c = Vector((0, 1.20, deck + 1.02)); p.ring(c, (0, 1, .15), .30, .020, "brass")
    for k in range(8): a = k * math.tau / 8; e = Vector((math.cos(a), -.15 * math.sin(a), math.sin(a))); p.tube([c, c + e * .40], .012, "brass", 6)
    p.lathe([(0, .20), (.10, .22), (.50, .22), (.58, .16), (.60, .0)], "iron", 20, "z", at=(.52, -1.05, deck + .10)); p.disc((.52, -.825, deck + .36), (0, 1, 0), .085, "lamp"); p.ring((.52, -.825, deck + .36), (0, 1, 0), .085, .014, "brass"); p.tube([(.52, -1.05, deck + .66), (.52, -1.05, deck + 1.25), (.80, -1.15, deck + 1.45), (1.65, -1.40, deck + 1.55), (1.75, -1.43, deck + 1.80)], .050, "iron", 10)
    for x in (-.14, .14): p.tube([(.52 + x, -1.05, deck), (.52 + x, -1.05, deck + .12)], .018, "iron")
    p.slab((0, -2.18, deck + .43), (1.25, .42, .07), "navy", .03); p.slab((0, -2.18, deck + .20), (1.15, .34, .40), "cream", .02); p.tube([(0, 2.80, 1.85), (0, 3.02, 2.05), (0, 3.10, 1.98)], .016, "brass"); p.lathe([(0, .05), (.03, .09), (.20, .09), (.25, .03), (.27, 0)], "lamp", 14, "z", at=(0, 3.10, 1.68))
    # the envelope: twelve gores between ribs, darker below, a few patches
    mid, half, big = Vector((0, -.05, 5.35)), 4.7, 1.86; prof = lambda u: big * max(0, 1 - abs(u) ** 2.35) ** .56 * (1 + .06 * u); us = np.sin(np.linspace(-math.pi / 2, math.pi / 2, 46)); gores = 12; many = gores * 8
    def skin(u, w, out=0.): g = abs(math.sin(w * gores / 2)); r = prof(u) * (.965 + .05 * g ** .7) + out; return mid + Vector((math.cos(w) * r, u * half, math.sin(w) * r))
    p.grid([[skin(u, j * math.tau / many) for j in range(many)] for u in us], flat, lambda i, j: "navy" if 200 < (j + .5) * 360 / many < 340 else "cream", closed=True)
    for k in range(gores): w = k * math.tau / gores; p.tube([skin(u, w, .010) for u in us[1:-1]], .020, "brass" if k in (7, 11) else "cream", 6)
    for u in (-.80, -.42, 0, .42, .80): p.tube([skin(u, w, .022) for w in np.linspace(0, math.tau, 97)], .024, "cream" if u else "brass", 6)
    for u, w, a, h, m in ((.22, 35, .30, .24, "patch"), (-.55, 62, .36, .30, "patch"), (.58, 148, .26, .30, "patch"), (-.18, 160, .34, .22, "patch"), (-.30, 12, .22, .24, "patch"), (.05, 118, .28, .30, "patch")):
        G = [[skin(u + x / half, DEG(w) + y / big, .016) for y in np.linspace(-h, h, 7)] for x in np.linspace(-a, a, 7)]; p.grid(G, flat, m, flip=(G[1][0] - G[0][0]).cross(G[0][1] - G[0][0]).dot(G[3][3] - mid) < 0); edge = [G[0][j] for j in range(7)] + [G[i][6] for i in range(1, 7)] + [G[6][j] for j in range(5, -1, -1)] + [G[i][0] for i in range(5, -1, -1)]; p.tube(edge, .009, "iron", 5)
    for w in (90, 0, 180, 270): e = Vector((math.cos(DEG(w)), 0, math.sin(DEG(w)))); long = 1.0 if w != 270 else .8; wing(p, [(*(mid + e * .75 + Vector((0, -3.55, 0))), 1.55, .13), (*(mid + e * (1.2 + .35 * long) + Vector((0, -3.85, 0))), 1.15, .10), (*(mid + e * (1.55 + .85 * long) + Vector((0, -4.1, 0))), .75, .07)], "navy", 12, tip=.22)
    for s in (1, -1):
        for y, u in ((-2.3, -.52), (-1.2, -.30), (-.1, -.02), (1.0, .26), (2.1, .50)): r = L[int(np.argmin(abs(R[:, 0] - y)))]; top = skin(u, DEG(270 + s * 42)); p.tube([(s * r[1], r[0], r[2]), top], .011, "iron", 5); p.tube([(s * r[1], r[0], r[2]), top.lerp(skin(u + .13, DEG(270 + s * 42)), 1)], .007, "iron", 4)
        # fans in rings, on arms that swivel
        hub = Vector((s * 2.15, -.85, 1.95)); turn = Matrix.Rotation(DEG(26 if s > 0 else 14), 3, "X"); way = turn @ Vector((0, 1, 0)); p.tube([(s * 1.08, -.85, 1.32), (s * 1.45, -.85, 1.62), hub - Vector((s * .52, 0, 0))], .045, "iron", 10); q = Part("fan"); q.lathe([(.16, .47), (.20, .50), (.17, .535), (-.05, .54), (-.17, .50), (-.19, .475), (-.05, .465), (.16, .47)], "navy", 36, flip=True); q.ring((0, .17, 0), (0, 1, 0), .515, .016, "brass", 36); q.lathe([(-.16, .02), (-.10, .09), (.08, .09), (.20, 0)], "brass", 18)
        for k in range(5): a = k * math.tau / 5 + .3; e, t = Vector((math.cos(a), 0, math.sin(a))), Vector((-math.sin(a), .45, math.cos(a))).normalized(); G = [[e * r + t * w * x for x in (-1, 0, 1)] for r, w in ((.07, .045), (.25, .085), (.45, .070))]; q.grid(G, flat, "cream"); q.grid(G, flat, "cream", flip=True)
        q.tube([(-.50, 0, 0), (.50, 0, 0)], .018, "iron"); n = len(p.v); p.v += [tuple(hub + turn @ Vector(v)) for v in q.v]; p.f += [[n + i for i in f] for f in q.f]; p.uv += q.uv; p.m += q.m; p.smooth += q.smooth
    o = p.make(); z = deck + .024; stand = person("steer", (0, .72)); stand.location.z += z; sit = person("seated", (0, -2.06, deck + .56)); return [o, stand, sit]


paint("stone", (.16, .15, .14), .9); paint("deck", (.20, .125, .07), .7); paint("patch", (.36, .30, .22), .8)
paint("sand", (.40, .33, .24), .95); paint("water", (.030, .085, .105), .12)


def petrel(at, turn=0.):
    old = set(bpy.data.objects); bpy.ops.import_scene.gltf(filepath=str(HERE.parent / "assets/things/petrel.glb"))
    for o in [o for o in bpy.data.objects if o not in old]:
        if "Plain" in o.name or o.name.startswith("Ship_Shade"): bpy.data.objects.remove(o)
        elif o.parent is None: o.matrix_world = Matrix.Translation(Vector(at) + Vector((0, 0, 1.05))) @ Matrix.Rotation(turn, 4, "Z") @ o.matrix_world


def moved(make, by, turn=0., lean=0., about=0.):
    old = set(bpy.data.objects); make()
    for o in [o for o in bpy.data.objects if o not in old]:
        if o.parent is None: o.matrix_world = Matrix.Translation(by) @ Matrix.Rotation(turn, 4, "Z") @ Matrix.Translation((0, 0, about)) @ Matrix.Rotation(lean, 4, "Y") @ Matrix.Translation((0, 0, -about)) @ o.matrix_world


what, view = sys.argv[1:3]; SHIPS = dict(strider=strider, skimmer=skimmer, drifter=drifter); MID = dict(strider=(2.45, 7.2), skimmer=(1.5, 5.4), drifter=(3.7, 11.2)); STANDS = dict(strider=(-4.0, .9), skimmer=(-2.35, 3.1), drifter=(-3.2, .8))
kit.day(floor=False); s = bpy.context.scene; s.view_settings.exposure = .3; bpy.ops.mesh.primitive_plane_add(size=400); ground = bpy.context.object; ground.data.materials.append(mats["sand"]); eye = s.camera
if view == "row":
    moved(strider, (-9.6, 0, 0), DEG(-28)); moved(skimmer, (-3.4, 2.2, 0), DEG(-28)); petrel((2.7, .6, 0), DEG(-28)); moved(drifter, (10.6, -.6, 0), DEG(-28)); person("stand", (-5.9, 3.4), DEG(-10)); size, eye.location, to, eye.data.lens = (1900, 700), (1.0, 27, 4.6), Vector((.9, 0, 2.95)), 29
else:
    (z, wide), P = MID[what], STANDS[what]
    if view == "low": moved(lambda: strider(True), (0, 0, 0))
    elif what == "skimmer" and view == "angle": moved(skimmer, (0, 0, .12), 0, DEG(-17), 1.4); ground.data.materials[0] = mats["water"]
    else: SHIPS[what]()
    if not (what == "skimmer" and view == "angle"): person("stand", P)
    size = (900, 700); to = Vector((0, 0, z)); cam = eye.data
    if view in ("angle", "low"): eye.location = to + Vector((.62, .95, .20 if what != "skimmer" else .28)).normalized() * wide * (2.6 if what == "strider" else 2.05); cam.lens = 58
    else: cam.type = "ORTHO"; cam.ortho_scale = wide * dict(strider=1.3, skimmer=1.5, drifter=1.12)[what] * (1.25 if what == "skimmer" and view == "above" else 1); to.y -= .3 if what == "skimmer" else 0; eye.location = to + dict(front=Vector((0, 40, 0)), side=Vector((40, 0, 0)), above=Vector((0, .001, 40)))[view]
    if view == "low": to.z = 1.6; eye.location.z = 3.2
kit.OUT = HERE.parent / "assets_src/models/ship2/pictures"; kit.OUT.mkdir(parents=True, exist_ok=True); at = eye.location.copy(); lens = eye.data.lens
eye.location, eye.data.lens = at, lens; eye.rotation_euler = (to - at).to_track_quat("-Z", "Y").to_euler(); r = s.render; f = .6 if "quick" in sys.argv else 1; r.resolution_x, r.resolution_y = int(size[0] * f), int(size[1] * f); s.cycles.samples, s.cycles.use_denoising = 24, True       # sketches: few samples, wiped clean
r.image_settings.file_format, r.image_settings.quality, r.filepath = "JPEG", 90, str(kit.OUT / f"{what}-{view}.jpg"); bpy.ops.render.render(write_still=True)
if INWARD: print("inside out:", sorted(set(INWARD)))
