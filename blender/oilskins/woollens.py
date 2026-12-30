"""Woollens for the hooks beside the oilskins: a gansey, a long scarf, a knitted cap; and the iron hook on its own. Wall at y = 0, they
hang before it towards +y, the origin is where the hook goes into the wall. The scarf is hung by Blender's cloth, the gansey and the cap are posed, and the knitting is
drawn where it was before they fell. The falls we liked are kept in hung-*.npz.

    python blender/oilskins/woollens.py gansey|scarf|cap|hook [quick] [drape|look] [again]
"""
import sys, pathlib
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
from kit import *
from land import mix, smooth
from sculpt import Clay, _skin, melt, noise3
from face import bump
from dress import g, ridge
from tops import cable
import coat, kit
from mathutils.kdtree import KDTree
V = lambda *a: np.array(a, float)
kit.OUT = pathlib.Path(os.environ.get("OUT", HERE.parents[1] / "assets_src/models/woollens")); kit.LOOK = pathlib.Path(os.environ.get("LOOK", kit.OUT / "pictures"))
HOOK = V(0, .072, -.006)                      # the top of the iron where things lie on it
ARM = np.array([(.150, -.005, 1.325), (.215, -.005, 1.245), (.330, .000, 1.050), (.440, .008, .830), (.455, .010, .800)]); LONG = .660


def fall(P, Q, held, frames, tension, bend, mass=.35, calm=(2., 2., 5., 9.), grip=8.):
    """Let a sheet fall until it hangs still. `held` stays where it is."""
    me = bpy.data.meshes.new("c"); me.from_pydata(P.tolist(), [], Q); me.update(); o = put("c", me); v = o.vertex_groups.new(name="pin"); v.add([int(i) for i in held], 1., "REPLACE"); m = o.modifiers.new("c", "CLOTH"); k = m.settings
    k.quality, k.mass = 8, mass; k.tension_stiffness = k.compression_stiffness = tension; k.shear_stiffness = tension * .3; k.bending_stiffness = bend; k.tension_damping = k.compression_damping = 8; k.shear_damping, k.bending_damping = 5, 1.; k.vertex_group_mass, k.pin_stiffness = "pin", 1
    q = m.collision_settings; q.use_self_collision, q.self_distance_min, q.distance_min, q.collision_quality, q.self_friction = True, .0065, .006, 4, 6
    for f, much in zip((1, int(frames * .4), int(frames * .65), int(frames * .85)), calm): k.air_damping = much; k.keyframe_insert("air_damping", frame=f)
    bpy.ops.mesh.primitive_plane_add(size=4, rotation=(math.radians(-90), 0, 0)); wall = bpy.context.object; wall.modifiers.new("c", "COLLISION"); wall.collision.thickness_outer = .005; wall.collision.cloth_friction = grip
    s = bpy.context.scene; s.frame_start, s.frame_end = 1, frames; m.point_cache.frame_start, m.point_cache.frame_end = 1, frames
    for f in range(1, frames + 1): s.frame_set(f)
    e = o.evaluated_get(bpy.context.evaluated_depsgraph_get()); X = np.empty(len(P) * 3); e.data.vertices.foreach_get("co", X); X = X.reshape(-1, 3); bpy.data.objects.remove(wall); bpy.data.objects.remove(o); s.frame_set(1); say("hung", X.min(0).round(2), X.max(0).round(2)); return X


def along(P):
    q = np.c_[np.abs(P[:, 0]), P[:, 1:]]; long = np.r_[0, np.cumsum(np.linalg.norm(np.diff(ARM, axis=0), axis=1))]; best, at = np.full(len(P), 9.), np.zeros(len(P))
    for i in range(len(ARM) - 1): d = ARM[i + 1] - ARM[i]; t = np.clip((q - ARM[i]) @ d / (d @ d), 0, 1); r = np.linalg.norm(q - ARM[i] - t[:, None] * d, axis=1); at = np.where(r < best, long[i] + t * np.linalg.norm(d), at); best = np.minimum(best, r)
    return at, best, long[3]


