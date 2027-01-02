"""Future wear, first sheet: three outfits to choose from, roughed out on the tailor's dummies. Shapes and colours only:
nothing here has weights, textures or a .glb yet. Pictures from the front, the side and behind, and one sheet with all nine.

    python blender/clothes/futurewear.py            # all three;  or: courier | drift | rigger;  `quick` for small pictures
"""
import math, pathlib, sys
import bpy
import numpy as np
from mathutils import Vector, Matrix
from mathutils.bvhtree import BVHTree

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import fit, kit

BLACK, GRAPHITE, SLATE, OLIVE, SAND, BONE = (.018, .02, .023), (.05, .054, .06), (.13, .15, .17), (.13, .15, .09), (.47, .40, .29), (.66, .64, .58)
ORANGE, TEAL, ACID, RUST = (.85, .22, .03), (.04, .42, .40), (.55, .70, .08), (.38, .12, .05)


class Body:
    """The dummy: its points, which bones hold them, and where the joints are."""
    def __init__(self, who):
        self.who = who; self.arm, self.d = fit.dummy(who); d = self.d; me = d.data
        self.P, self.N, self.T = fit.still(d); self.names = [g.name for g in d.vertex_groups]; W = np.zeros((len(self.P), len(self.names)))
        for v in me.vertices:
            for g in v.groups: W[v.index, g.group] = g.weight
        self.W = W; self.J = {b.name: np.array(self.arm.matrix_world @ b.head_local) for b in self.arm.data.bones}
        self.F = [tuple(p.vertices) for p in me.polygons]; self.hide = np.zeros(len(self.P), bool)
        self.E = np.array([e.vertices[:] for e in me.edges])

    def covered(self, mask, rings=3):
        """Skin well inside a garment's edge is left out, as the game does it."""
        m = mask.copy()
        for _ in range(rings):
            out = np.zeros(len(m), bool); bad = ~m[self.E[:, 0]] | ~m[self.E[:, 1]]; out[self.E[bad].ravel()] = True; m &= ~out
        self.hide |= m

    def strip(self):
        import bmesh
        bm = bmesh.new(); bm.from_mesh(self.d.data); bm.verts.ensure_lookup_table(); bmesh.ops.delete(bm, geom=[v for v in bm.verts if self.hide[v.index]], context="VERTS"); bm.to_mesh(self.d.data); bm.free()

    def w(self, *keys):
        """How much of each point goes with bones whose names begin with one of these."""
        return self.W[:, [i for i, n in enumerate(self.names) if any(n.startswith(k) for k in keys)]].sum(1)

    def along(self, a, b):
        """0 at joint a, 1 at joint b."""
        A, B = self.J[a], self.J[b]; return (self.P - A) @ (B - A) / ((B - A) @ (B - A))

    def tree(self, mask):
        t = self.T[mask[self.T].all(1)]; return BVHTree.FromPolygons(self.P.tolist(), t.tolist())


def cloth(name, sheen=0.):
    m = kit.fine(name, .0016, .00018); b = m.node_tree.nodes[m["nodes"][0]]
    if sheen: b.inputs["Coat Weight"].default_value, b.inputs["Coat Roughness"].default_value = sheen, .25
    return m


def finish(name, me, rgb, rough, thick=.004, mat=None, bevel=0.):
    kit.paint(me, np.broadcast_to(np.asarray(rgb, float), (len(me.vertices), 3)), np.broadcast_to(np.asarray(rough, float), (len(me.vertices),)))
    me.shade_smooth(); o = kit.put(name, me); me.materials.append(mat or cloth(name))
    if thick: s = o.modifiers.new("thick", "SOLIDIFY"); s.thickness, s.offset = thick, 1
    if bevel: b = o.modifiers.new("edge", "BEVEL"); b.width, b.segments = bevel, 2
    return o


def smoothed(P, F, rounds, keep=None):
    """Points drawn towards their neighbours, so that the body's own small shapes do not show through cloth."""
    E = np.array(sorted({tuple(sorted((f[i], f[(i + 1) % len(f)]))) for f in F for i in range(len(f))})); n = np.bincount(E.ravel(), minlength=len(P))[:, None]
    for _ in range(rounds):
        s = np.zeros_like(P); np.add.at(s, E[:, 0], P[E[:, 1]]); np.add.at(s, E[:, 1], P[E[:, 0]]); Q = s / np.maximum(n, 1)
        P = np.where((keep if keep is not None else np.zeros(len(P), bool))[:, None], P, P * .5 + Q * .5)
    return P


