"""A plain work shirt with rolled sleeves, cut for one person at a time.

    python blender/clothes/shirt.py sailor [quick] [again] [draft]      # draft: one picture's worth, not tried in the poses; again: use the folds of last time (shirt-<who>.npz)
"""
import json, math, sys
import bpy, bmesh
import numpy as np
from mathutils import Matrix, Vector
from mathutils.bvhtree import BVHTree
import pathlib
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import fit, kit
from kit import say, put

WHO = next((a for a in sys.argv if a in ("mara", "sailor", "fisher")), "sailor")
HUNG = fit.HERE / f"shirt-{WHO}.npz"
R = np.random.default_rng(4)
smooth = lambda a, b, x: (lambda t: t * t * (3 - 2 * t))(np.clip((np.asarray(x, float) - a) / (b - a), 0, 1))
kit.fresh(); arm, D = fit.dummy(WHO)
J = {b.name: np.array(arm.matrix_world @ b.head_local) for b in arm.data.bones}
DP, DN, DT = fit.still(D); BODY = BVHTree.FromPolygons(DP.tolist(), DT.tolist())
NECK = J["neck_1"]; HIP = J["thigh_r"][2]; CHEST = J["chest"]
END = .80                                                  # how far down the upper arm the sleeve reaches
HEM = HIP - .085
SIZE = json.loads((fit.TAILOR / "sizes.json").read_text())[WHO]; WIDE = max(0, SIZE["seat"] - SIZE["chest"] - 95) / 37; BELLY = .03 if SIZE["seat"] < SIZE["chest"] else 0    # hips much wider than the chest want more flare, or the cloth piles up on them; over a belly the cloth starts to go with the thighs further down


def armline(side):
    a, b = J["upper_" + side], J["fore_" + side]; d = b - a; long = np.linalg.norm(d); d = d / long; u = np.cross(d, (0, 1, 0)); u /= np.linalg.norm(u); return a, d, long, u, np.cross(d, u)


def tube(rings):
    return kit.solid([[Vector(p) for p in r] for r in rings])


def body_sheet():
    """The uncut shape: the dummy a little larger, a barrel that falls from the chest, and two wide sleeves, grown into one."""
    names = [g.name for g in D.vertex_groups]; armish = np.zeros(len(DP))
    for v in D.data.vertices: armish[v.index] = sum(g.weight for g in v.groups if names[g.group].startswith(("upper", "fore", "hand", "f1", "f2", "f3", "f4", "f5", "elbow")))
    top = put("top", D.data.copy()); bm = bmesh.new(); bm.from_mesh(top.data); nm = [Vector(n) for n in DN]
    for v, n in zip(bm.verts, nm): v.co += n * .011
    bmesh.ops.delete(bm, geom=[v for v in bm.verts if v.co.z < HIP + .06 or v.co.z > NECK[2] + .07 or any((np.array(v.co) - armline(s)[0]) @ armline(s)[1] > .75 * armline(s)[2] for s in "rl")], context="VERTS")
    bmesh.ops.holes_fill(bm, edges=[e for e in bm.edges if e.is_boundary], sides=0); bm.to_mesh(top.data); bm.free()
    # the barrel: at each height as wide as the body there, and hardly narrower than just above
    zs = np.arange(CHEST[2] + .03, HEM - .05, -.01); th = np.linspace(0, 2 * math.pi, 96, endpoint=False); mid = np.array([0., .035]); keep = armish < .25; last = None; rings = []
    for z in zs:
        q = DP[keep & (abs(DP[:, 2] - z) < .02)][:, :2] - mid; r = np.array([(q @ (math.cos(t), math.sin(t))).max() for t in th])     # the hull's support, which has no hollows
        dirs = np.c_[np.cos(th), np.sin(th)]; r = np.array([min(r[j] / max(dirs[j] @ e, 1e-3) for j in range(96) if dirs[j] @ e > .3) for e in dirs]) + .016 + (.010 + .014 * WIDE) * float(smooth(CHEST[2] - .12, HIP + .10, z))
        if last is not None: r = np.maximum(r, last - .0011)
        last = r; rings.append(np.c_[mid + dirs * r[:, None], np.full(96, z)])
    parts = [top.data, tube(rings)]
    for s in "rl":
        a, d, long, u, v = armline(s); rel = DP - a; t = rel @ d; near = armish > .5; rad = np.linalg.norm(rel - t[:, None] * d, axis=1); rr = []
        for k in np.linspace(.16, END + .12, 22): m = near & (abs(t - k * long) < .015); r = np.percentile(rad[m], 92) + .009 + .011 * k; off = np.array((0, 0, -.004)); rr.append([a + d * k * long + off + (u * math.cos(w) + v * math.sin(w)) * r for w in np.linspace(0, 2 * math.pi, 40, endpoint=False)])
        parts.append(tube(rr))
    o = kit.join_all("sheet", parts); bpy.data.objects.remove(top)
    m = o.modifiers.new("v", "REMESH"); m.mode, m.voxel_size, m.adaptivity = "VOXEL", .0072, 0; m2 = o.modifiers.new("s", "SMOOTH"); m2.factor, m2.iterations = .5, 14
    me = bpy.data.meshes.new_from_object(o.evaluated_get(bpy.context.evaluated_depsgraph_get())); bpy.data.objects.remove(o); return me


def tail(x, y): return .045 * smooth(.05, .155, abs(x))     # the hem is longer in front and behind than at the sides