def gansey_cut(step=.022):
    s = Clay((-.52, -.20, .66), (.52, .20, 1.50), step); x, y, z = s.x, s.y, s.z; zs = [.66, .74, .80, 1.00, 1.18, 1.29, 1.355, 1.395, 1.44, 1.50]; w = np.interp(z, zs, [.222, .222, .252, .256, .250, .222, .150, .092, .084, .084]); d = np.interp(z, zs, [.118, .118, .134, .136, .130, .112, .096, .084, .080, .080]); b = (np.hypot(x / w, y / d) - 1) * np.minimum(w, d); arm = None
    for m in (-1, 1): a = s.limb([(m * a_, b_, c_) for a_, b_, c_ in ARM], [.086, .086, .076, .056, .052]); arm = a if arm is None else np.minimum(arm, a)
    P, Q = _skin(melt(b, arm, .030)); P = s.lo + P * s.step; me = bpy.data.meshes.new("cut"); me.from_pydata(P.tolist(), [], Q.tolist()); bm = bmesh.new(); bm.from_mesh(me)
    def slice_(at, way, faces=None): bmesh.ops.bisect_plane(bm, geom=bm.verts[:] + bm.edges[:] + bm.faces[:] if faces is None else list({q for f in faces for q in (*f.verts, *f.edges)}) + faces, plane_co=at, plane_no=way, dist=step * .22, clear_outer=True)
    slice_((0, 0, .715), (0, 0, -1)); slice_((0, 0, 1.432), (0, -.10, 1))
    for m in (-1, 1): a, b_ = Vector((m * ARM[2][0], *ARM[2][1:])), Vector((m * ARM[3][0], *ARM[3][1:])); slice_(b_, (b_ - a).normalized(), [f for f in bm.faces if m * f.calc_center_median().x > .33])
    bmesh.ops.delete(bm, geom=[v for v in bm.verts if not v.link_faces], context="VERTS"); bm.verts.index_update(); R = np.array([v.co for v in bm.verts]); Q = [[v.index for v in f.verts] for f in bm.faces]; bm.free(); return R, Q


def gansey_hang():
    """Posed by hand: dropped freely, the chest always falls into one deep fold and hides its cables. The neckband lies over the hook and
    gives way on both sides, the shoulders droop, folds run down from the hook, the front stays broad, the sleeves hang before the sides."""
    R, Q = gansey_cut(.017); top = R[(np.abs(R[:, 0]) < .03) & (R[:, 1] < 0)][:, 2].max(); at, near, long = along(R); m = np.sign(R[:, 0]); ax = np.abs(R[:, 0]); z = R[:, 2]; line = np.interp(z, [.78, .95, 1.05, 1.20, 1.32], [.330, .282, .262, .232, .185]); arm = smooth(-.012, .030, ax - line); hang = arm * smooth(.0, .20, at); G = lambda size, k: g(R, size, k)[:, 0]; front = smooth(-.02, .06, R[:, 1]); P = R.copy()
    # sleeves: turned down about the shoulder, one more than the other, bent a little at the elbow, and brought forward
    turn = np.radians(np.where(m > 0, 15, 15)) * hang + np.radians(np.where(m > 0, -5, 7)) * smooth(.28, .42, at) * arm; dx, dz = ax - .165, z - 1.31; P[:, 0] = m * (.165 + dx * np.cos(turn) + dz * np.sin(turn)); P[:, 2] = 1.31 + dz * np.cos(turn) - dx * np.sin(turn)
    squash = .50; P[:, 1] = P[:, 1] * squash * (1 - .15 * arm) + .092 * smooth(.06, .28, at) * arm; crush = arm * np.exp(-((at - .36) / .09) ** 2); P[:, 2] += crush * .005 * np.sin(at * 2 * np.pi / .052 + 2 * m); P[:, 1] += crush * .006 * np.sin(at * 2 * np.pi / .052 + 1 + 9 * P[:, 0])
    P = P - V(0, -.080 * squash, top); ax = np.abs(P[:, 0]); low = smooth(-.03, -.45, P[:, 2]); neck = smooth(-.13, -.03, P[:, 2]); P[:, 2] -= (.52 * (np.sqrt(ax ** 2 + .025 ** 2) - .025)) * smooth(-.85, -.05, P[:, 2]) + neck * (.55 * (np.sqrt(ax ** 2 + .012 ** 2) - .012) + .040 * front); P[:, 0] *= .80 + .07 * low - .16 * neck
    # folds fan out from the hook; the deepest pass beside the chest, not through it
    phi = np.arctan2(P[:, 0], .06 - P[:, 2]); down = smooth(-.03, -.22, P[:, 2]); fan = np.sin(phi * 11 + .5 + .5 * np.sin(P[:, 2] * 7)) * .55 + np.sin(phi * 19 + 2 + 5 * P[:, 2]) * .28 + G(.09, 41) * .5; body = 1 - .75 * arm
    P[:, 1] += (.017 * fan * down * body * (.7 + .5 * low) + .020 * np.cos(np.clip(P[:, 0] / .22, -1, 1) * np.pi / 2) * down * front) * (.35 + .65 * front); P[:, 0] += .010 * np.sin(P[:, 2] * 6 + .5) * low + .006 * G(.07, 42) * down; P[:, 1] += .009 * G(.055, 43) * down; P[:, 2] += .010 * np.sin(P[:, 0] * 17 + 1) * smooth(-.45, -.70, P[:, 2]) + .006 * G(.06, 44) * down
    P[:, 0] += .030 * P[:, 2]; P = P + HOOK + V(0, .004, 0); y = P[:, 1]; P[:, 1] = np.where(y < .030, .008 + .022 * np.exp(np.minimum(y - .030, 0) / .022), y); edge = np.array([(q[i - 1], q[i]) for q in Q for i in range(len(q))]); deg = np.bincount(edge.ravel(), minlength=len(P))[:, None]
    for _ in range(14): away = np.stack([np.bincount(edge[:, 0], P[edge[:, 1], k], len(P)) + np.bincount(edge[:, 1], P[edge[:, 0], k], len(P)) for k in range(3)], 1) / np.maximum(deg, 1); P = P + .5 * (away - P)      # nothing woollen has a sharp crease
    nape = (np.abs(R[:, 0]) < .014) & (R[:, 1] < -.05) & (R[:, 2] > top - .008); P = P + (HOOK + V(0, .004, .005) - P[nape].mean(0)) * (1, 1, 1); P[:, 1] = np.maximum(P[:, 1], .007)      # smoothing lowered it: back onto the iron
    say("hung", P.min(0).round(2), P.max(0).round(2)); return P, R, Q