def shell(body, name, mask, off, colour, rough=.7, rounds=4, thick=.004, mat=None, floor=True, hides=True):
    """Cloth that lies on the body: the dummy's own surface where `mask` holds, stood off by `off` metres."""
    if hides: body.covered(mask)
    keep = np.nonzero(mask)[0]; new = -np.ones(len(body.P), int); new[keep] = np.arange(len(keep)); F = [tuple(new[list(f)]) for f in body.F if mask[list(f)].all()]
    off = np.broadcast_to(np.asarray(off, float), (len(body.P),))[keep]; P0 = body.P[keep]; from collections import Counter
    use = Counter(tuple(sorted((f[i], f[(i + 1) % len(f)]))) for f in F for i in range(len(f))); rim = np.zeros(len(keep), bool); rim[[i for e, c in use.items() if c == 1 for i in e]] = True
    P = smoothed(P0 + body.N[keep] * off[:, None], F, rounds, rim)
    # smoothing draws cloth inwards where the body is round: never nearer than 2 mm
    d = ((P - P0) * body.N[keep]).sum(1); P += body.N[keep] * np.maximum(0, .002 - d)[:, None]
    if floor: P[:, 2] = np.maximum(P[:, 2], .002)
    me = bpy.data.meshes.new(name); me.from_pydata(P.tolist(), [], F); me.update()
    used = np.zeros(len(P), bool); used[np.unique(np.array([i for f in F for i in f]))] = True
    c = colour(body.P[keep]) if callable(colour) else colour; r = rough(body.P[keep]) if callable(rough) else rough
    o = finish(name, me, c, r, thick, mat); return o


def loft(body, name, core, z0, z1, ease, colour, rough=.7, centre=(0., .02), gap=None, turns=72, rows=None, thick=.005, mat=None, least=None, arc=None):
    """Cloth that hangs free: at every height the outline of the body as seen from all round, let out by `ease(theta, z)`.
    Theta is 0 in front and runs to the person's left. `gap`: half the width in degrees of an opening in front. `arc`: only that many degrees either side of the front."""
    tree = body.tree(core); rows = rows or max(6, int(abs(z1 - z0) / .02)); Z = np.linspace(z0, z1, rows); TH = np.linspace(-math.pi, math.pi, turns, endpoint=False); R = np.full((rows, turns), np.nan)
    cx = centre[0]; cy = centre[1]
    for i, z in enumerate(Z):
        c = Vector((cx(z) if callable(cx) else cx, cy(z) if callable(cy) else cy, z))
        for j, t in enumerate(TH):
            v = Vector((-math.sin(t), math.cos(t), 0)); at = tree.ray_cast(c + v * 1.2, -v, 1.2)
            if at[0] is not None: R[i, j] = 1.2 - at[3]
    for i in range(rows):                                           # where the look passes between the legs, or over the top
        r = R[i]; ok = ~np.isnan(r)
        if ok.sum() > 3: R[i] = np.interp(np.arange(turns), np.r_[np.nonzero(ok)[0] - turns, np.nonzero(ok)[0], np.nonzero(ok)[0] + turns], np.r_[r[ok], r[ok], r[ok]])
    for i in range(rows):
        if np.isnan(R[i]).any(): R[i] = R[i - 1] if i else np.nanmean(R, 0)
    if least is not None: R = np.maximum(R, least)
    for _ in range(3): R = (np.roll(R, 1, 1) + 2 * R + np.roll(R, -1, 1)) / 4
    for _ in range(2): R[1:-1] = (R[:-2] + 2 * R[1:-1] + R[2:]) / 4
    T2, Z2 = np.meshgrid(TH, Z); R = R + ease(T2, Z2)
    cxs = np.array([cx(z) if callable(cx) else cx for z in Z])[:, None]; cys = np.array([cy(z) if callable(cy) else cy for z in Z])[:, None]
    P = np.stack([cxs - np.sin(T2) * R, cys + np.cos(T2) * R, Z2], -1).reshape(-1, 3); deg = np.degrees(TH)
    open_ = (lambda j: abs(deg[j]) < gap and abs(deg[(j + 1) % turns]) < gap + 1e-6) if gap else (lambda j: False)
    if arc: open_ = lambda j: not (abs(deg[j]) <= arc and abs(deg[(j + 1) % turns]) <= arc and abs(deg[j] - deg[(j + 1) % turns]) < 90)
    F = [(i * turns + j, i * turns + (j + 1) % turns, (i + 1) * turns + (j + 1) % turns, (i + 1) * turns + j) for i in range(rows - 1) for j in range(turns) if not open_(j)]
    if z1 > z0: F = [f[::-1] for f in F]
    me = bpy.data.meshes.new(name); me.from_pydata(P.tolist(), [], F); me.update()
    c = colour(T2.ravel(), Z2.ravel()) if callable(colour) else colour; r = rough(T2.ravel(), Z2.ravel()) if callable(rough) else rough
    return finish(name, me, c, r, thick, mat)