def opened(me):
    """Neck, hem and sleeve ends are cut clean."""
    bm = bmesh.new(); bm.from_mesh(me)
    def cut(at, n, near):
        g = [v for v in bm.verts if near(np.array(v.co))]; gs = set(g); ed = [e for e in bm.edges if e.verts[0] in gs and e.verts[1] in gs]; fa = [f for f in bm.faces if all(v in gs for v in f.verts)]
        bmesh.ops.bisect_plane(bm, geom=g + ed + fa, plane_co=at, plane_no=n, clear_outer=True, dist=1e-5)
    for v in bm.verts: v.co.z -= tail(v.co.x, v.co.y)
    cut((0, 0, HEM), (0, 0, -1), lambda p: p[2] < HEM + .06 and abs(p[0]) < .24)
    for v in bm.verts: v.co.z += tail(v.co.x, v.co.y)
    a, b = np.array((0, NECK[1] - .055, NECK[2] + .006)), np.array((0, NECK[1] + .075, NECK[2] - .047)); n = np.cross((1, 0, 0), b - a); n = n / np.linalg.norm(n) * (1 if n[2] > 0 else -1)
    for v in bm.verts: v.co.z -= 7 * min(abs(v.co.x), .2) ** 2                 # so that the cut goes round the neck and not across the shoulders
    cut(a, n, lambda p: abs(p[0]) < .13 and p[2] > NECK[2] - .16 and p[2] + 7 * p[0] ** 2 > NECK[2] - .09)
    for v in bm.verts: v.co.z += 7 * min(abs(v.co.x), .2) ** 2
    for s in "rl":
        a, d, long, _, _ = armline(s); cut(a + d * END * long, d, lambda p, a=a, d=d, long=long: (p - a) @ d > .5 * long and np.linalg.norm(p - a - d * ((p - a) @ d)) < .115 and abs(p[0]) > .19)
    isl = []; seen = set()
    for v in bm.verts:
        if v in seen: continue
        st, g = [v], []; seen.add(v)
        while st:
            w = st.pop(); g.append(w)
            for e in w.link_edges:
                x = e.other_vert(w)
                if x not in seen: seen.add(x); st.append(x)
        isl.append(g)
    isl.sort(key=len); [bmesh.ops.delete(bm, geom=g, context="VERTS") for g in isl[:-1]]
    bmesh.ops.dissolve_degenerate(bm, dist=.0008, edges=bm.edges); bmesh.ops.recalc_face_normals(bm, faces=bm.faces); out = bpy.data.meshes.new("sheet"); bm.to_mesh(out); bm.free(); return out


def loops(me):
    """The open edges, each in order round."""
    nxt = {}
    for a, b in kit.rim_edges(me).tolist(): nxt[a] = b
    out = []
    while nxt:
        a = next(iter(nxt)); l = [a]; b = nxt.pop(a)
        while b != a and b in nxt: l.append(b); b = nxt.pop(b)
        out.append(l)
    return sorted(out, key=lambda l: -len(l))


def fall(me):
    """The cloth has a little too much width and settles on the dummy."""
    o = put("cloth", me); Q, _ = kit.points(me); pin = o.vertex_groups.new(name="pin"); L = loops(me); say("open edges", [len(l) for l in L])
    neck = min(L, key=lambda l: abs(Q[l][:, 2].mean() - NECK[2]) + abs(Q[l][:, 0].mean())); pin.add([int(i) for i in neck], 1., "REPLACE")
    for s in "rl":
        a, d, long, _, _ = armline(s); t = (Q - a) @ d / long; pin.add([int(i) for i in np.nonzero((t > END - .03) & (Q[:, 2] > HIP + .06) & (Q[:, 0] * (1 if s == "r" else -1) > .1))[0]], .25, "REPLACE")
    hard = put("hard", D.data.copy()); c = hard.modifiers.new("c", "COLLISION"); hard.collision.thickness_outer, hard.collision.cloth_friction = .006, 12
    m = o.modifiers.new("cloth", "CLOTH"); k = m.settings; k.quality, k.mass, k.air_damping = 6, .16, 2.
    k.tension_stiffness = k.compression_stiffness = 14; k.shear_stiffness, k.bending_stiffness = 5, .06; k.tension_damping = k.compression_damping = k.shear_damping = 8; k.bending_damping = .2; k.shrink_min = -.03 + .018 * WIDE; k.vertex_group_mass = "pin"
    m.collision_settings.collision_quality, m.collision_settings.distance_min, m.collision_settings.use_self_collision = 2, .004, False
    s = bpy.context.scene; last = 30 if kit.QUICK else 55; m.point_cache.frame_end = last
    for f in range(1, last + 1): s.frame_set(f)
    P = kit.points(o.evaluated_get(bpy.context.evaluated_depsgraph_get()).data)[0].copy(); say("settled, moved up to %.0f mm" % (np.linalg.norm(P - Q, axis=1).max() * 1000)); o.modifiers.clear(); bpy.data.objects.remove(hard); return P


def clear(P, least):
    """No nearer to the body than `least`."""
    n = 0
    for i, p in enumerate(P):
        at, nn, _, dist = BODY.find_nearest(p, .08)
        if at is None: continue
        s = (Vector(p) - at).dot(nn)
        if s < least and dist < .05: P[i] = p + np.array(nn) * (least - s); n += 1
    return n