def plumb(X, L):
    """It was still swinging: bring the middle of each end back under the hook, folds and all."""
    X = X.copy()
    for side, y0, lean in ((1, .112, .030), (-1, .046, -.022)):
        on = L * side >= 0; ls = np.unique(np.round(L[on], 4)); mid = np.array([X[on & (np.abs(L - l) < .002)].mean(0) for l in ls]); far = np.abs(ls); q = np.abs(L[on]); o = np.argsort(far); k = smooth(.0, .16, q); near = lambda i: np.interp(q, far[o], mid[o, i])
        X[on, 0] += (lean * (q / .9) + .006 * np.sin(q * 9) - near(0)) * k; X[on, 1] += (y0 - .010 * q - near(1)) * k
    low = X[:, 1] < .030; X[low, 1] = .008 + .022 * np.exp((X[low, 1] - .030) / .022); return X


def scarf_hang(n=17, long=1.78, wide=.27):
    """A strip thrown over the hook, gathered where it lies on the iron, one end longer than the other."""
    m = int(long / (wide / (n - 1))); u, v = np.meshgrid(np.linspace(-.5, .5, n), np.linspace(-.44, .56, m), indexing="ij"); u, v = u.ravel(), v.ravel(); R = np.c_[u * wide, np.zeros(len(u)), v * long]; L = v * long; far = smooth(.0, .34, np.abs(L))
    fold = .013 * np.sin(u * 2 * np.pi * 1.6 + .9) * (1 - .80 * far); x = u * (.045 + (.205 - .045) * far) + .014 * np.sign(L) * far; r = .030; a = np.clip(L / r, -np.pi / 2, np.pi / 2); y = .072 + r * np.sin(a) + np.abs(fold) * np.sign(L) * (np.abs(L) > r) + .012 * far * np.sign(L); z = HOOK[2] + r * np.cos(a) - r - np.maximum(np.abs(L) - r * np.pi / 2, 0) + np.abs(fold) * (np.abs(L) <= r * 1.6)
    ij = lambda i, j: i * m + j; Q = [[ij(i, j), ij(i, j + 1), ij(i + 1, j + 1), ij(i + 1, j)] for i in range(n - 1) for j in range(m - 1)]; held = np.nonzero(np.abs(L) < .022)[0]; return plumb(fall(np.c_[x, y, z], Q, held, 75, 14, .8, .3, (6., 5., 4., 4.)), L), R, Q