def on(objs, at, towards, size, colour, rough=.6, name="pouch", turn=0., lift=.0, round_=.006):
    """A box laid on the cloth where a look from `at` along `towards` meets it: size is width, height, depth."""
    objs = [o for o in objs if o is not None]; bpy.context.view_layer.update(); dg = bpy.context.evaluated_depsgraph_get(); best = None
    for o in objs:
        e = o.evaluated_get(dg); me = e.to_mesh(); me.calc_loop_triangles(); P, _ = kit.points(me); mw = np.array(o.matrix_world); P = P @ mw[:3, :3].T + mw[:3, 3]; T = np.empty(len(me.loop_triangles) * 3, int); me.loop_triangles.foreach_get("vertices", T); e.to_mesh_clear()
        hit = BVHTree.FromPolygons(P.tolist(), T.reshape(-1, 3).tolist()).ray_cast(Vector(at), Vector(towards).normalized(), 2.)
        if hit[0] is not None and (best is None or hit[3] < best[3]): best = hit
    if best is None: kit.say("nothing under", name); return None
    p, n = best[0], -Vector(towards).normalized(); n = (n + best[1] * (1 if best[1].dot(n) > 0 else -1)).normalized()
    up = Vector((0, 0, 1)); x = up.cross(n).normalized(); y = n.cross(x); M = Matrix((x, y, n)).transposed().to_4x4() @ Matrix.Rotation(math.radians(turn), 4, "Z"); M.translation = p + n * (size[2] / 2 + lift - .003)
    bpy.ops.mesh.primitive_cube_add(size=1); o = bpy.context.object; o.name = name; o.matrix_world = M @ Matrix.Diagonal((*size, 1)); bpy.ops.object.transform_apply(location=False, rotation=False, scale=True)
    me = o.data; kit.paint(me, np.broadcast_to(np.asarray(colour, float), (8, 3)), np.full(8, rough)); me.materials.append(cloth(name)); b = o.modifiers.new("edge", "BEVEL"); b.width, b.segments = round_, 3
    for p_ in me.polygons: p_.use_smooth = True
    return o


def rope(name, path, radius, colour, rough=.5, closed=False, flat=1., k=10, up=None, glow=0.):
    me = kit.tube(path, radius, k, closed, flat, up); o = finish(name, me, colour, rough, 0)
    if glow: b = o.data.materials[0].node_tree.nodes[o.data.materials[0]["nodes"][0]]; b.inputs["Emission Color"].default_value, b.inputs["Emission Strength"].default_value = (*colour, 1), glow
    return o


def stripes(base, lines, rough=.7):
    """A colour for every point: `base`, and where a line's test holds, the line's colour."""
    def f(*a):
        c = np.tile(np.asarray(base, float), (len(a[0]), 1))
        for test, col in lines: c[test(*a)] = col
        return c
    return f


def sides(body):
    """For both arms and both legs: how far along, 0 shoulder, 1 elbow, 2 wrist; 0 hip, 1 knee, 2 ankle."""
    arm = np.zeros(len(body.P)); leg = np.zeros(len(body.P))
    for s in "lr":
        m = body.w(f"upper_{s}", f"shoulder_half_{s}", f"elbow_half_{s}", f"fore_{s}", f"fore_twist_{s}", f"hand_{s}") > .3 if 0 else (body.P[:, 0] * body.J[f"upper_{s}"][0] > 0)
        u, f = body.along(f"upper_{s}", f"fore_{s}"), body.along(f"fore_{s}", f"hand_{s}"); arm[m] = np.where(u < 1, u, 1 + f)[m]
        t, h = body.along(f"thigh_{s}", f"shin_{s}"), body.along(f"shin_{s}", f"foot_{s}"); leg[m] = np.where(t < 1, t, 1 + h)[m]
    return arm, leg


