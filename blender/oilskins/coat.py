"""A heavy oilskin coat hung by the loop in its collar on an iron hook. Wall at y = 0, the coat hangs before it towards +y,
the origin is where the hook goes into the wall. The coat is laid out as somebody would wear it, cut open down the front, and then
really hung up: Blender's cloth lets it fall. Seams, patches and wear are drawn where they were on the coat before it fell.
Cloth never falls the same way twice, so the fall we liked is kept in hung.npz; `again` hangs it up anew, `drape` shows only that."""
import sys, pathlib
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
from kit import *
from land import mix, smooth
from sculpt import Clay, _skin, cut, join, keep, melt, noise3
from face import bump
from dress import g, ridge
V = lambda *a: np.array(a, float)
NECK, HEM = 1.440, .385          # heights on the wearer
BEND = float(os.environ.get('BEND', 1.0))
CLASPS = (1.335, 1.175)
TENS, HEMS = float(os.environ.get('TENS', 22)), float(os.environ.get('HEMS', 0))
HANG = V(0, .070, -.012)         # where the loop lies on the hook
SLEEVE = [(.150, -.012, 1.352), (.215, -.016, 1.270), (.330, -.010, 1.060), (.446, .016, .795), (.462, .020, .760)]


def cutting(step):
    """The coat as a thin sheet, worn by nobody: points, quads."""
    s = Clay((-.52, -.24, HEM - .05), (.52, .26, 1.56), step); x, y, z = s.x, s.y, s.z; ax = np.abs(x)
    zs = [.36, .70, 1.00, 1.18, 1.30, 1.37, 1.42, 1.47, 1.56]; w = np.interp(z, zs, [.310, .285, .262, .254, .232, .165, .098, .088, .096]); d = np.interp(z, zs, [.190, .172, .158, .154, .138, .110, .092, .084, .092]); body = (np.hypot(x / w, (y + .006) / d) - 1) * np.minimum(w, d)
    arm = None
    for m in (-1, 1): a = s.limb([(m * a_, b_, c_) for a_, b_, c_ in SLEEVE], [.098, .100, .094, .086, .085]); arm = a if arm is None else np.minimum(arm, a)
    f = melt(body, arm, .030); P, Q = _skin(f); P = s.lo + P * s.step; return P, Q


def flat_at(P):
    """How far a point is along a sleeve, 0 shoulder .. 1 cuff, and how near the sleeve it is."""
    A = np.array(SLEEVE); q = np.c_[np.abs(P[:, 0]), P[:, 1], P[:, 2]]; long = np.r_[0, np.cumsum(np.linalg.norm(np.diff(A, axis=0), axis=1))]; best, at = np.full(len(P), 9.), np.zeros(len(P))
    for i in range(len(A) - 1): d = A[i + 1] - A[i]; t = np.clip((q - A[i]) @ d / (d @ d), 0, 1); r = np.linalg.norm(q - A[i] - t[:, None] * d, axis=1); at = np.where(r < best, long[i] + t * np.linalg.norm(d), at); best = np.minimum(best, r)
    return at, best, long[-1]


def lay_out(step):
    """Cut clean along the hem, the collar, the cuffs and down the front."""
    P, Q = cutting(step); me = bpy.data.meshes.new("cut"); me.from_pydata(P.tolist(), [], Q.tolist()); bm = bmesh.new(); bm.from_mesh(me)
    def slice_(at, way, faces=None, clear=True):
        geom = bm.verts[:] + bm.edges[:] + bm.faces[:] if faces is None else list({x for f in faces for x in (*f.verts, *f.edges)}) + faces
        return bmesh.ops.bisect_plane(bm, geom=geom, plane_co=at, plane_no=way, dist=step * .22, clear_outer=clear)["geom_cut"]
    slice_((0, 0, HEM), (0, 0, -1)); slice_((0, 0, 1.522), (0, .10, 1))
    for m in (-1, 1):
        a, b_ = Vector((m * SLEEVE[2][0], *SLEEVE[2][1:])), Vector((m * SLEEVE[3][0], *SLEEVE[3][1:])); slice_(b_, (b_ - a).normalized(), [f for f in bm.faces if m * f.calc_center_median().x > .325])
    cut_ = [e for e in slice_((.012, 0, 0), (1, 0, 0), [f for f in bm.faces if f.calc_center_median().y > .02 and abs(f.calc_center_median().x) < .1], False) if isinstance(e, bmesh.types.BMEdge)]
    bmesh.ops.split_edges(bm, edges=cut_); loose = [v for v in bm.verts if not v.link_faces]; bmesh.ops.delete(bm, geom=loose, context="VERTS")
    # Which side of the front a point belongs to, since both edges now lie on one line.
    bm.verts.index_update(); P = np.array([v.co for v in bm.verts]); right = np.array([np.mean([f.calc_center_median().x for f in v.link_faces]) < .012 for v in bm.verts]); Q = [[v.index for v in f.verts] for f in bm.faces]; bm.free(); bpy.data.meshes.remove(me); return P, Q, right