def cap_hang(na=72, ns=38):
    """A limp round cap over the ball of the hook, slumped to one side, its folded edge wavy. Shaped, not dropped: cloth this small crumples
    past knowing. R: angle and how far from the crown."""
    a, s = np.linspace(-np.pi, np.pi, na, endpoint=False), np.linspace(0, .245, ns); A, S = [q.ravel() for q in np.meshgrid(a, s[1:], indexing="ij")]; A, S = np.r_[A, 0], np.r_[S, 0]; t = S / .245; n = lambda q, k: g(np.c_[np.sin(A) * .1, np.cos(A) * .1, S], q, k)[:, 0]
    f = np.clip(S / .150, 0, 1) * np.pi / 2; r = np.sin(f) ** .90; down = .086 * (1 - np.cos(f) ** .95) + np.maximum(S - .150, 0) * .95
    pleat = ((ridge(A * 2.5 + .6 + 2.2 * t + n(.12, 3) * .8) - .35) * .013 * np.sin(np.clip(t * 1.25, 0, 1) * np.pi) + (ridge(A * 1.5 - .5) - .35) * .009 * smooth(.45, 1, t)) * smooth(.06, .30, t); x, y = (.106 * r - pleat * .6) * np.sin(A), ((.056 + .010 * t) * r - pleat) * np.cos(A)
    z = -down + .006 * np.sin(A * 2 + .8) * smooth(.6, 1, t) + .006 * np.sin(A * 3 + 2) * smooth(.5, 1, t); x, y, z = x + n(.07, 9) * .008 * r, y + n(.06, 8) * .007 * r, z + n(.06, 7) * .006 * r
    # it hangs from a point beside the middle: the rest of the crown sinks over to the left and sags, the edge follows half way
    at = V(.040, 0, -.010); x, z = x - at[0], z - at[2]; w = np.radians(20 - 9 * smooth(.45, 1, t)); x, z = x * np.cos(w) + z * np.sin(w) * .8, z * np.cos(w) + x * np.sin(w); x = x - .012 * smooth(.2, .9, t); z = z - .012 * np.exp(-((x + .055) / .035) ** 2) * smooth(.35, .05, t); ball = V(0, .0955, .034); P = np.c_[x, y, z] + ball + V(0, -.006, .0205)
    for _ in range(3): d = P - ball; q = np.linalg.norm(d, axis=1); far = np.maximum(q, .0245 * smooth(.046, .018, q) + q * (1 - smooth(.046, .018, q))); on = d[:, 2] > -.016; P = np.where(on[:, None], ball + d * (far / np.maximum(q, 1e-6))[:, None], P)
    k = ns - 1; ij = lambda i, j: (i % na) * k + j; Q = [[ij(i, j), ij(i, j + 1), ij(i + 1, j + 1), ij(i + 1, j)] for i in range(na) for j in range(k - 1)] + [[len(P) - 1, ij(i, 0), ij(i + 1, 0)] for i in range(na)]; P[:, 1] = np.maximum(P[:, 1], .008); return P, np.c_[np.sin(A) * S, np.cos(A) * S, S], Q


def hung(what):
    f = pathlib.Path(os.environ.get("HUNG", HERE)) / f"hung-{what}.npz"; have = dict(np.load(f)) if f.exists() else {}
    if what + "X" not in have or "again" in sys.argv:
        X, R, Q = dict(gansey=gansey_hang, scarf=scarf_hang, cap=cap_hang)[what](); most = max(map(len, Q)); have.update({what + "X": X.astype(np.float32), what + "R": R.astype(np.float32), what + "Q": np.array([list(q) + [-1] * (most - len(q)) for q in Q], np.int32)}); np.savez_compressed(f, **have)
    return have[what + "X"].astype(float), have[what + "R"].astype(float), [[i for i in q if i >= 0] for q in have[what + "Q"].tolist()]