def parts(body):
    B = body; r = dict(torso=B.w("hips", "spine", "chest", "collar", "blade", "muscle"), arms=B.w("upper", "shoulder_half", "elbow_half", "fore"), hands=B.w("hand", "f1", "f2", "f3", "f4", "f5"),
                       legs=B.w("thigh", "hip_half", "knee_half", "shin"), feet=B.w("foot", "toe"), head=B.w("head", "neck")); r["arm"], r["leg"] = sides(B); return r


def boots(B, q, top, colour, sole=BLACK, accent=None, name="boots"):
    z = B.P[:, 2]; m = (q["feet"] + q["legs"] > .5) & (z < top) & (z > .07); out = []
    c = stripes(colour, [(lambda P: P[:, 2] < .035, sole)] + ([(lambda P: (np.abs(P[:, 2] - (top - .03)) < .008), accent)] if accent else []))
    out.append(shell(B, name, m, np.where(z < .06, .016, .011), c, .5, rounds=7, thick=.004))
    import bmesh
    for s in "lr":                                                  # the foot itself: one smooth shape round all of it, on a sole
        one = (q["feet"] > .5) & (z < .11) & (B.P[:, 0] * B.J[f"foot_{s}"][0] > 0); pts = B.P[one] + B.N[one] * .012; pts[:, 2] = np.maximum(pts[:, 2], .0); pts = np.r_[pts, pts[pts[:, 2] < .05] * (1, 1, 0) - (0, 0, .018)]
        bm = bmesh.new(); [bm.verts.new(p) for p in pts[::3]]; bmesh.ops.convex_hull(bm, input=bm.verts); bmesh.ops.delete(bm, geom=[v for v in bm.verts if not v.link_faces], context="VERTS"); me = bpy.data.meshes.new("foot"); bm.to_mesh(me); bm.free()
        P_, _ = kit.points(me); o = finish("foot", me, np.where((P_[:, 2] < .012)[:, None], sole, colour), .5, 0); o.location.z = .018; B.hide |= one & (z < .09); out.append(o)
    return out