def hang(step, frames):
    P, Q, right = lay_out(step); n = len(P); say("cloth", n, "points"); me = bpy.data.meshes.new("cloth")
    # The front edges lap over one another by a hand's width: the wearer's left one (-x) lies outside.
    R = P.copy(); front = (P[:, 1] > .02) & (P[:, 2] < 1.45); lap = front * right * np.exp(-np.maximum(.012 - P[:, 0], 0) / .06); S = P.copy(); S[:, 0] += .050 * lap; S[:, 1] += .020 * lap
    # Two of its clasps are done up, or it would slide off to one side: threads that pull a point of the one edge to one of the other.
    side = front & ~right; pick = lambda who, at: int(np.where(who, np.linalg.norm(P - V(at[0], P[:, 1].max() * 0, at[1]) * 1 - np.c_[P[:, 0] * 0, P[:, 1], P[:, 0] * 0], axis=1), 9).argmin()); sew = [(pick(front & right, (-.030, h)), pick(side, (.024, h))) for h in CLASPS]
    me.from_pydata(S.tolist(), sew, Q); me.update(); o = put("cloth", me)
    a = me.attributes.new("rest", "FLOAT_VECTOR", "POINT"); a.data.foreach_set("vector", R.astype(np.float32).ravel())
    # Move it so the nape is at the hook. What holds it: a few points at the nape of the neck.
    nape = V(0, -.092, 1.470); move = HANG + V(0, -.020, -.030) - nape; me.vertices.foreach_set("co", (S + move + V(0, .030, 0)).ravel()); me.update()
    pin = o.vertex_groups.new(name="pin"); held = np.nonzero((np.abs(R[:, 0]) < .042) & (R[:, 1] < -.05) & (np.abs(R[:, 2] - nape[2]) < step * .6))[0]; pin.add([int(i) for i in held], 1.0, "REPLACE"); say("held by", len(held))
    stiff = o.vertex_groups.new(name="stiff"); z = R[:, 2]; at, near, long = flat_at(R); w = np.clip(.12 + .75 * smooth(1.415, 1.45, z) + .5 * np.exp(-np.abs(R[:, 0] - .012) / .03) * (R[:, 1] > .02) + HEMS * smooth(HEM + .05, HEM + .01, z), 0, 1)
    for i in range(n): stiff.add([i], float(w[i]), "REPLACE")
    c = o.modifiers.new("c", "CLOTH"); k = c.settings; k.quality, k.mass, k.air_damping = 8, .40, 1.0
    k.tension_stiffness = k.compression_stiffness = TENS; k.shear_stiffness = 9; k.bending_stiffness = BEND; k.bending_stiffness_max = BEND * 7; k.vertex_group_bending = "stiff"; k.tension_damping = k.compression_damping = 8; k.shear_damping = 5; k.bending_damping = 1.5
    k.use_sewing_springs, k.sewing_force_max = True, 12; k.vertex_group_mass = "pin"; k.pin_stiffness = 1; q = c.collision_settings; q.use_self_collision, q.self_distance_min, q.distance_min, q.collision_quality = True, .0055, .006, 4; q.self_friction = 4
    # The wall, and a hook the collar may lie against.
    bpy.ops.mesh.primitive_plane_add(size=4, location=(0, 0, 0), rotation=(math.radians(-90), 0, 0)); wall = bpy.context.object; wall.modifiers.new("c", "COLLISION"); wall.collision.thickness_outer = .004; wall.collision.cloth_friction = 6
    s = bpy.context.scene; s.frame_start, s.frame_end = 1, frames; c.point_cache.frame_start, c.point_cache.frame_end = 1, frames
    for f, much in ((1, 2.), (int(frames * .35), 2.), (int(frames * .6), 5.), (int(frames * .8), 9.)): k.air_damping = much; k.keyframe_insert("air_damping", frame=f)
    # It is hung up crooked and swings a little before it is still.
    for f in range(1, frames + 1):
        s.frame_set(f)
    e = o.evaluated_get(bpy.context.evaluated_depsgraph_get()); X = np.empty(n * 3); e.data.vertices.foreach_get("co", X); X = X.reshape(-1, 3); bpy.data.objects.remove(wall); bpy.data.objects.remove(o); say("hung: x %.2f..%.2f y %.2f..%.2f z %.2f..%.2f" % (*np.stack([X.min(0), X.max(0)], 1).ravel(),))
    return X, R, Q