if "again" in sys.argv and HUNG.exists():
    z = np.load(HUNG); me = bpy.data.meshes.new("sheet"); me.from_pydata(z["Q"].tolist(), [], [f[f >= 0].tolist() for f in z["F"]]); P = z["P"].astype(float)
else:
    me = opened(body_sheet()); say("sheet", len(me.vertices), "points"); P = fall(me); F = np.full((len(me.polygons), max(len(p.vertices) for p in me.polygons)), -1)
    for i, p in enumerate(me.polygons): F[i, :len(p.vertices)] = p.vertices[:]
    np.savez_compressed(HUNG, Q=kit.points(me)[0].astype(np.float32), P=P.astype(np.float32), F=F.astype(np.int32))
Q0, _ = kit.points(me)


def finer(co, extra=None):
    m = me.copy(); m.vertices.foreach_set("co", np.asarray(co, np.float32).ravel()); o = put("f", m); s = o.modifiers.new("s", "SUBSURF"); s.levels = 2; s.subdivision_type = "CATMULL_CLARK"; r = bpy.data.meshes.new_from_object(o.evaluated_get(bpy.context.evaluated_depsgraph_get())); bpy.data.objects.remove(o); return r


for _ in range(3):
    # the grid of the cloth is not to be seen
    E = np.array([e.vertices[:] for e in me.edges]); s = np.zeros_like(P); np.add.at(s, E[:, 0], P[E[:, 1]]); np.add.at(s, E[:, 1], P[E[:, 0]]); rim = np.unique(kit.rim_edges(me)); new = P * .6 + .4 * s / np.bincount(E.ravel(), minlength=len(P))[:, None]; new[rim] = P[rim]; P = new
say("lifted off the body:", clear(P, .0055))
shell = finer(P); Q = kit.points(finer(Q0))[0]; P, N = kit.points(shell); P, N = P.copy(), N.copy(); say("fine sheet", len(P), "points")

# ---- seams, band, pocket: told from where a point was before the cloth fell, as distances that run on smoothly, so that the material can draw a clean line
pw, ph, px, pz = .046, .055, -.087, CHEST[2] + .004


def fields(q):
    """For every seam: how far to one side of it (the stitched side is plus), and a second number that is above nought where it has ended."""
    x, y, z = q.T; hole = abs(x) - (J["upper_r"][0] - .004 + .034 * smooth(CHEST[2] + .055, CHEST[2] - .045, z)); arm_ = np.minimum(hole, z - CHEST[2] + .10); ax, az = abs(x - px), z - pz
    pocket = np.maximum(np.maximum(ax - pw, az - ph), -az - ph - .012 * (1 - ax / pw)); back = .03 - y
    return {"band": (.0165 - abs(x), back), "hole": (-hole, CHEST[2] - .10 - z), "yoke": (z - NECK[2] + .115, np.maximum(-back, arm_)), "side": (y - .035, np.maximum(.09 - abs(x), arm_)),
            "hem": (z - tail(x, y) - HEM - .009, arm_), "pocket": (-pocket, np.maximum(back, arm_)), "rim": (ph - .020 - az, np.maximum(back, pocket))}


KIND = {"band": (.0012, 1), "hole": (.0010, 1), "yoke": (.0008, 1), "side": (.0006, 1), "hem": (0, 0), "pocket": (.0013, 1), "rim": (0, 0)}      # how much the stitched side stands up, and whether there is an edge at all
QN = kit.points(finer(Q0))[1].copy(); SEAM = fields(Q)
for k_ in SEAM:                                                                  # measured along the cloth, or a seam grows wide where the cloth turns away from it
    g = np.stack([(fields(Q + e)[k_][0] - fields(Q - e)[k_][0]) / 2e-4 for e in np.eye(3) * 1e-4], 1); g -= QN * (g * QN).sum(1, keepdims=True); SEAM[k_] = (SEAM[k_][0] / np.maximum(np.linalg.norm(g, axis=1), .35), SEAM[k_][1])
sleeve = (SEAM["hole"][0] < 0) & (SEAM["hole"][1] < 0); BUTTONS = [NECK[2] - .072 - i * .078 for i in range(6)]