def courier(B, q):
    """Cropped hooded shell, cargo trousers that narrow to the ankle, a sling across the chest, high boots."""
    z, x, y = B.P[:, 2], B.P[:, 0], B.P[:, 1]; hip = B.J["thigh_r"][2]; O = []
    # trousers: roomy at the thigh, drawn in below the knee
    leg = q["leg"]; m = ((q["legs"] + q["torso"] > .5) & (z < hip + .13) & (leg < 1.93) & (q["arms"] + q["hands"] < .2))
    off = np.interp(leg, [0, .3, 1.0, 1.25, 1.9], [.014, .028, .030, .022, .012]) * np.where(z > hip, .6, 1)
    knee = lambda P: (np.abs(q_at(B, P, "leg") - 1.0) < .16) & (P[:, 1] > B.J["shin_r"][1] - .01)
    O.append(shell(B, "trousers", m, off, stripes(SLATE, [(knee, GRAPHITE), (lambda P: (np.abs(P[:, 0]) > np.abs(B.J['thigh_r'][0]) + .05) & (np.abs(P[:, 1] - .03) < .012) & (P[:, 2] < hip), TEAL), (lambda P: q_at(B, P, "leg") > 1.6, BLACK)]), .78, rounds=7))
    # the shell: to the waist, high collar, sleeves to the wrist
    m = ((q["torso"] + q["arms"] > .5) & (z > hip + .075) & (q["arm"] < 1.96) & (q["head"] < .45) & (q["legs"] < .3))
    off = .026 + .012 * np.clip((q["arm"] - .2), 0, 1) * (q["arms"] > .5)
    yoke = lambda P: (P[:, 2] > B.J["chest"][2] + .055) & (np.abs(P[:, 0]) > .0)
    fore = lambda P: (q_at(B, P, "arm") > 1.42) & (q_at(B, P, "arms") > .5)
    tape = lambda P: (np.abs(P[:, 0] + .035 + (P[:, 2] - 1.15) * .10) < .006) & (P[:, 1] > .0) & (q_at(B, P, "torso") > .6)
    hem = lambda P: P[:, 2] < hip + .105
    O.append(shell(B, "shell", m, off, stripes(GRAPHITE, [(yoke, BLACK), (fore, BLACK), (lambda P: (P[:, 2] < B.J['spine_2'][2] - .01) & (q_at(B, P, 'torso') > .5), SLATE), (tape, TEAL), (lambda P: (np.abs(q_at(B, P, "arm") - 1.42) < .03) & (q_at(B, P, "arms") > .5), TEAL)]), .5, rounds=6, mat=cloth("shell", .35)))
    core = (q["torso"] + q["head"] > .5)
    nz = B.J["neck_1"][2]; O.append(loft(B, "collar", core, nz - .045, nz + .085, lambda t, zz: .022 + .016 * (zz - nz + .045) / .13 + .03 * (np.abs(t) > 2.0) * (zz - nz + .045) / .13, stripes(BLACK, [(lambda t, zz: zz > nz + .07, TEAL)]), .5, centre=(0., lambda zz: B.J["neck_1"][1] + .012), gap=9, thick=.007, rows=9, mat=cloth("collar", .35)))
    # hood, up
    hz = B.J["head"]; m = (q["head"] > .5) & (z > nz + .02) & ~((y > hz[1] + .035) & (z < hz[2] + .135))
    O.append(shell(B, "hood", m, .030 + .02 * np.clip((hz[1] - y) / .1, 0, 1), stripes(GRAPHITE, [(lambda P: np.abs(P[:, 0]) < .012, TEAL)]), .5, rounds=9, thick=.006, mat=cloth("hood", .35), hides=False))
    O.append(loft(B, "hem", (q["torso"] + q["legs"] > .5) & (q["arms"] + q["hands"] < .3), hip + .115, hip + .065, lambda t, zz: .034, BLACK, .6, thick=.005, rows=3, turns=96))
    # sling with a pouch, from the left shoulder to the right hip
    a, b = Vector((-.13, 0, B.J["chest"][2] + .13)), Vector((.17, 0, hip + .16)); n = (b - a).normalized(); nn = np.array(Vector((n.z, 0, -n.x)))
    band = (q["torso"] > .55) & (np.abs((B.P - np.array(a)) @ nn) < .022) & (z > hip + .10) & (q["arms"] < .35)
    O.append(shell(B, "sling", band, .044, SLATE, .6, rounds=3, thick=.003, hides=False))
    O.append(on(O[1:], (.055, 1., 1.205), (0, -1, 0), (.15, .10, .05), GRAPHITE, turn=-52, name="sling bag")); O.append(on(O[-1:], (.055, 1., 1.205), (0, -1, 0), (.152, .012, .006), TEAL, turn=-52, name="zip"))
    # pockets on the thighs, with a strap each
    for s, sg in (("r", 1), ("l", -1)):
        k = B.J[f"thigh_{s}"] * .55 + B.J[f"shin_{s}"] * .45; O.append(on(O[:1], (k[0] + sg * 1., k[1] + .05, k[2]), (-sg, 0, 0), (.13, .17, .035), GRAPHITE, name="cargo")); O.append(on(O[-1:], (k[0] + sg * 1., k[1] + .05, k[2] + .055), (-sg, 0, 0), (.135, .06, .008), BLACK, name="flap"))
    O += boots(B, q, .30, BLACK, GRAPHITE, TEAL)
    m = (q["hands"] > .5) & (B.w("f1_2", "f1_3", "f2_2", "f2_3", "f3_2", "f3_3", "f4_2", "f4_3", "f5_2", "f5_3") < .35); O.append(shell(B, "gloves", m, .0035, BLACK, .6, rounds=1, thick=.002))
    return O


def q_at(B, P, key):
    """The part-number of points handed to a colour: they are the dummy's own, in its order."""
    return B._q[key][B._near(P)]