def wool(R, base, seed, G):
    """Yarn is never one colour: fibres, washed-out places, felted ones."""
    c = base * (1 + .16 * G(.10, seed) + .13 * G(.022, seed + 1) + .12 * G(.005, seed + 2)); return c


def gansey(R):
    x, y, z = R.T; at, near, long = along(R); G = lambda s, k: g(R, s, k)[:, 0]; C = lambda s, k: g(R, s, k); arm = smooth(-.005, .005, np.abs(x) - np.interp(z, [.78, .95, 1.05, 1.20, 1.32], [.330, .282, .262, .232, .185])) * smooth(.12, .095, near) * (at > .07); m = np.sign(x)
    turn = np.arctan2(x / .25, y / .134); i = np.clip(np.searchsorted([0., .103, .329, .575], at) - 1, 0, 3); d = ARM[i + 1] - ARM[i]; d = d / np.linalg.norm(d, axis=1)[:, None]; q = np.c_[np.abs(x), y, z] - ARM[i]; side = np.cross(d, V(0, 1, 0)); side /= np.linalg.norm(side, axis=1)[:, None]; round_ = np.arctan2((q * side).sum(1), (q * np.cross(side, d)).sum(1))
    col = np.where(arm > .5, round_ * .068, turn * .195); row = np.where(arm > .5, -at, z); show = np.ones(len(R)); h = .0022 * G(.045, 5) + .0010 * G(.016, 6)
    face = np.where(np.abs(turn) < np.pi / 2, turn, np.sign(turn) * (np.pi - np.abs(turn))) * .195; ax = np.abs(face); chest = (1 - arm) * smooth(1.045, 1.052, z) * smooth(1.385, 1.365, z); f = sum(cable(ax - u, z, .026, .064) for u in (0., .074, .148)); ditch = sum(np.exp(-((np.abs(ax - u) - .0205) / .0036) ** 2) for u in (0., .074, .148)); away = np.prod([smooth(.018, .024, np.abs(ax - u)) for u in (0., .074, .148)], 0); moss = np.sin(ax * 2 * np.pi / .0125) * np.sin(z * 2 * np.pi / .0125)
    h = h + chest * (.0062 * f - .0024 * ditch + .0014 * moss * away) + .0020 * np.exp(-((z - 1.046) / .0035) ** 2) * (1 - arm) + .0018 * np.exp(-((z - 1.030) / .0035) ** 2) * (1 - arm); show = show * (1 - .7 * chest * away)
    neck = smooth(1.372, 1.382, z) * (1 - arm); hem = smooth(.790, .778, z); cuff = smooth(long - .085, long - .075, at) * arm; ribs = np.maximum(np.maximum(neck, hem), cuff); rib = np.cos(np.where(arm > .5, round_ * 15, np.where(z > 1.3, np.arctan2(x, y) * 34, turn * 58))); h = h + ribs * (.0022 * rib - .0008)
    arms = arm * (.0024 * smooth(0, .8, np.sin((at - .06) * 2 * np.pi / .055)) * (at < .22)); sl = round_ * .068 - .024; rope = arm * smooth(.03, .06, at) * smooth(long - .080, long - .095, at); sleeve = cable(sl, at, .026, .064); by = smooth(.026, .020, np.abs(sl)) * rope; h = h + arms * (1 - by) + rope * (.0058 * sleeve - .0024 * np.exp(-((np.abs(sl) - .0205) / .0036) ** 2))                    # purl rings round the upper arm
    darn = np.hypot((at - .345) / .038, (y - .035 * 0 + .050) / .034) - 1 + .10 * G(.03, 77); darn = np.where((x > 0) & (arm > .5) & (y < .03), darn, 9); on = smooth(.05, -.05, darn); weave = np.sin(at * 2 * np.pi / .0072) * np.sin(round_ * .068 * 2 * np.pi / .0072); h = h + on * (.0008 + .0010 * weave); show = show * (1 - on)
    c = wool(R, V(.034, .054, .086), 11, C); c = c * (.80 + .30 * np.clip(chest * f + rope * sleeve + ribs * (.5 + .5 * rib), 0, 1))[:, None]; wear = np.clip(smooth(.18, .5, at) * smooth(.60, .4, at) * arm * .6 + cuff * .8 + hem * .5 + neck * .4 + .5 * smooth(1.20, 1.34, z) * (1 - arm), 0, 1)[:, None] * smooth(-.4, .6, C(.04, 13)); c = mix(c, V(.120, .140, .160) * (1 + .1 * C(.006, 14)), wear * .42); c = mix(c, V(.150, .125, .085) * (1 + .3 * weave[:, None]), (on * .85)[:, None])
    fluff = smooth(.35, .8, C(.009, 15)) * smooth(0, .6, C(.06, 16)); c = mix(c, V(.150, .165, .180), fluff * .28); salt = smooth(.3, .8, C(.07, 17) + .4 * C(.015, 18)) * smooth(.95, .75, z)[:, None]; c = mix(c, V(.26, .26, .25), salt * .22); inside = wool(R, V(.026, .042, .068), 21, C) * .85; return h, np.c_[col / .0078, row / .0058, show], c, inside, .0046