OILED, THICK = V(.385, .215, .040), .0034
ALLCLASPS = (1.335, 1.175, 1.010, .845, .680)


def box(p, lo, hi): return np.maximum(np.maximum(lo[0] - p[0], p[0] - hi[0]), np.maximum(lo[1] - p[1], p[1] - hi[1]))


def relief(R):
    """Everything sewn on or worn into the coat, by where it was before the coat fell: how high it stands, and what is where."""
    x, y, z = R.T; ax = np.abs(x); at, near, long = flat_at(R); G = lambda size, seed: g(R, size, seed)[:, 0]; h, w = np.zeros(len(R)), {}
    turn = np.arctan2(x, y + .006); front = y > .02; sleeve = smooth(.215, .235, ax) * smooth(.14, .11, near) * (at > .07); left = front & (x > .012 - 1e-6)
    stitch, seam = np.zeros(len(R)), np.zeros(len(R)); wob = .0018 * G(.05, 41)
    def sewn(d, on=1., rows=(.0050,), high=.0016):   # an edge of cloth laid on: a step at d = 0, its threads a little inside
        nonlocal h, stitch, seam
        h = h + high * smooth(.0012, -.0012, d) * on; seam = np.maximum(seam, np.exp(-((d - .0014) / .0016) ** 2) * on)
        for r in rows: stitch = np.maximum(stitch, np.exp(-((d + r) / .0011) ** 2) * on); h = h - .0009 * np.exp(-((d + r) / .0022) ** 2) * on
        h = h + .0007 * np.sin((x + z * 1.3 + y) * 2 * np.pi / .019 + G(.04, 5) * 3) * np.exp(-((d + .006) / .010) ** 2) * on   # the threads draw the cloth together
    body = 1 - sleeve
    sewn(-(z - (1.205 + .012 * np.cos(turn * 2) + .10 * np.maximum(ax - .17, 0)) + wob), smooth(.215, .16, at * (ax > .2)), (.0050, .0110), .0026)      # the second layer over the shoulders
    sewn(np.where(front & ~left, -.056 - x - wob, 1.), 1. * (z < 1.445), (.0045, .0100), .0020)                                                   # the flap down the front
    sewn(np.where(left, x - .060 - wob, 1.), 1. * (z < 1.445), (.0045,), .0012)
    sewn(-(HEM + .042 - z) * -1. + wob, body * (z < .6), (.0045,), .0012); sewn(-(at - (long - .098)) + wob, sleeve, (.0045, .0095), .0018)          # turned-up hem and cuffs
    for d, on in ((y + .006 + wob, body * (z < 1.2) * (ax > .15)), (np.where(at > .05, R[:, 1] + .012 + wob, 9), sleeve * (np.abs(z) < 9) * smooth(1.32, 1.28, z)), (at - .062 + wob, (ax > .15) * (near < .13) * (z < 1.21))):   # felled seams
        h = h + .0014 * smooth(.0075, .0060, np.abs(d)) * on; seam = np.maximum(seam, np.exp(-((np.abs(d) - .0075) / .0014) ** 2) * on * .8); stitch = np.maximum(stitch, np.exp(-((np.abs(d) - .0045) / .0010) ** 2) * on)
    for m in (-1, 1):   # pockets with a flap; the one on the right has lost its corner
        q = (m * x + (.012 if m > 0 else 0), z); P_ = box(q, (.108, .640), (.250, .835)); on = front * 1.; sewn(P_ + wob, on, (.0045,), .0018); fl = box(q, (.100, .800), (.258, .868)) + .012 * (m < 0) * bump(q[0] - .245, .02) * bump(q[1] - .80, .03); sewn(fl + wob, on, (.0045,), .0030)
    col = z - 1.448 + wob; sewn(-col, np.ones(len(R)), (.0040,), .0010)
    # Mended: an elbow, and a tear low on the left front closed with a sailor's stitches.
    e = np.hypot((at - .330) / .078, (R[:, 1] + .070) / .062) - 1 + .07 * G(.05, 77); elbow = e * .065; onE = (x < 0) * sleeve * (R[:, 1] < .03); sewn(np.where(onE > .5, elbow, 1.), 1., (.0050,), .0022); w["patch"] = smooth(.001, -.001, np.where(onE > .5, elbow, 1.))
    tx, tz = x - .165 - .35 * (z - .545), z - .545; line = tx + .004 * np.sin(z * 120); tear = np.exp(-(line / .0022) ** 2) * smooth(.052, .044, np.abs(tz)) * front; cross = (np.exp(-(((tz + tx * .35 + .5) % .0095 - .00475) / .0011) ** 2) * smooth(.0085, .0070, np.abs(tx)) * smooth(.052, .046, np.abs(tz))) * front * (x > .05); h = h + .0016 * np.exp(-(np.abs(line) - .003) ** 2 / .0022 ** 2) * smooth(.055, .044, np.abs(tz)) * front * (x > .05) - .0012 * tear + .0015 * cross; w["tear"], w["cross"] = tear * (x > .05), cross
    # Waxed cloth breaks where it bends, in sharp short lines.
    cr = lambda size, seed: np.maximum(1 - np.abs(G(size, seed)) * 5.5, 0) * smooth(-.35, .35, G(size * 2.6, seed + 1)); crack = np.maximum(cr(.060, 51), .75 * cr(.027, 53)); arms = 1 + 1.0 * sleeve * bump(at - .33, .12); h = h + .0013 * cr(.075, 61) * arms + .0006 * cr(.034, 63) * arms + .0016 * G(.050, 55) + .0005 * G(.016, 57)
    w.update(crack=crack, stitch=stitch * smooth(-.35, .1, np.sin((x * .9 + z + y * .8) * 2 * np.pi / .0072)), seam=seam, sleeve=sleeve, at=at, long=long, G=G); return h, w