def creases(P, N):
    """Sharp folds, each by itself and no two alike: out of the armpits, in the crook of the sleeve, at the waist, from button to button."""
    H = np.zeros(len(P)); tree = BVHTree.FromPolygons(P.tolist(), [p.vertices[:] for p in shell.polygons]); FN = np.array([p.normal[:] for p in shell.polygons])
    def one(at, way, long, deep, wide, bow=0.):
        nonlocal H
        hit, _, f, _ = tree.find_nearest(at); c = np.array(hit); n = FN[f]; t = np.array(way, float); t -= n * (t @ n); t /= np.linalg.norm(t) + 1e-9; b = np.cross(n, t); r = P - c; m = np.nonzero((np.linalg.norm(r, axis=1) < long * 1.1) & (N @ n > -.1) & (abs(r @ n) < .06))[0]
        a = r[m] @ t / long; e = r[m] @ b - bow * long * a * a - .05 * long * np.sin(a * 3.1 + deep * 4000); k = np.clip(1 - abs(a) ** 1.7, 0, 1); w = wide * (.45 + .55 * k)
        new = deep * k * (np.exp(-(abs(e) / w) ** 1.4) - .6 * np.exp(-((e - 1.8 * w) / (1.1 * w)) ** 2)); H[m] = np.where(abs(new) > abs(H[m]), new + .3 * H[m], H[m] + .3 * new)
    j = lambda s: R.uniform(-s, s)
    for s_, sx in (("r", 1), ("l", -1)):
        a, d, long, u, v = armline(s_); pit = np.array((sx * (abs(a[0]) + .012), 0, CHEST[2] - .055))
        for f_ in (1, -1):
            for i in range(6):                                                    # out of the armpit
                q = pit + np.array((-sx * (.028 + R.uniform(0, .05)), f_ * .10, .05 - .034 * i + j(.012))); one(q, (-sx, 0, .9 - .42 * i + j(.25)), R.uniform(.06, .12), R.uniform(.0018, .0038), R.uniform(.006, .010), j(.25))
            for i in range(4): q = a + d * long * (.30 + .10 * i + j(.03)) + np.array((0, f_ * .09, j(.02))); one(q, np.cross(d, (0, f_, 0)) * sx + d * (.55 + j(.4)), R.uniform(.045, .08), R.uniform(.0014, .0030), R.uniform(.006, .009), j(.25))
        for i in range(6): q = a + d * long * (END - .07 - .075 * i + j(.02)) + np.array((0, .05 + j(.05), -.09)); one(q, np.array((0, 1, 0)) + d * j(.6), R.uniform(.04, .07), R.uniform(.0018, .0034), R.uniform(.006, .009), j(.3))
        for i in range(7): q = np.array((sx * (.12 + R.uniform(0, .05)), R.uniform(-.12, .14), HIP + .20 + j(.075))); one(q, (sx, j(.9), j(.75)), R.uniform(.05, .11), R.uniform(.0014, .0032), R.uniform(.007, .012), j(.25))
        for i, h in enumerate(BUTTONS[1:]):
            one(np.array((sx * (.035 + R.uniform(0, .03)), .3, h + j(.012))), (sx, 0, j(.9)), R.uniform(.04, .09), R.uniform(.0007, .0019), R.uniform(.006, .010), j(.25))
        for i in range(5): one(np.array((sx * R.uniform(.02, .13), -.3, HIP + R.uniform(.10, .30))), (sx, 0, j(.9)), R.uniform(.04, .08), R.uniform(.0012, .0026), R.uniform(.005, .009), j(.3))
    return H


H = creases(P, N); calm = np.ones(len(Q))
for k_, w_ in (("band", .006), ("pocket", .008)): calm *= 1 - .65 * smooth(-w_, 0, SEAM[k_][0]) * (SEAM[k_][1] < 0)       # two layers crease less
H *= calm; P += N * H[:, None]
E_ = np.array([e.vertices[:] for e in shell.edges]); cnt = np.bincount(E_.ravel(), minlength=len(P))
def spread(v, n):
    for _ in range(n): t = np.zeros_like(v); np.add.at(t, E_[:, 0], v[E_[:, 1]]); np.add.at(t, E_[:, 1], v[E_[:, 0]]); v = .5 * v + .5 * t / cnt
    return v
FOLD = np.clip((H - spread(H, 40)) / .0011, -1, 1)                               # above nought on a ridge, below in a fold


ROLL = {}
for s in "rl":
    a, d, long, u, v = armline(s); w = np.linspace(0, 2 * math.pi, 72, endpoint=False); t = (P - a) @ d; rel = P - a - t[:, None] * d; rad = np.linalg.norm(rel, axis=1); mine = sleeve & (rad < .12) & (P[:, 0] * (1 if s == "r" else -1) > .1) & (t > .4 * long); phi = np.arctan2(rel @ v, rel @ u) % (2 * math.pi)
    m = mine & (abs(t - (END * long - .012)) < .02); r = np.array([(lambda q: np.percentile(q, 70) if len(q) else np.nan)(rad[m][abs((phi[m] - k + math.pi) % (2 * math.pi) - math.pi) < .14]) for k in w]); ok = ~np.isnan(r); r = np.interp(w, w[ok], r[ok])
    tb = (DP - a) @ d; rb = DP - a - tb[:, None] * d; pb = np.arctan2(rb @ v, rb @ u) % (2 * math.pi); lb = np.linalg.norm(rb, axis=1); mb = (abs(tb - END * long + .015) < .03) & (lb < .12); arm_r = np.array([lb[mb][abs((pb[mb] - k + math.pi) % (2 * math.pi) - math.pi) < .25].max() for k in w])
    for _ in range(9): r = (np.roll(r, 1) + 2 * r + np.roll(r, -1)) / 4
    r = np.maximum(r, arm_r + .010); ROLL[s] = (np.roll(r, 1) + 2 * r + np.roll(r, -1)) / 4
    most = np.interp(phi, np.r_[w, 2 * math.pi], np.r_[ROLL[s], ROLL[s][0]]) - .0015; k = smooth(END * long - .085, END * long - .046, t) * mine; new = np.where(rad > most, rad * (1 - k) + most * k, rad); P += rel * ((new / np.maximum(rad, 1e-6)) - 1)[:, None] * mine[:, None]


def colours(P, pale, fold):
    """Faded blue cotton: paler where it rubs, darker in the folds."""
    f = lambda k, p: np.sin(P[:, 0] * k + p) * np.sin(P[:, 1] * k * 1.13 + p * 2) * np.sin(P[:, 2] * k * .91 + p * 3); wash = .5 * f(17, .4) + .3 * f(41, 1.7) + .2 * f(97, 2.2)
    c = np.array((.118, .178, .256))[None] * (1 + .16 * wash)[:, None]; c *= (1 + .16 * np.clip(fold, 0, 1) - .30 * np.clip(-fold, 0, 1))[:, None]; w = np.clip(pale * (.8 + .5 * wash), 0, .85)[:, None]
    return c * (1 - w) + np.array((.30, .375, .45)) * w, np.full(len(P), .9)