def scarf(R):
    x, _, v = R.T; G = lambda s, k: g(R + V(.3, .1, .2), s, k)[:, 0]; C = lambda s, k: G(s, k)[:, None]; rib = np.cos(x * 2 * np.pi / .0180); h = .0024 * rib + .0014 * G(.05, 3) + .0006 * G(.014, 4); lo, hi = v.min(), v.max(); end = np.minimum(v - lo, hi - v); c = V(.360, .300, .205) * (1 + .12 * C(.12, 1) + .10 * C(.02, 2) + .10 * C(.005, 5))
    for at, wide, col in ((.075, .020, V(.125, .050, .034)), (.125, .009, V(.050, .060, .066)), (.165, .020, V(.125, .050, .034))): on = smooth(.0015, -.0015, np.abs(end - at + .0012 * G(.02, 9)) - wide / 2)[:, None]; c = mix(c, col * (1 + .14 * C(.012, 6) + .1 * C(.005, 7)), on)
    c = c * (.84 + .20 * (.5 + .5 * rib))[:, None]; dirty = smooth(-.1, .7, C(.09, 8) + .4 * C(.02, 10)); c = mix(c, c * V(.62, .56, .48), dirty * .55); fluff = smooth(.4, .8, C(.008, 11)); c = mix(c, V(.46, .41, .32), fluff * .25); hole = np.hypot((x - .055) / .010, (v - hi + .335) / .014); h = h - .0030 * smooth(1.2, .5, hole); c = mix(c, V(.060, .040, .026), smooth(1.15, .7, hole)[:, None] * .85)
    return h, np.c_[x / .0090, v / .0066, np.ones(len(R))], c, c * .92, .0048


def cap(R):
    s = R[:, 2]; a = np.arctan2(R[:, 0], R[:, 1]); G = lambda q, k: g(R, q, k)[:, 0]; C = lambda q, k: G(q, k)[:, None]; n = 38; few = np.where(s < .035, n / 4, np.where(s < .075, n / 2, n)); rib = np.cos(a * few) * smooth(.004, .03, s); fold = smooth(.1755, .1775, s); h = .0021 * rib + .0014 * G(.04, 3) + .0052 * fold + .0014 * np.exp(-((s - .1800) / .0040) ** 2) - .0012 * np.exp(-((s - .1745) / .0025) ** 2)
    c = V(.108, .046, .032) * (1 + .16 * C(.06, 1) + .13 * C(.016, 2) + .11 * C(.005, 5)); c = c * (.74 + .32 * (.5 + .5 * rib))[:, None]; c = c * (1 - .5 * np.exp(-((s - .1748) / .0022) ** 2))[:, None]; sun = smooth(.10, .03, s)[:, None] * smooth(-.5, .5, C(.04, 7)); c = mix(c, V(.175, .098, .066), sun * .45); grease = fold[:, None] * smooth(-.3, .6, C(.045, 8)); c = mix(c, c * V(.55, .52, .55), grease * .6); fluff = smooth(.38, .8, C(.008, 9)); c = mix(c, V(.21, .13, .10), fluff * .30)
    return h, np.c_[a * n / (2 * np.pi) * 2, s / .0060, .85 * np.ones(len(R))], c, c * .7, .0046