def drift(B, q):
    """A long coat split behind, belted with a harness, wide trousers into tall boots, a visor."""
    z, x, y = B.P[:, 2], B.P[:, 0], B.P[:, 1]; hip = B.J["thigh_r"][2]; knee = B.J["shin_r"][2]; O = []
    leg = q["leg"]; m = ((q["legs"] + q["torso"] > .5) & (z < hip + .12) & (leg < 1.5) & (q["arms"] + q["hands"] < .2))
    O.append(shell(B, "trousers", m, np.interp(leg, [0, .4, 1.1, 1.5], [.014, .03, .034, .03]), BONE, .8, rounds=8))
    O += boots(B, q, knee - .06, GRAPHITE, BLACK, ORANGE)
    # under the coat: a close top to the throat
    m = ((q["torso"] + q["arms"] > .5) & (z > hip + .06) & (q["arm"] < 1.0) & (q["head"] < .5) & (q["legs"] < .3)); O.append(shell(B, "top", m, .008, SLATE, .75, rounds=3))
    # the coat: body and sleeves lie on, the skirt hangs free from the waist
    waist = B.J["spine_1"][2] + .03
    m = ((q["torso"] + q["arms"] > .5) & (z > waist - .02) & (q["arm"] < 1.9) & (q["head"] < .4) & (q["legs"] < .3) & ~((np.abs(x) < .045 + (z - waist) * .07) & (y > .02) & (q["torso"] > .5)))
    off = .021 + .012 * np.clip(q["arm"] - .3, 0, 1.2) * (q["arms"] > .5)
    cuff = lambda P: (q_at(B, P, "arm") > 1.72) & (q_at(B, P, "arms") > .5)
    O.append(shell(B, "coat", m, off, stripes(OLIVE, [(cuff, BLACK), (lambda P: (P[:, 2] > B.J["chest"][2] + .07), GRAPHITE), (lambda P: (np.abs(q_at(B, P, "arm") - .55) < .07) & (q_at(B, P, "arms") > .5), ORANGE)]), .62, rounds=6, thick=.005))
    core = (q["torso"] + q["legs"] > .5) & (q["arms"] + q["hands"] < .3)
    flare = lambda t, zz: .030 + (waist - zz) * .16 + .012 * np.cos(t * 7) * np.clip((waist - zz) / .3, 0, 1)
    split = lambda t, zz: (np.abs(np.abs(t) - math.pi) < .09) & (zz < hip - .06)
    O.append(loft(B, "skirt", core, waist + .02, knee + .07, flare, stripes(OLIVE, [(lambda t, zz: zz < knee + .10, GRAPHITE), (split, BLACK), (lambda t, zz: np.abs(np.abs(t) - .42) < .03, GRAPHITE)]), .62, gap=14, thick=.005, turns=96))
    nz = B.J["neck_1"][2]; O.append(loft(B, "collar", q["torso"] + q["head"] > .5, nz - .05, nz + .06, lambda t, zz: .024 + .03 * (zz - nz + .05) / .11, GRAPHITE, .6, centre=(0., lambda zz: B.J["neck_1"][1] + .01), gap=28, thick=.007, rows=8))
    # harness: belt, and two straps over the shoulders that cross behind
    O.append(loft(B, "belt", core, waist + .028, waist - .022, lambda t, zz: .034, BLACK, .45, thick=.004, rows=3, turns=96))
    O.append(on(O[-1:], (0, 1., waist + .003), (0, -1, 0), (.06, .045, .012), SAND, rough=.3, name="buckle", round_=.004))
    for sg in (1, -1):
        O.append(on([o for o in O if o and o.name == "belt"], (sg * .6, .7, waist), (-sg * .62, -.78, 0), (.09, .12, .045), GRAPHITE, name="belt pouch"))
        band = (q["torso"] > .5) & (z > waist) & (q["arms"] < .4) & (np.abs(x - sg * (.135 - np.where(y < 0, (B.J["chest"][2] + .12 - z) * .55, 0))) < .017)
        O.append(shell(B, "strap", band, .030, BLACK, .5, rounds=3, thick=.003, hides=False))
    # visor
    ez = B.J["head"][2] + .075; O.append(loft(B, "visor", q["head"] > .5, ez - .028, ez + .024, lambda t, zz: .012, ORANGE, .08, centre=(0., lambda zz: B.J["head"][1] + .02), arc=78, thick=.003, rows=5, turns=120, mat=glass("visor")))
    O.append(loft(B, "visor band", q["head"] > .5, ez - .012, ez + .012, lambda t, zz: .006, BLACK, .5, centre=(0., lambda zz: B.J["head"][1] + .02), thick=.003, rows=3, turns=90))
    m = (q["hands"] > .5); O.append(shell(B, "gloves", m, .0035, GRAPHITE, .6, rounds=1, thick=.002))
    return O