def cotton(name, seams):
    """Weave, too fine to sculpt; and every seam from its smooth distance: a narrow groove, the upper layer's step, one row of stitches."""
    m = kit.fine(name, .0011, .00008); n, l = m.node_tree.nodes, m.node_tree.links
    def do(op, a, b=0., c=0.):
        q = n.new("ShaderNodeMath"); q.operation = op
        for i, v in enumerate((a, b, c)): (l.new(v, q.inputs[i]) if hasattr(v, "is_output") else setattr(q.inputs[i], "default_value", v))
        return q.outputs[0]
    def soft(v, lo, hi): q = n.new("ShaderNodeMapRange"); q.interpolation_type = "SMOOTHSTEP"; l.new(v, q.inputs[0]); q.inputs[1].default_value, q.inputs[2].default_value = lo, hi; return q.outputs[0]
    bell = lambda v, at, w: do("EXPONENT", do("MULTIPLY", do("POWER", do("DIVIDE", do("SUBTRACT", v, at), w), 2.), -1.)); field = lambda a: (lambda q: (setattr(q, "attribute_name", a), q.outputs["Fac"])[1])(n.new("ShaderNodeAttribute"))
    high, dark, pale = None, None, None; add = lambda a, b: b if a is None else do("ADD", a, b); most = lambda a, b: b if a is None else do("MAXIMUM", a, b)
    for k, (up, edge) in seams.items():
        v, on = field("S_" + k), do("SUBTRACT", 1., soft(field("M_" + k), -.0012, .0008)); row = do("MULTIPLY", bell(v, .0045, .00105), on); pale = most(pale, row); h = do("MULTIPLY", row, -.00025)
        if edge: g = do("MULTIPLY", bell(v, 0., .0011), on); dark = most(dark, g); h = do("ADD", h, do("ADD", do("MULTIPLY", g, -.0005), do("MULTIPLY", do("MULTIPLY", soft(v, -.0009, .0009), do("SUBTRACT", 1., soft(v, .006, .03))), do("MULTIPLY", on, up))))
        high = add(high, h)
    old = next(q for q in n if q.type == "BUMP"); b = n.new("ShaderNodeBump"); b.inputs["Distance"].default_value = 1.; l.new(high, b.inputs["Height"]); l.new(b.outputs[0], old.inputs["Normal"])
    col = n[m["nodes"][1]].outputs["Color"]
    def mix(a, rgb, f): q = n.new("ShaderNodeMix"); q.data_type = "RGBA"; l.new(f, q.inputs[0]); l.new(a, q.inputs[6]); q.inputs[7].default_value = (*rgb, 1); return q
    if dark: col = mix(col, (.045, .070, .105), do("MULTIPLY", dark, .62)).outputs[2]
    last = mix(col, (.40, .455, .50), do("MULTIPLY", pale, .36)); m["mixed"] = last.name; l.new(last.outputs[2], n[m["nodes"][0]].inputs["Base Color"]); return m


def finish(me, seams, pale=0., fold=None):
    p, _ = kit.points(me); fold = np.zeros(len(p)) if fold is None else fold; c, r = colours(p, np.broadcast_to(pale, len(p)), fold); kit.paint(me, c, r)
    for k, (v, on) in seams.items():
        for t, w in (("S_", v), ("M_", on)): a = me.attributes.new(t + k, "FLOAT", "POINT"); a.data.foreach_set("value", np.clip(w, -.08, .08).astype(np.float32))
    return me


def turned(me, P, deep=.022, gap=.0042):
    """At the hem the sheet folds round and runs back inside."""
    F = [tuple(p.vertices) for p in me.polygons]; V = [P]; n = len(P); _, N = kit.points(me); ed = np.array([e.vertices[:] for e in me.edges]); near = [[] for _ in range(0)]
    link = {}
    for a, b in ed.tolist(): link.setdefault(a, []).append(b); link.setdefault(b, []).append(a)
    for lo in loops(me):
        if P[lo][:, 2].mean() > HIP + .05: continue                           # collar and rolls close the other openings
        k = len(lo); L = P[lo]; along = np.roll(L, -9, 0) - np.roll(L, 9, 0); along /= np.linalg.norm(along, axis=1, keepdims=True) + 1e-9; nn = N[lo]; back = np.cross(nn, along); inner = np.array([P[link[i]].mean(0) for i in lo]) - L; back *= np.sign((back * inner).sum())
        for _ in range(14): back = (np.roll(back, 1, 0) + back * 2 + np.roll(back, -1, 0)) / 4
        back /= np.linalg.norm(back, axis=1, keepdims=True) + 1e-9; say("turned in", k, "points, spread", round(float((back * inner).sum(1).min() * 1000), 2)); rows = [L - nn * gap * .6 - back * .0008] + [L - nn * gap + back * deep * f for f in (.1, .5, 1.)]
        for r in rows[1:]:
            q = r.copy(); clear(q, .0022); r[:] = q
        ids = [np.array(lo)] + [n + k * i + np.arange(k) for i in range(4)]; n += 4 * k; V += rows
        for a, b in zip(ids, ids[1:]): F += [(int(a[(i + 1) % k]), int(a[i]), int(b[i]), int(b[(i + 1) % k])) for i in range(k)]
    out = bpy.data.meshes.new("shell"); out.from_pydata(np.concatenate(V).tolist(), [], F); out.shade_smooth(); return out