def pattern(what, me, sheet, R):
    """Where each corner of the thinned cloth lies when it is spread out, and which piece it is cut into."""
    p, q = points(me)[0], points(sheet)[0]; tree = KDTree(len(q)); [tree.insert(v, i) for i, v in enumerate(q)]; tree.balance(); near = [tree.find_n(v, 3) for v in p]; w = np.array([[1 / (d + 1e-6) for _, _, d in n] for n in near]); at = np.array([[i for _, i, _ in n] for n in near]); r = (R[at] * (w / w.sum(1)[:, None])[:, :, None]).sum(1)
    F = np.array([f.vertices[:] for f in me.polygons]); c = r[F]
    if what == "scarf": v = c[:, :, 2]; lo, hi = R[:, 2].min(), R[:, 2].max(); return c[:, :, [0, 2]], np.clip((v.mean(1) - lo) / (hi - lo) * 3, 0, 2).astype(int)
    mid = np.arctan2(c[:, :, 0].mean(1), c[:, :, 1].mean(1)); a = np.arctan2(c[:, :, 0], c[:, :, 1]); a = mid[:, None] + (a - mid[:, None] + np.pi) % (2 * np.pi) - np.pi; a = np.where(np.hypot(c[:, :, 0], c[:, :, 1]) < .002, mid[:, None], a)
    top = c[:, :, 2].min(1) < .030; flat = np.stack([a * .095, c[:, :, 2]], 2); flat[top] = c[top][:, :, :2]; return flat, np.where(top, 2, (mid > 0).astype(int))      # the crown is a round piece: unrolled, it would run to a point


def fringe(P, R, N, small=False):
    """Tassels of three or four threads, knotted into both ends. None as long as the next."""
    rng = np.random.default_rng(5); made = []; v = R[:, 2]
    for end in (v.min(), v.max()):
        row = np.nonzero(np.abs(v - end) < 1e-5)[0]; row = row[np.argsort(R[row, 0])]; count = 5 if small else 15
        for t in np.linspace(.03, .97, count):
            if not small and rng.random() < .07: continue          # one is missing
            i = row[int(t * (len(row) - 1))]; p = P[i] - N[i] * .0024; d = rng.normal(0, .006, 3); L = rng.uniform(.058, .082); path = [p + V(0, 0, .004), p + V(0, 0, -.007), p + V(d[0] * .5, d[1] * .5, -.45 * L), p + V(d[0], d[1], -L)]; path = [V(q[0], max(q[1], .006), q[2]) for q in path]; wide = 2.6 if small else 1.
            made.append((tube([tuple(q) for q in path], [.0030, .0044, .0036, .0026] if not small else .0045, 3 if small else 5, flat=1 if not small else .5, up=(wide, .2, .1)), V(.345, .285, .190) * rng.uniform(.8, 1.1), .95))
    out = []
    for me, c, r in made: p, _ = points(me); paint(me, c * (1 + .22 * g(p, .003, 5)) * (1 - .25 * smooth(0, .7, g(p, .02, 6))), np.full(len(p), r)); out.append(me)
    return out


def views(name, T, far=1., only_=None):
    hk = bpy.data.objects.get("hook_") or join_all("hook_", coat.hook()); hk.hide_render = False; hk.data.materials.clear(); hk.data.materials.append(bpy.data.materials.get("iron") or fine("iron", .0008, .0001))
    for tag, at in (("1-front", V(.35, 1.9, .20)), ("2-left", V(-1.35, 1.25, .25)), ("3-right", V(1.62, .75, .02)), ("close", V(.30, .85, .12))) if only_ is None else ((only_, V(.35, 1.9, .20)),): shot(f"{name}-{tag}", T + at * far, T, 60, (760, 1000))


