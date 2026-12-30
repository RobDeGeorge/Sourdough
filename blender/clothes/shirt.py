"""A plain work shirt with rolled sleeves, cut for one person at a time.

    python blender/clothes/shirt.py sailor [quick] [again]      # again: use the folds of last time (shirt-<who>.npz)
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
        for k in np.linspace(.16, END + .12, 22): m = near & (abs(t - k * long) < .015); r = np.percentile(rad[m], 92) + .016 + .004 * k; off = np.array((0, 0, -.004)); rr.append([a + d * k * long + off + (u * math.cos(w) + v * math.sin(w)) * r for w in np.linspace(0, 2 * math.pi, 40, endpoint=False)])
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
    k.tension_stiffness = k.compression_stiffness = 14; k.shear_stiffness, k.bending_stiffness = 6, .35; k.tension_damping = k.compression_damping = k.shear_damping = 8; k.bending_damping = .6; k.shrink_min = -.03 + .018 * WIDE; k.vertex_group_mass = "pin"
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

# ---- seams, band, pocket: told from where a point was before the cloth fell
x, y, z = Q.T; front = y > .03; far = np.full(len(Q), 1.)
line = far.copy(); up = np.zeros(len(Q))
band = np.where(front, x, 1.); up += .0022 * smooth(-.0175, -.0150, band) * (1 - smooth(.0150, .0175, band)); line = np.minimum(line, np.minimum(abs(band - .0165), abs(band + .0165)))
hole = np.where(z > CHEST[2] - .10, abs(x) - (J["upper_r"][0] - .004 + .034 * smooth(CHEST[2] + .055, CHEST[2] - .045, z)), -1.); sleeve = hole > 0
line = np.minimum(line, abs(hole)); up += .0010 * smooth(-.012, -.001, hole) * (1 - smooth(-.0005, .002, hole))
yoke = np.where(~sleeve & ~front, z - (NECK[2] - .115), 1.); line = np.minimum(line, abs(yoke)); up += .0009 * smooth(-.001, .001, yoke) * (1 - smooth(.004, .02, yoke)) * (yoke < .5)
side = np.where(~sleeve & (abs(x) > .09), y - .035, 1.); line = np.minimum(line, abs(side))
hem = z - tail(x, y) - HEM; line = np.minimum(line, np.where(~sleeve, abs(hem - .012), 1.)); up += np.where(~sleeve, .0010 * (1 - smooth(.011, .0135, hem)), 0)
pw, ph, px, pz = .046, .055, -.087, CHEST[2] + .004; ax, az = abs(x - px), z - pz; pocket = np.where(front & ~sleeve, np.maximum(np.maximum(ax - pw, az - ph), -az - ph - .012 * (1 - ax / pw)), 1.)
up += .0019 * (1 - smooth(-.0015, .0012, pocket)); line = np.minimum(line, abs(pocket)); flap = np.where(pocket < 0, abs(az - ph + .022), 1.); line = np.minimum(line, flap)
P += N * up[:, None]


ROLL = {}
for s in "rl":
    a, d, long, u, v = armline(s); w = np.linspace(0, 2 * math.pi, 72, endpoint=False); t = (P - a) @ d; rel = P - a - t[:, None] * d; rad = np.linalg.norm(rel, axis=1); mine = sleeve & (rad < .12) & (P[:, 0] * (1 if s == "r" else -1) > .1) & (t > .4 * long); phi = np.arctan2(rel @ v, rel @ u) % (2 * math.pi)
    m = mine & (abs(t - (END * long - .012)) < .02); r = np.array([(lambda q: np.percentile(q, 70) if len(q) else np.nan)(rad[m][abs((phi[m] - k + math.pi) % (2 * math.pi) - math.pi) < .14]) for k in w]); ok = ~np.isnan(r); r = np.interp(w, w[ok], r[ok])
    tb = (DP - a) @ d; rb = DP - a - tb[:, None] * d; pb = np.arctan2(rb @ v, rb @ u) % (2 * math.pi); lb = np.linalg.norm(rb, axis=1); mb = (abs(tb - END * long + .015) < .03) & (lb < .12); arm_r = np.array([lb[mb][abs((pb[mb] - k + math.pi) % (2 * math.pi) - math.pi) < .25].max() for k in w])
    for _ in range(9): r = (np.roll(r, 1) + 2 * r + np.roll(r, -1)) / 4
    r = np.maximum(r, arm_r + .010); ROLL[s] = (np.roll(r, 1) + 2 * r + np.roll(r, -1)) / 4
    most = np.interp(phi, np.r_[w, 2 * math.pi], np.r_[ROLL[s], ROLL[s][0]]) - .0015; k = smooth(END * long - .085, END * long - .046, t) * mine; new = np.where(rad > most, rad * (1 - k) + most * k, rad); P += rel * ((new / np.maximum(rad, 1e-6)) - 1)[:, None] * mine[:, None]


def colours(P, line, near=0.):
    """Faded blue cotton: paler where it rubs, darker in the seams."""
    f = lambda k, p: np.sin(P[:, 0] * k + p) * np.sin(P[:, 1] * k * 1.13 + p * 2) * np.sin(P[:, 2] * k * .91 + p * 3); wash = .5 * f(17, .4) + .3 * f(41, 1.7) + .2 * f(97, 2.2)
    c = np.array((.128, .190, .270))[None] * (1 + .13 * wash)[:, None]; pale = np.array((.27, .345, .42)); w = .55 * np.exp(-((line - .0045) / .0035) ** 2) + near; w = np.clip(w * (.75 + .5 * wash), 0, .8)[:, None]; c = c * (1 - w) + pale * w; c *= (1 - .38 * np.exp(-(line / .0016) ** 2))[:, None]
    return c, np.full(len(P), .88)


def cotton(name):
    """Weave, too fine to sculpt, and two rows of stitching beside every seam."""
    m = kit.fine(name, .0011, .00010); n, l = m.node_tree.nodes, m.node_tree.links; a = n.new("ShaderNodeAttribute"); a.attribute_name = "Line"; r = n.new("ShaderNodeValToRGB"); r.color_ramp.interpolation = "EASE"; e = r.color_ramp.elements; e[0].position, e[0].color = 0, (0, 0, 0, 1); e[1].position, e[1].color = 1, (.6,) * 3 + (1,)
    for at, h in ((.10, .55), (.18, .7), (.24, .25), (.30, .7), (.48, .7), (.55, .25), (.62, .7)): q = e.new(at); q.color = (h, h, h, 1)
    k = n.new("ShaderNodeMath"); k.operation = "MULTIPLY"; k.inputs[1].default_value = 100; l.new(a.outputs["Fac"], k.inputs[0]); l.new(k.outputs[0], r.inputs[0]); old = next(q for q in n if q.type == "BUMP"); b = n.new("ShaderNodeBump"); b.inputs["Distance"].default_value = .0011; l.new(r.outputs[0], b.inputs["Height"]); l.new(b.outputs[0], old.inputs["Normal"]); return m


def finish(me, line, near=0.):
    p, _ = kit.points(me); c, r = colours(p, line, near); kit.paint(me, c, r); a = me.attributes.new("Line", "FLOAT", "POINT"); a.data.foreach_set("value", np.minimum(line, .05).astype(np.float32)); return me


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
whole = turned(shell, P); line = np.r_[line, np.full(len(whole.vertices) - len(line), .05)]; finish(whole, line); SHELL = BVHTree.FromPolygons([v.co[:] for v in whole.vertices], [p.vertices[:] for p in whole.polygons])


def grid(G, thick, name):
    """A closed flat body from a grid of points (rows, columns, 3)."""
    r, c = G.shape[:2]; f = [(i * c + j, i * c + j + 1, (i + 1) * c + j + 1, (i + 1) * c + j) for i in range(r - 1) for j in range(c - 1)]; m = bpy.data.meshes.new(name); m.from_pydata(G.reshape(-1, 3).tolist(), [], f); m.update(); _, n = kit.points(m); return kit.two_sided(name, m, G.reshape(-1, 3), n.copy(), thick)


LOW = []


def collar():
    mid = NECKLINE.mean(0); ang = np.arctan2(NECKLINE[:, 0] - mid[0], NECKLINE[:, 1] - mid[1]); o = np.argsort(ang); A, B = ang[o], NECKLINE[o]; A = np.r_[A - 2 * math.pi, A, A + 2 * math.pi]; B = np.r_[B, B, B]; w = np.linspace(-math.pi + .0, math.pi, 121)
    gap = .11; w = np.linspace(gap, 2 * math.pi - gap, 121); base = np.c_[[np.interp(w, A + 0, B[:, i]) for i in range(3)]].T
    for _ in range(6): base[1:-1] = (base[:-2] + base[1:-1] * 2 + base[2:]) / 4
    out = np.c_[np.sin(w), np.cos(w), np.zeros(121)]; u = abs(w - math.pi) / (math.pi - gap); G = []             # u: 0 behind, 1 at the points
    stand = .031 - .010 * u ** 3; drop = .046 + .030 * smooth(.62, 1, u) ** 1.3; lean = .10 - .30 * smooth(.3, 1, u)
    rows = []
    for f in (-.25, 0, .3, .6, .85, 1): rows.append(base + np.c_[out[:, 0] * -stand * f * .10, out[:, 1] * -stand * f * (.10 + 0 * lean), stand * f] + out * .0012)
    topr = rows[-1]
    for g in (45, 90, 135): rows.append(topr + out * (.0042 * (1 - math.cos(math.radians(g))))[..., None] if False else topr + out * .0042 * (1 - math.cos(math.radians(g))) + np.array((0, 0, 1)) * .0042 * math.sin(math.radians(g)))
    edge = topr + out * .0084; slope = .42 + .30 * u
    side_ = np.c_[np.cos(w), -np.sin(w), np.zeros(121)] * np.sign(math.pi - w)[:, None]
    for f in np.linspace(.12, 1, 11): rows.append(edge + (out * np.sin(slope)[:, None] + np.array((0, 0, -1)) * np.cos(slope)[:, None]) * (drop * f)[:, None] + side_ * (.010 * f * smooth(.75, 1, u))[:, None])
    G = np.array(rows)
    for i in range(6): 
        q = G[i].copy(); clear(q, .0060); G[i] = q
    for _ in range(3):
        for i in range(9, len(G)):
            for j in range(121):
                at, n, _, dist = SHELL.find_nearest(G[i, j]); s = (Vector(G[i, j]) - at).dot(n); need = .0078
                if s < need and dist < .05: G[i, j] += np.array(n) * (need - s)
            for j in range(121):                                                       # and it lies on the cloth, it does not stand away from it
                at, n, _, dist = SHELL.find_nearest(G[i, j]); s = (Vector(G[i, j]) - at).dot(n); need = .0082 + .005 * (1 - abs(i - 14.5) / 5.5) * (1 - .6 * u[j])
                if s > need and dist < .05: G[i, j] -= np.array(n) * (s - need) * .6 * (i - 8) / 11
        G[9:, 1:-1] = (G[9:, :-2] + 2 * G[9:, 1:-1] + G[9:, 2:]) / 4; G[10:-1] = (G[9:-2] + 2 * G[10:-1] + G[11:]) / 4
    for _ in range(4):                                                              # clear of the shirt, and evenly so
        push = np.zeros(G.shape[:2]); way = np.zeros(G.shape)
        for i in range(8, len(G)):
            for j in range(121): at, n, _, dist = SHELL.find_nearest(G[i, j]); s = (Vector(G[i, j]) - at).dot(n); way[i, j] = n; push[i, j] = max(0, .0072 - s) if dist < .05 else 0
        wide = push.copy()
        for k in range(1, 7): wide = np.maximum(wide, np.maximum(np.pad(push, ((0, 0), (k, 0)), "edge")[:, :-k], np.pad(push, ((0, 0), (0, k)), "edge")[:, k:]) * (1 - k / 9))
        for _ in range(10): wide[:, 1:-1] = (wide[:, :-2] + 2 * wide[:, 1:-1] + wide[:, 2:]) / 4
        for _ in range(8): way[8:, 1:-1] = (way[8:, :-2] + 2 * way[8:, 1:-1] + way[8:, 2:]) / 4
        G += way * wide[..., None]
    LOW.append(grid(G[[0, 2, 5, 6, 7, 8, 9, 12, 16, 19]][:, ::-1][:, ::4], .0024, "collar")); m = grid(G[:, ::-1], .0024, "collar"); k = len(G); s = np.linalg.norm(np.diff(G, axis=0), axis=2); d = np.minimum(np.cumsum(np.r_[s, s[-1:] * 0 + 1], 0) * 0 + 1, 1.); away = np.full(G.shape[:2], .05)
    lin = np.linspace(.12, 1, 11); away[9:] = np.minimum((1 - lin)[:, None] * drop, np.minimum(np.arange(121), np.arange(121)[::-1])[None] * .0035) + .0002; l = away[:, ::-1].ravel(); return finish(m, np.r_[l, l], .10)


def cuff(s):
    """Rolled three times: two steps on the outside, the innermost turn lies against the arm."""
    a, d, long, u, v = armline(s); w = np.linspace(0, 2 * math.pi, 72, endpoint=False); e = u[None] * np.cos(w)[:, None] + v[None] * np.sin(w)[:, None]; 
    r = ROLL[s]
    prof = [(-.020, -.0046), (.004, -.0044), (.0115, -.0028), (.0138, .0012), (.0125, .0052), (.004, .0075), (-.012, .0080), (-.027, .0078), (-.0325, .0066), (-.0335, .0048), (-.040, .0052), (-.046, .0045), (-.0475, .0022), (-.0465, -.0002)]
    # finer along the roll, with a slant and a few soft dents, for nobody rolls a sleeve evenly
    pr = np.array(prof); tk = np.arange(len(pr)); f = np.linspace(0, len(pr) - 1, 40); pr = np.c_[np.interp(f, tk, pr[:, 0]), np.interp(f, tk, pr[:, 1])]; pr[1:-1] = (pr[:-2] + 2 * pr[1:-1] + pr[2:]) / 4
    ph = 1.1 if s == "r" else 3.; rows = []
    for i, (l, h) in enumerate(pr):
        outer = smooth(.0, .004, h); ll = l + outer * (.004 * np.sin(w + ph) + .0016 * np.sin(3 * w + ph * 2)); hh = h + outer * .0011 * (np.sin(5 * w + l * 90 + ph) + .7 * np.sin(8 * w - l * 140)); rows.append(a + d * (END * long + ll)[:, None] + e * (r + hh)[:, None])
    G = np.array(rows); n = len(G)
    for i in range(3): q = G[i].copy(); clear(q, .0028); G[i] = q
    def ring(G):
        n, k = G.shape[:2]; mm = bpy.data.meshes.new("cuff"); mm.from_pydata(G.reshape(-1, 3).tolist(), [], [(i * k + j, i * k + (j + 1) % k, (i + 1) * k + (j + 1) % k, (i + 1) * k + j) for i in range(n - 1) for j in range(k)]); mm.update(); p = max(mm.polygons, key=lambda p: np.linalg.norm(np.array(p.center) - a - d * ((np.array(p.center) - a) @ d))); c = np.array(p.center); ax = a + d * ((c - a) @ d)
        if np.array(p.normal) @ (c - ax) < 0: mm.flip_normals()
        return mm
    mm = ring(G); LOW.append(ring(G[[0, 4, 7, 9, 11, 14, 19, 23, 25, 27, 32, 35, 37, 39]][:, ::2])); LOW[-1].shade_smooth()
    mm.shade_smooth(); l = np.minimum(abs(pr[:, 0] + .0335), np.where(np.arange(40) > 26, abs(pr[:, 0] + .0465), 1)); return finish(mm, np.repeat(l + .0012, 72), .22)


def buttons():
    out = []
    for i in range(6):
        h = NECK[2] - .072 - i * .078 - (.0 if i else 0); o = Vector((0.0, .6, h)); hit, n, _, _ = SHELL.ray_cast(o, Vector((0, -1, 0)))
        if hit is None: continue
        t = n.to_track_quat("Z", "Y").to_matrix(); rings = [[hit + t @ Vector((r * math.cos(k * math.pi / 8), r * math.sin(k * math.pi / 8), q)) for k in range(16)] for r, q in ((.0052, -.0005), (.0056, .0012), (.0052, .0022), (.0040, .0021), (.0034, .0014), (.0008, .0014))]; m = kit.solid(rings); m.update(); p, _ = kit.points(m); kit.paint(m, np.tile((.42, .37, .29), (len(p), 1)) * np.where(np.arange(len(p)) >= 80, .45, 1)[:, None], np.full(len(p), .35)); out.append(m)
    say(len(out), "buttons"); return out


C, U = collar(), [cuff("r"), cuff("l")]; B = buttons();
for m in [C, *B, LOW[0]]:                                      # a closed body turned inside out looks right in Blender and is a hole in the game
    b = bmesh.new(); b.from_mesh(m); full = b.calc_volume(signed=True); b.free(); assert full > 0, (m.name, full)
cot = cotton("cotton"); fines = []
for m in [whole, C, *U]: m.materials.clear(); m.materials.append(cot); fines.append(put(m.name, m))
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
    for q in ("Line",):
        if q in o.data.attributes: o.data.attributes.remove(o.data.attributes[q])
    o.data.set_sharp_from_angle(angle=math.radians(58)); kit.unwrap(o, 58, .003); use = fines if bits else fines[:4]; kit.dress(o, use, size, name, out=.0025 if bits else .006, reach=.006 if bits else .014, tilt=.2, two=True)
    for k, f in enumerate(fines): apart(f.data, -min(k, 4))
    p, _ = kit.points(o.data); piece = np.round((p[:, 1] - .03) / 2.); p[:, 1] -= 2. * piece; o.data.vertices.foreach_set("co", p.astype(np.float32).ravel()); o.data.update()
    p, _ = kit.points(o.data); lap = lambda q: (smooth(HIP + .045 - BELLY, HIP - .055 - BELLY / 3, q[:, 2]) * smooth(.045, .085, q[:, 1]) * (abs(q[:, 0]) < .24), smooth(-.07, .07, q[:, 0]))
    fit.weigh(o, arm, D, smooth(HIP + .10 - BELLY * 5 / 3, HIP - BELLY, p[:, 2]) * .9 + .1, 30 if bits else 6, lap, piece > 0); fit.ease(o, arm, D); return o


if "look" in sys.argv and "rough" in sys.argv: near = None
else:
    near = made("Work_Shirt", (7700, 0, 0, 0), 512 if kit.QUICK else 1024, True); fit.export(f"shirt-{WHO}", arm, near); fit.through(near, arm, D)
    if not kit.QUICK: low = made("Work_Shirt_3m", (1080, 180, 110, 110), 512, False); fit.export(f"shirt-{WHO}-3m", arm, low); fit.through(low, arm, D); low.hide_render = True
    for f in fines: f.hide_render = True