def outside(R, w, N):
    x, y, z = R.T[:, :, None]; q = lambda k: w[k][:, None]; G = lambda a, b: w["G"](a, b)[:, None]; c = OILED * (1 + .13 * G(.12, 1) + .09 * G(.020, 2) + .05 * G(.006, 3)); r = .43 + .05 * G(.05, 4)
    stain = smooth(.10, .75, G(.09, 19) + .45 * G(.030, 20)); c = mix(c, c * V(.50, .44, .46), stain * .62); r = r + .08 * stain
    sun = smooth(1.18, 1.36, z) * smooth(-.4, .4, G(.07, 23)); c = mix(c, V(.43, .275, .085) * (1 + .1 * G(.01, 24)), sun * .38); r = mix(r, .60, sun * .5)
    hands = np.clip(np.exp(-((x - .03) / .055) ** 2) * (y > .02) * smooth(.60, .75, z) * smooth(1.44, 1.35, z) * .8 + smooth(w["long"] - .20, w["long"] - .06, q("at")) * q("sleeve") + .9 * np.exp(-((np.abs(x) - .18) / .07) ** 2 - ((z - .835) / .035) ** 2) * (y > .02), 0, 1); c = mix(c, V(.105, .062, .026) * (1 + .2 * G(.012, 26)), hands * smooth(-.6, .5, G(.045, 25)) * .55); r = mix(r, .36, hands * .5)
    c = mix(c, V(.115, .064, .022), q("crack") * smooth(-.2, .5, G(.11, 27)) * .55); r = mix(r, .80, q("crack") * .5)
    c = mix(c, V(.150, .078, .036) * (1 + .16 * G(.012, 28) + .1 * G(.05, 29)), q("patch") * .92); r = mix(r, .62, q("patch"))
    c = c * (1 - .52 * q("seam")); c = mix(c, V(.42, .345, .215), q("stitch") * .62); c = mix(c, V(.055, .034, .018), q("tear") * .8); c = mix(c, V(.46, .40, .29), np.clip(q("cross"), 0, 1) * .85); r = mix(r, .85, np.clip(q("stitch") + q("cross"), 0, 1) * .8)
    d = z - HEM - .115 - .035 * G(.10, 31) - .012 * G(.03, 32); low = 1 - q("sleeve"); wet = smooth(.02, -.10, d) * low; c = mix(c, c * V(.48, .46, .50), wet * .65); line = (np.exp(-(d / .0035) ** 2) + .55 * np.exp(-((d + .034) / .0025) ** 2)) * smooth(-.35, .35, G(.028, 33)) * low; bloom = smooth(-.05, -.004, d) * (d < 0) * smooth(0, .6, G(.018, 34) + .4 * G(.05, 36)) * low; salt = np.clip(line + .4 * bloom, 0, 1); c = mix(c, V(.47, .43, .35), salt * .42); r = mix(r, .92, np.clip(salt + wet * .3, 0, 1))
    return c, r[:, 0]