if __name__ == "__main__":
    what = next(a for a in sys.argv[1:] if a in ("gansey", "scarf", "cap", "hook")); fresh(); title = dict(gansey="Gansey", scarf="WoolScarf", cap="KnittedCap", hook="IronHook")[what]
    if what == "hook":
        iron = fine("iron", .0008, .0001); A = join_all("fine", coat.rusty(coat.hook_parts(rounder=True))); A.data.materials.clear(); A.data.materials.append(iron); C = put("IronHook", A.data.copy()); C.data.name = "IronHook"; unwrap(C, 66, .006); [C.data.color_attributes.remove(q) for q in list(C.data.color_attributes)]; dress(C, [A], 512, "IronHook", out=.0008, reach=.002); far = join_all("IronHook_Far", coat.rusty(coat.hook_parts(True))); unwrap(far, 70, .01); [far.data.color_attributes.remove(q) for q in list(far.data.color_attributes)]; dress(far, [A], 128, "IronHook_Far", normal=False, out=.002, reach=.006); export("iron-hook", C); export("iron-hook-far", far); A.hide_render = far.hide_render = True; day(wall=0., floor=-1.6); shot("hook-1-front", (.10, .42, .10), (0, .04, 0), 60, (760, 760)); sys.exit()
    X, R, Q = hung(what); lo, hi = X.min(0), X.max(0); T = V((lo[0] + hi[0]) / 2, .08, (min(hi[2], .06) + lo[2]) / 2 + .01); big = dict(gansey=.98, scarf=1.15, cap=.50)[what]
    if "drape" in sys.argv:
        me, P, N, r = coat.sheet_of(X, R, Q, 1); body = two_sided("d", me, P, N, .004); paint(body, np.full((len(P) * 2, 3), .25), np.full(len(P) * 2, .9)); body.materials.append(fine("plain")); put("d", body); day(wall=0., floor=-1.6); views(what + "-drape", T, big); sys.exit()
    me, P, N, Rf = coat.sheet_of(X, R, Q, (2 if QUICK else 3) + (what == "scarf")); h, kn, co, ci, thick = globals()[what](Rf); P0, P = P, P + N * h[:, None]; low = me.copy(); me.vertices.foreach_set("co", P.ravel()); me.update(); _, N = points(me); say("sheet", len(P))
    full = two_sided("fine", me, P, N, thick); paint(full, np.r_[co, ci], np.full(len(P) * 2, .93)); stitches(full, np.r_[kn, kn]); yarn = knitted("yarn", dict(gansey=.0011, scarf=.0013, cap=.0011)[what]); full.materials.append(yarn); A = put("fine", full); fines = [A]
    if what == "scarf": B = join_all("fringe", fringe(P, Rf, N)); B.data.materials.clear(); B.data.materials.append(fine("thread", .0010, .0002)); fines.append(B)
    if "look" in sys.argv: day(wall=0., floor=-1.6); views(what, T, big); sys.exit()
    faces = dict(gansey=6900, scarf=5200, cap=5200)[what]
    if what != "cap": low.vertices.foreach_set("co", (P0 + points(low)[1] * dict(gansey=.0028, scarf=.0010).get(what, 0)).ravel()); low.update()   # the smooth cloth: thinned with its cables on, it cuts through them
    s_ = put("sheet", low if what != "cap" else me); small = thin(s_, "small", faces); p, n = points(small.data); C = join_all(title, ([fines[1].data.copy()] if what == "scarf" else []) + [two_sided("near", small.data, p, n, thick)])   # joining keeps the last one's faces first
    k = len(small.data.polygons); unwrap_twice(C, k, k, .4, 66, .003) if what == "gansey" else unwrap_known(C, k, *pattern(what, small.data, s_.data, Rf), dict(scarf=1., cap=.45)[what]); [C.data.color_attributes.remove(q) for q in list(C.data.color_attributes)]
    dress(C, fines, 512 if QUICK else 1024, title, out=dict(gansey=.0085, scarf=.0050, cap=.0060)[what], reach=.018); far = thin(s_, "far", 760 if what == "scarf" else 960); F = join_all(title + "_Far", [far.data.copy()] + (fringe(P, Rf, N, True) if what == "scarf" else [])); unwrap(F, 70, .006); [F.data.color_attributes.remove(q) for q in list(F.data.color_attributes)]; dress(F, fines, 256 if QUICK else 512, title + "_Far", normal=False, out=.010, reach=.028, two=True)
    for o in bpy.context.scene.objects: o.hide_render = o is not C
    file = dict(gansey="gansey", scarf="wool-scarf", cap="knitted-cap")[what]; export(file, C); export(file + "-far", F); day(wall=0., floor=-1.6); views(what, T, big); C.hide_render, F.hide_render = True, False; views(what, T, big, "far")