def glass(name):
    m = cloth(name); b = m.node_tree.nodes[m["nodes"][0]]; b.inputs["Metallic"].default_value = .85; b.inputs["Coat Weight"].default_value = 1; return m


def rigger(B, q):
    """A padded vest with pouches over a close long-sleeved top, bracers, wide cropped trousers with wrapped shins, a gaiter over the nose."""
    z, x, y = B.P[:, 2], B.P[:, 0], B.P[:, 1]; hip = B.J["thigh_r"][2]; knee = B.J["shin_r"][2]; O = []; waist = B.J["spine_1"][2] + .03
    m = ((q["torso"] + q["arms"] > .5) & (z > hip + .05) & (q["arm"] < 1.97) & (q["head"] < .5) & (q["legs"] < .3))
    O.append(shell(B, "top", m, .007, stripes(BONE, [(lambda P: (np.abs(q_at(B, P, "arm") - .9) < .02) & (q_at(B, P, "arms") > .5), ACID)]), .75, rounds=3))
    m = (q["arms"] > .5) & (q["arm"] > 1.22) & (q["arm"] < 1.9); O.append(shell(B, "bracers", m, .016, stripes(GRAPHITE, [(lambda P: (np.abs((q_at(B, P, "arm") * 9) % 1 - .5) < .12), BLACK)]), .45, rounds=4, thick=.005))
    # trousers: close round the seat, then each leg wide and cut off below the knee
    m = ((q["legs"] + q["torso"] > .5) & (z < hip + .11) & (q["leg"] < .55) & (q["arms"] + q["hands"] < .2)); O.append(shell(B, "seat", m, np.interp(q["leg"], [0, .5], [.016, .04]), GRAPHITE, .8, rounds=8))
    for s, sg in (("r", 1), ("l", -1)):
        a, b_ = B.J[f"thigh_{s}"], B.J[f"foot_{s}"]; one = (q["legs"] > .5) & (x * sg > 0); cxf = lambda zz, a=a, b_=b_: a[0] + (b_[0] - a[0]) * (a[2] - zz) / (a[2] - b_[2]); cyf = lambda zz, a=a, b_=b_: a[1] + (b_[1] - a[1]) * (a[2] - zz) / (a[2] - b_[2]) + .01
        O.append(loft(B, "wide leg", one, hip - .13, knee - .15, lambda t, zz: .035 + (hip - .13 - zz) * .09 + .006 * np.cos(t * 6), stripes(GRAPHITE, [(lambda t, zz: zz < knee - .125, ACID)]), .8, centre=(cxf, cyf), thick=.005, turns=56))
        m = one & (q["leg"] > 1.28) & (q["leg"] < 1.95); O.append(shell(B, "shin wrap", m, .010, stripes(SLATE, [(lambda P: (np.abs((P[:, 2] * 22 + P[:, 1] * 6) % 1 - .5) < .10), BLACK)]), .8, rounds=3))
    O += boots(B, q, .17, GRAPHITE, BONE)
    # the vest
    m = ((q["torso"] > .5) & (z > waist - .03) & (z < B.J["neck_1"][2] - .005) & (q["arms"] < .42) & (q["head"] < .3) & ~((np.abs(x) < .012) & (y > .02)))
    quilt = lambda P: (np.abs((P[:, 2] * 14) % 1 - .5) > .44) & (P[:, 2] < B.J["chest"][2] + .02)
    O.append(shell(B, "vest", m, .030, stripes(OLIVE, [(quilt, GRAPHITE), (lambda P: P[:, 2] > B.J["chest"][2] + .10, GRAPHITE)]), .7, rounds=5, thick=.010))
    cz = B.J["spine_2"][2]
    for sx, zz, sz in ((.085, cz - .015, (.10, .13, .05)), (-.085, cz - .015, (.10, .13, .05)), (.10, cz + .16, (.075, .06, .03)), (-.105, cz + .15, (.06, .11, .03))):
        O.append(on(O[-1:] if len(O) and O[-1].name == "vest" else [o for o in O if o and o.name == "vest"], (sx, 1., zz), (0, -1, 0), sz, GRAPHITE if zz < cz + .1 else BLACK, name="pouch"))
    vest = [o for o in O if o and o.name == "vest"]; O.append(on(vest, (0, -1., cz + .10), (0, 1, 0), (.24, .30, .06), GRAPHITE, name="pack")); O.append(on(O[-1:], (0, -1., cz + .17), (0, 1, 0), (.20, .012, .008), ACID, name="pack tape"))
    core = (q["torso"] + q["legs"] > .5) & (q["arms"] + q["hands"] < .3)
    O.append(loft(B, "belt", core, waist + .0, waist - .05, lambda t, zz: .040, BLACK, .45, thick=.004, rows=3, turns=96)); O.append(on(O[-1:], (0, 1., waist - .025), (0, -1, 0), (.055, .05, .012), ACID, rough=.35, name="buckle", round_=.004))
    nz = B.J["neck_1"][2]; hz = B.J["head"][2]
    O.append(loft(B, "gaiter", q["torso"] + q["head"] > .5, nz - .03, hz + .045, lambda t, zz: .011 + .006 * np.cos(zz * 260), SLATE, .8, centre=(0., lambda zz: B.J["neck_1"][1] + .012 + (zz - nz) * .18), thick=.004, rows=12, turns=64))
    m = (q["hands"] > .5) & (B.w("f1_2", "f1_3", "f2_2", "f2_3", "f3_2", "f3_3", "f4_2", "f4_3", "f5_2", "f5_3") < .35); O.append(shell(B, "gloves", m, .0035, BLACK, .6, rounds=1, thick=.002))
    return O