def inside(R, w):
    x, y, z = R.T[:, :, None]; G = lambda a, b: w["G"](a, b)[:, None]; c = V(.205, .160, .092) * (1 + .12 * G(.09, 71) + .10 * G(.006, 72)) * (1 + .07 * np.sin(z * 2 * np.pi / .0042)); c = mix(c, c * V(.45, .42, .42), smooth(0, .7, G(.08, 73)) * .5); c = c * (1 - .4 * w["seam"][:, None]); r = np.full_like(x, .94)
    a = np.arctan2(x, y); cord = V(.082, .050, .028) * (.80 + .35 * np.sin(a * 150)) * (1 + .2 * G(.03, 74)); up = smooth(1.442, 1.446, z); return mix(c, cord, up), r[:, 0]


def sheet_of(X, R, Q, levels):
    me = bpy.data.meshes.new("s"); me.from_pydata(X.tolist(), [], Q); a = me.attributes.new("rest", "FLOAT_VECTOR", "POINT"); a.data.foreach_set("vector", R.astype(np.float32).ravel()); o = put("s", me)
    m = o.modifiers.new("s", "SUBSURF"); m.levels = m.render_levels = levels; e = bpy.data.meshes.new_from_object(o.evaluated_get(bpy.context.evaluated_depsgraph_get())); bpy.data.objects.remove(o); P, N = points(e); r = np.empty(len(P) * 3, np.float32); e.attributes["rest"].data.foreach_get("vector", r); return e, P, N, r.reshape(-1, 3).astype(float)


def hook_parts(small=False, rounder=False):
    """A forged hook on an oval plate."""
    made, k, iron = [], 5 if small else 16 if rounder else 8, (V(.034, .029, .026), .62)
    hook = [(0, -.002, 0), (0, .022, -.002), (0, .046, -.010), (0, .070, -.014), (0, .090, -.004), (0, .098, .016), (0, .096, .032)]; thick = [.0058, .0056, .0052, .0050, .0050, .0046, .0040]
    if rounder:   # the same bend in more steps, for the hook that hangs alone
        t = np.linspace(0, 6, 31); q = np.array(hook); at = np.clip(t.astype(int), 0, 5); w = (t - at)[:, None]; p = [q[np.clip(at + i, 0, 6)] for i in (-1, 0, 1, 2)]; hook = [tuple(v) for v in .5 * (2 * p[1] + (p[2] - p[0]) * w + (2 * p[0] - 5 * p[1] + 4 * p[2] - p[3]) * w ** 2 + (3 * p[1] - p[0] - 3 * p[2] + p[3]) * w ** 3)]; thick = list(np.interp(t, range(7), thick))
    made.append((tube(hook if not small else hook[::2], thick if not small else .0052, k, up=(1, 0, 0)), *iron))
    plate = [[(math.cos(a) * .017 * f, y, .004 + math.sin(a) * .034 * f) for a in np.linspace(0, 2 * math.pi, 8 if small else 40 if rounder else 20, endpoint=False)] for f, y in ((1, -.001), (1, .0030), (.88, .0046))]; made.append((solid(plate), *iron))
    if not small:
        ball = [[(math.cos(a) * r, .0955 + math.sin(a) * r, .034 + h) for a in np.linspace(0, 2 * math.pi, 20 if rounder else 9, endpoint=False)] for r, h in (((.003, -.0062), (.0066, -.003), (.0074, 0), (.0062, .0038), (.002, .0064)) if not rounder else [(.0074 * math.cos(b), .0074 * math.sin(b)) for b in np.linspace(-1.35, 1.35, 9)])]; made.append((solid(ball), *iron)); made += [(solid([[(math.cos(a) * r, y, z + math.sin(a) * r) for a in np.linspace(0, 2 * math.pi, 8, endpoint=False)] for r, y in ((.0042, .003), (.0040, .0058), (.0022, .0068))]), *iron) for z in (-.021, .029)]
    return made