shell.vertices.foreach_set("co", P.astype(np.float32).ravel()); shell.update()
L = loops(shell); neck = min(L, key=lambda l: abs(P[l][:, 2].mean() - NECK[2]) + abs(P[l][:, 0].mean())); NECKLINE = P[neck]
SHEET = put("sheet", shell); SHEET.hide_render = True                       # from 3 m on one layer will do, seen from both sides
whole = turned(shell, P); more = len(whole.vertices) - len(P); x, y, z = Q.T; front = y > .03; S_ = SEAM["pocket"]; edge = lambda v, w: np.exp(-(v / w) ** 2)
worn = .45 * edge(SEAM["rim"][0] + .020, .005) * (S_[0] > -.002) * front + .16 * edge(S_[0], .005) * (S_[1] < 0) + .16 * edge(SEAM["band"][0] - .001, .004) * front + .30 * edge(SEAM["hem"][0] + .008, .005) * (SEAM["hem"][1] < 0) + sum(.38 * edge(np.hypot(x, z - h), .013) for h in BUTTONS) * front + .10 * edge(SEAM["hole"][0], .008) * (SEAM["hole"][1] < 0)
finish(whole, {k: (np.r_[v, np.full(more, .05)], np.r_[on, np.full(more, .05)]) for k, (v, on) in SEAM.items()}, np.r_[worn, np.zeros(more)], np.r_[FOLD, np.full(more, -.3)]); SHELL = BVHTree.FromPolygons([v.co[:] for v in whole.vertices], [p.vertices[:] for p in whole.polygons])


def grid(G, thick, name):
    """A closed flat body from a grid of points (rows, columns, 3)."""
    r, c = G.shape[:2]; f = [(i * c + j, i * c + j + 1, (i + 1) * c + j + 1, (i + 1) * c + j) for i in range(r - 1) for j in range(c - 1)]; m = bpy.data.meshes.new(name); m.from_pydata(G.reshape(-1, 3).tolist(), [], f); m.update(); _, n = kit.points(m); return kit.two_sided(name, m, G.reshape(-1, 3), n.copy(), thick)


LOW = []


def collar():
    mid = NECKLINE.mean(0); ang = np.arctan2(NECKLINE[:, 0] - mid[0], NECKLINE[:, 1] - mid[1]); o = np.argsort(ang); A, B = ang[o], NECKLINE[o]; A = np.r_[A - 2 * math.pi, A, A + 2 * math.pi]; B = np.r_[B, B, B]; w = np.linspace(-math.pi + .0, math.pi, 121)
    gap = .11; w = np.linspace(gap, 2 * math.pi - gap, 121); base = np.c_[[np.interp(w, A + 0, B[:, i]) for i in range(3)]].T
    for _ in range(6): base[1:-1] = (base[:-2] + base[1:-1] * 2 + base[2:]) / 4
    out = np.c_[np.sin(w), np.cos(w), np.zeros(121)]; u = abs(w - math.pi) / (math.pi - gap); G = []             # u: 0 behind, 1 at the points
    stand = .033 - .007 * u ** 3; drop = .043 + .027 * u ** 4.5                    # seven centimetres at the points, and straight edges to them
    rows = []
    room = np.array([(lambda h: .02 if h is None else h)(BODY.ray_cast(Vector(p), Vector(-o_), .06)[3]) for p, o_ in zip(base + np.c_[np.zeros((121, 2)), stand], out)]); inn = np.clip(room - .010, .002, .024)      # the stand leans in till it is a finger from the neck
    for _ in range(25): inn[1:-1] = (inn[:-2] + 2 * inn[1:-1] + inn[2:]) / 4
    for f in (-.25, 0, .3, .6, .85, 1): rows.append(base - out * (inn * max(f, 0) ** .8)[:, None] + np.c_[np.zeros((121, 2)), stand * f] + out * .0012)
    topr = rows[-1]
    for g in (45, 90, 135): rows.append(topr + out * .0026 * (1 - math.cos(math.radians(g))) + np.array((0, 0, 1)) * .0026 * math.sin(math.radians(g)))
    edge = topr + out * .0052; slope = .50 + .25 * u
    side_ = np.c_[np.cos(w), -np.sin(w), np.zeros(121)] * np.sign(math.pi - w)[:, None]
    for f in np.linspace(.12, 1, 11): rows.append(edge + (out * np.sin(slope)[:, None] + np.array((0, 0, -1)) * np.cos(slope)[:, None]) * (drop * f)[:, None] + side_ * (.024 * f * smooth(.55, 1, u))[:, None])
    G = np.array(rows)
    for i in range(6): 
        q = G[i].copy(); clear(q, .0060); G[i] = q
    for _ in range(3):
        for i in range(9, len(G)):
            for j in range(121):
                at, n, _, dist = SHELL.find_nearest(G[i, j]); s = (Vector(G[i, j]) - at).dot(n); need = .0052
                if s < need and dist < .05: G[i, j] += np.array(n) * (need - s)
            for j in range(121):                                                       # and it lies on the cloth, it does not stand away from it
                at, n, _, dist = SHELL.find_nearest(G[i, j]); s = (Vector(G[i, j]) - at).dot(n); need = .0056 + .004 * (1 - abs(i - 14.5) / 5.5) * (1 - .6 * u[j])
                if s > need and dist < .05: G[i, j] -= np.array(n) * (s - need) * .6 * (i - 8) / 11
        G[9:, 1:-1] = (G[9:, :-2] + 2 * G[9:, 1:-1] + G[9:, 2:]) / 4; G[10:-1] = (G[9:-2] + 2 * G[10:-1] + G[11:]) / 4
    for _ in range(4):                                                              # clear of the shirt, and evenly so
        push = np.zeros(G.shape[:2]); way = np.zeros(G.shape)
        for i in range(8, len(G)):
            for j in range(121): at, n, _, dist = SHELL.find_nearest(G[i, j]); s = (Vector(G[i, j]) - at).dot(n); way[i, j] = n; push[i, j] = max(0, .0050 - s) if dist < .05 else 0
        wide = push.copy()
        for k in range(1, 7): wide = np.maximum(wide, np.maximum(np.pad(push, ((0, 0), (k, 0)), "edge")[:, :-k], np.pad(push, ((0, 0), (0, k)), "edge")[:, k:]) * (1 - k / 9))
        for _ in range(10): wide[:, 1:-1] = (wide[:, :-2] + 2 * wide[:, 1:-1] + wide[:, 2:]) / 4
        for _ in range(8): way[8:, 1:-1] = (way[8:, :-2] + 2 * way[8:, 1:-1] + way[8:, 2:]) / 4
        G += way * wide[..., None]
    LOW.append(grid(G[[0, 2, 5, 6, 7, 8, 9, 12, 16, 19]][:, ::-1][:, ::4], .0014, "collar")); m = grid(G[:, ::-1], .0014, "collar"); k = len(G); s = np.linalg.norm(np.diff(G, axis=0), axis=2); d = np.minimum(np.cumsum(np.r_[s, s[-1:] * 0 + 1], 0) * 0 + 1, 1.); away = np.full(G.shape[:2], .05)
    lin = np.linspace(.12, 1, 11); side = np.minimum(np.arange(121), np.arange(121)[::-1])[None] * .0035; away[9:] = np.minimum((1 - lin)[:, None] * drop, side) + .0002; l = away[:, ::-1].ravel(); l = np.r_[l, l]
    fold = np.abs(np.arange(k) - 7)[:, None] * .004 + np.zeros((1, 121)); fold = fold[:, ::-1].ravel(); fold = np.r_[fold, fold]; return finish(m, {"edge": (l, np.full(len(l), -.05))}, .40 * np.exp(-(l / .006) ** 2) + .32 * np.exp(-(fold / .005) ** 2))