OUTFITS = {"courier": (courier, "mara"), "drift": (drift, "sailor"), "rigger": (rigger, "fisher")}
VIEWS = {"front": ((0, 5.2, 1.05), 0), "side": ((5.2, .0, 1.05), 0), "back": ((0, -5.2, 1.05), 0)}


def main():
    which = [a for a in sys.argv[1:] if a in OUTFITS] or list(OUTFITS); kit.OUT = fit.HERE.parents[1] / "assets_src/models/futurewear"; kit.LOOK = kit.OUT / "pictures"
    for name in which:
        make, who = OUTFITS[name]; s = kit.fresh(); B = Body(who); q = parts(B); B._q = q; B._at = {}
        from scipy.spatial import cKDTree as _T
        tree = _T(B.P); B._near = lambda P: tree.query(P)[1]
        O = [o for o in make(B, q) if o is not None]; kit.say(name, "on", who, len(O), "pieces")
        skin = bpy.data.materials.new("dummy"); n, _ = kit.nodes(skin); b = next(x for x in n if x.type == "BSDF_PRINCIPLED"); b.inputs["Base Color"].default_value, b.inputs["Roughness"].default_value = (.30, .27, .25, 1), .7; B.d.data.materials.clear(); B.d.data.materials.append(skin)
        B.strip(); kit.day(); s.view_settings.exposure = .1
        for view, (at, _) in VIEWS.items(): kit.shot(f"{name}-{view}", at, (0, 0, .90), 95, (640, 1000))
    sheet()


def sheet():
    from PIL import Image, ImageDraw, ImageFont
    names = [n for n in OUTFITS if (kit.LOOK / f"{n}-front.jpg").exists()]; tiles = [[Image.open(kit.LOOK / f"{n}-{v}.jpg") for v in VIEWS] for n in names]
    if not names: return
    w, h = tiles[0][0].size; pad, head = 14, int(h * .105); W = len(names) * (3 * w + pad) + pad; im = Image.new("RGB", (W, h + head + pad), (24, 25, 27)); dr = ImageDraw.Draw(im)
    try: font = ImageFont.truetype("/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf", int(h * .034)); small = ImageFont.truetype("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf", int(h * .022))
    except OSError: font = small = ImageFont.load_default()
    words = {"courier": ("A  COURIER", "cropped shell, hood, sling bag, cargo trousers, high boots"), "drift": ("B  DRIFT", "long split coat, harness, wide trousers, tall boots, visor"), "rigger": ("C  RIGGER", "pouch vest and pack, bracers, wide cropped trousers, gaiter")}
    for i, n in enumerate(names):
        x0 = pad + i * (3 * w + pad)
        for j, t in enumerate(tiles[i]): im.paste(t, (x0 + j * w, head))
        dr.text((x0 + 6, 8), words[n][0], font=font, fill=(235, 235, 230)); dr.text((x0 + 6, 14 + int(h * .042)), words[n][1] + "   (on " + OUTFITS[n][1] + ")", font=small, fill=(170, 172, 170))
    im.save(kit.LOOK / "sheet.jpg", quality=90); kit.say("sheet", im.size)


if __name__ == "__main__": main()