def rusty(made):
    out = []
    for me, c, r in made:
        p, _ = points(me); paint(me, c * (1 + .22 * g(p, .006, 5) + .15 * g(p, .02, 6)) + V(.075, .030, .010) * smooth(.1, .6, g(p, .009, 7)) * .6, r + .14 * g(p, .008, 8)[:, 0]); out.append(me)
    return out


def hook(): return rusty(hook_parts())


def bits(X, R, N, side, small=False):
    """Clasps, the loop, the hook: (mesh, colour, roughness) each."""
    made = []
    brass, strap = (V(.105, .078, .036), .48), (V(.090, .056, .030), .80)
    def frame(who, a, b):
        d = np.linalg.norm((R - V(a, 0, b)) * V(1, 0, 1), axis=1) + 9 * ~who; i = d.argsort()[:12]; c, n = X[i].mean(0), N[i].mean(0); n /= np.linalg.norm(n); j = (np.linalg.norm((R - V(a, 0, b + .03)) * V(1, 0, 1), axis=1) + 9 * ~who).argsort()[:12]; up = X[j].mean(0) - c; up -= n * (up @ n); up /= np.linalg.norm(up); return c, np.cross(up, n) * -1, up, n
    if not small:
        for z in ALLCLASPS:
            c, ex, up, n = frame(side["right"], -.024, z); s_ = 1 if (frame(side["right"], -.046, z)[0] - c) @ ex > 0 else -1; ex = ex * s_; at = lambda a, b, h: c + ex * a + up * b + n * (h * 1.15 + .0040)
            made.append((tube([at(-.020, 0, .0010), at(.020, 0, .0010)], .0085, 8, flat=.22, up=n), *strap)); made.append((tube([at(-.022, -.0085, .0032), at(-.022, .0085, .0032), at(-.036, .0065, .0038), at(-.040, 0, .0042), at(-.036, -.0065, .0038)], .0018, 5, True), *brass)); made += [(tube([at(a, 0, .0020), at(a, 0, .0042)], .0032, 6), *brass) for a in (-.011, .013)]
            if z not in CLASPS: c, ex, up, n = frame(side["left"], .046, z); made.append((tube([c + n * .003 - up * .010, c + n * .0055 - up * .004, c + n * .0075 + up * .004, c + n * .0035 + up * .010], .0022, 5, up=ex), *brass))
    made += hook_parts(small)
    if not small:
        ends = [X[(np.linalg.norm(R - V(m * .034, R[:, 1].min() * 0 - .088, 1.462), axis=1)).argmin()] for m in (-1, 1)]; a, b = ends; made.append((tube([a - V(0, .002, .012), a, a * .45 + V(0, .072, -.004) * .55, V(0, .070, -.0065), b * .45 + V(0, .072, -.004) * .55, b, b - V(0, .002, .012)], .0042, 6, flat=.40, up=(0, 1, 0)), *strap))
    return rusty(made)