def cuff(s):
    """Rolled three times: two steps on the outside, the innermost turn lies against the arm."""
    a, d, long, u, v = armline(s); w = np.linspace(0, 2 * math.pi, 72, endpoint=False); e = u[None] * np.cos(w)[:, None] + v[None] * np.sin(w)[:, None]; 
    r = ROLL[s]
    prof = [(-.020, -.0040), (.006, -.0036), (.0125, -.0020), (.0138, .0004), (.0130, .0026), (.006, .0042), (-.012, .0050), (-.029, .0050), (-.0330, .0044), (-.0336, .0028), (-.040, .0030), (-.0462, .0027), (-.0474, .0014), (-.0465, -.0002)]
    # finer along the roll, with a slant and a few soft dents, for nobody rolls a sleeve evenly
    pr = np.array(prof); tk = np.arange(len(pr)); f = np.linspace(0, len(pr) - 1, 40); pr = np.c_[np.interp(f, tk, pr[:, 0]), np.interp(f, tk, pr[:, 1])]; pr[1:-1] = (pr[:-2] + 2 * pr[1:-1] + pr[2:]) / 4
    ph = 1.1 if s == "r" else 3.; rows, dents = [], []
    for i, (l, h) in enumerate(pr):
        outer = smooth(-.001, .002, h); ll = l + outer * (.005 * np.sin(w + ph) + .0022 * np.sin(3 * w + ph * 2)); q_ = np.sin(4 * w + l * 130 + ph + 1.6 * np.sin(2 * w + ph)); q2 = np.sin(9 * w - l * 210 + 2 * np.sin(3 * w)); hh = h + outer * (.0016 * (1 - 2 * abs(q_) ** .6) + .0009 * (1 - 2 * abs(q2) ** .7)); dents.append(.7 * (1 - 2 * abs(q_) ** .6) * outer); rows.append(a + d * (END * long + ll)[:, None] + e * (r + hh)[:, None])
    G = np.array(rows); n = len(G)
    for i in range(3): q = G[i].copy(); clear(q, .0028); G[i] = q
    def ring(G):
        n, k = G.shape[:2]; mm = bpy.data.meshes.new("cuff"); mm.from_pydata(G.reshape(-1, 3).tolist(), [], [(i * k + j, i * k + (j + 1) % k, (i + 1) * k + (j + 1) % k, (i + 1) * k + j) for i in range(n - 1) for j in range(k)]); mm.update(); p = max(mm.polygons, key=lambda p: np.linalg.norm(np.array(p.center) - a - d * ((np.array(p.center) - a) @ d))); c = np.array(p.center); ax = a + d * ((c - a) @ d)
        if np.array(p.normal) @ (c - ax) < 0: mm.flip_normals()
        return mm
    mm = ring(G); LOW.append(ring(G[[0, 4, 7, 9, 11, 14, 19, 23, 25, 27, 32, 35, 37, 39]][:, ::2])); LOW[-1].shade_smooth()
    mm.shade_smooth(); l = np.repeat(pr[:, 0], 72); up = np.repeat(np.arange(40), 72); seam = np.where(up < 27, l + .0332, .05); rub = .42 * np.exp(-((l - .0125) / .006) ** 2) * (up > 5) + .50 * np.exp(-((l + .0325) / .004) ** 2) * (up > 16) + .35 * np.exp(-((l + .0465) / .004) ** 2)
    return finish(mm, {"edge": (np.where(up > 16, seam, .05), np.full(len(l), -.05))}, rub + .06, np.concatenate(dents))