if __name__ == "__main__":
    fresh(); arg = lambda k, d: next((a[len(k) + 1:] for a in sys.argv if a.startswith(k + "=")), d); hung = pathlib.Path(os.environ.get("HUNG", HERE / "hung.npz")); step = float(arg("step", .025))
    if hung.exists() and "again" not in sys.argv: z = np.load(hung); X, R, Q = z["X"].astype(float), z["R"].astype(float), [[i for i in q if i >= 0] for q in z["Q"].tolist()]
    else:
        X, R, Q = hang(step, int(arg("frames", 110))); most = max(map(len, Q)); np.savez_compressed(hung, X=X.astype(np.float32), R=R.astype(np.float32), Q=np.array([list(q) + [-1] * (most - len(q)) for q in Q], np.int32))
    if "drape" in sys.argv:
        me = bpy.data.meshes.new("t"); me.from_pydata(X.tolist(), [], Q); me.shade_smooth(); o = put("t", me); m = o.modifiers.new("s", "SUBSURF"); m.render_levels = 1; m = o.modifiers.new("t", "SOLIDIFY"); m.thickness = .003
        mat = bpy.data.materials.new("m"); mat.use_nodes = True; b = next(x for x in mat.node_tree.nodes if x.type == "BSDF_PRINCIPLED"); b.inputs["Base Color"].default_value, b.inputs["Roughness"].default_value = (.40, .21, .035, 1), .45; me.materials.append(mat)
        day(wall=0., floor=-1.35); shot("cloth-front", (.25, 2.9, -.45), (0, 0, -.63), 60, (640, 1000)); shot("cloth-side", (2.0, 1.8, -.3), (0, 0, -.63), 60, (640, 1000)); sys.exit()
    me, P, N, Rf = sheet_of(X, R, Q, 2 if QUICK else 3); h, w = relief(Rf); P = P + N * h[:, None]; me.vertices.foreach_set("co", P.ravel()); me.update(); _, N = points(me); say("sheet", len(P), "points")
    ci, ri = inside(Rf, w); co, ro = outside(Rf, w, N); full = two_sided("Coat_fine", me, P, N, THICK); paint(full, np.r_[co, ci], np.r_[ro, ri]); oil = fine("oiled", .0008, .00007); full.materials.append(oil); A = put("Coat_fine", full); say("fine", triangles(full))
    fr = R[:, 1] > .02; side = dict(left=fr & (R[:, 0] >= .012 - 1e-6), right=fr & (R[:, 0] < .012 + 1e-6)); sub = lambda me_, p, n: (p, n)
    side = dict(left=(Rf[:, 1] > .02) & (Rf[:, 0] > .012), right=(Rf[:, 1] > .02) & (Rf[:, 0] < .012)); B = join_all("bits_fine", bits(P, Rf, N, side)); B.data.materials.clear(); B.data.materials.append(oil); say("bits", triangles(B.data))
    H = -.62; views = lambda tag: (shot(f"coat-1-front{tag}", (.55, 2.75, -.40), (0, 0, H), 60, (700, 1000)), shot(f"coat-2-left{tag}", (-1.75, 2.1, -.10), (0, .05, H), 60, (700, 1000)), shot(f"coat-3-right{tag}", (2.45, .95, -.75), (0, .08, H), 60, (700, 1000)))
    if "look" in sys.argv: day(wall=0., floor=-1.42); views(""); shot("coat-close", (.35, 1.1, .02), (0, .08, -.24), 60, (900, 900)); sys.exit()
    sheet = put("sheet", me); small = thin(sheet, "small", 6350); p, n = points(small.data); body = two_sided("near", small.data, p, n, THICK); more = [m.copy() for m in [B.data]]; C = join_all("OilskinCoat", [body, *more]); unwrap(C, 66, .003)
    for q in list(C.data.color_attributes): C.data.color_attributes.remove(q)
    dress(C, [A, B], 512 if QUICK else 1024, "OilskinCoat", out=.0045, reach=.012); far = thin(sheet, "far", 900); F = join_all("OilskinCoat_Far", [far.data.copy(), *bits(P, Rf, N, side, True)]); unwrap(F, 70, .006)
    for q in list(F.data.color_attributes): F.data.color_attributes.remove(q)
    dress(F, [A, B], 256 if QUICK else 512, "OilskinCoat_Far", normal=False, out=.012, reach=.035, two=True)
    for o in bpy.context.scene.objects: o.hide_render = o is not C
    export("oilskin-coat", C); export("oilskin-coat-far", F); day(wall=0., floor=-1.42); views(""); shot("coat-close", (.35, 1.1, .02), (0, .08, -.24), 60, (900, 900)); C.hide_render, F.hide_render = True, False; shot("coat-far", (.55, 2.75, -.40), (0, 0, H), 60, (700, 1000))