def buttons():
    out = []
    for i in range(6):
        h = BUTTONS[i]; o = Vector((0.0, .6, h)); hit, n, _, _ = SHELL.ray_cast(o, Vector((0, -1, 0)))
        if hit is None: continue
        t = n.to_track_quat("Z", "Y").to_matrix(); rings = [[hit + t @ Vector((r * math.cos(k * math.pi / 8), r * math.sin(k * math.pi / 8), q)) for k in range(16)] for r, q in ((.0052, -.0005), (.0056, .0012), (.0052, .0022), (.0040, .0021), (.0034, .0014), (.0008, .0014))]; m = kit.solid(rings); m.update(); p, _ = kit.points(m); kit.paint(m, np.tile((.42, .37, .29), (len(p), 1)) * np.where(np.arange(len(p)) >= 80, .45, 1)[:, None], np.full(len(p), .35)); out.append(m)
    say(len(out), "buttons"); return out


C, U = collar(), [cuff("r"), cuff("l")]; B = buttons();
for m in [C, *B, LOW[0]]:                                      # a closed body turned inside out looks right in Blender and is a hole in the game
    b = bmesh.new(); b.from_mesh(m); full = b.calc_volume(signed=True); b.free(); assert full > 0, (m.name, full)
cot, rim_ = cotton("cotton", KIND), cotton("rim", {"edge": (0, 0)}); fines = []
for m in [whole, C, *U]: m.materials.clear(); m.materials.append(cot if m is whole else rim_); fines.append(put(m.name, m))
horn = kit.fine("horn", .002, .00003)
for m in B: m.materials.append(horn); fines.append(put("button", m))


def made(name, counts, size, bits):
    parts = [kit.thin(fines[0] if bits else SHEET, "t", counts[0])] + [kit.thin(put("l", m), "t", c) if c else put("l", m.copy()) for m, c in zip(LOW, counts[1:])] + ([put("b", b.copy()) for b in B] if bits else [])
    for o in parts: o.data.materials.clear()
    for o in [o for o in bpy.data.objects if o.name.startswith("l") and o not in parts and o.data.users and o.type == "MESH" and o.data in LOW]: bpy.data.objects.remove(o)
    # baked with the pieces apart, so that none is mistaken for its neighbour
    apart = lambda me, k: (me.transform(Matrix.Translation((0, 2. * k, 0))), me.update())
    for k, q in enumerate(parts): apart(q.data, min(k, 4))
    for k, f in enumerate(fines): apart(f.data, min(k, 4))
    kit.only(parts[-1], *parts[1:-1], parts[0]); bpy.ops.object.join(); o = bpy.context.view_layer.objects.active; o.name = o.data.name = name; bpy.ops.object.transform_apply()
    for q in list(o.data.color_attributes): o.data.color_attributes.remove(q)
    for q in [a.name for a in o.data.attributes if a.name[:2] in ("S_", "M_")]: o.data.attributes.remove(o.data.attributes[q])
    o.data.set_sharp_from_angle(angle=math.radians(58)); kit.unwrap(o, 58, .003); use = fines if bits else fines[:4]; kit.dress(o, use, size, name, out=.0025 if bits else .006, reach=.006 if bits else .014, tilt=.2, two=True)
    for k, f in enumerate(fines): apart(f.data, -min(k, 4))
    p, _ = kit.points(o.data); piece = np.round((p[:, 1] - .03) / 2.); p[:, 1] -= 2. * piece; o.data.vertices.foreach_set("co", p.astype(np.float32).ravel()); o.data.update()
    if "draft" in sys.argv: fit.weigh(o, arm, D); return o
    p, _ = kit.points(o.data); lap = lambda q: (smooth(HIP + .045 - BELLY, HIP - .055 - BELLY / 3, q[:, 2]) * smooth(.045, .085, q[:, 1]) * (abs(q[:, 0]) < .24), smooth(-.07, .07, q[:, 0]))
    fit.weigh(o, arm, D, smooth(HIP + .10 - BELLY * 5 / 3, HIP - BELLY, p[:, 2]) * .9 + .1, 30 if bits else 6, lap, piece > 0); fit.ease(o, arm, D); return o


if "look" in sys.argv and "rough" in sys.argv: near = None
else:
    near = made("Work_Shirt", (7700, 0, 0, 0), 512 if kit.QUICK else 1024, True); fit.export(f"shirt-{WHO}", arm, near); DRAFT = "draft" in sys.argv
    if not DRAFT: fit.through(near, arm, D)
    if not kit.QUICK and not DRAFT: low = made("Work_Shirt_3m", (1080, 180, 110, 110), 512, False); fit.export(f"shirt-{WHO}-3m", arm, low); fit.through(low, arm, D); low.hide_render = True
    for f in fines: f.hide_render = True
