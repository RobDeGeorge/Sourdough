"""The place by the door: a bench of driftwood, 110 cm, and a board for the hooks above it, two planks on battens. Wall at y = 0, the front
looks towards +y. The bench stands on the ground, its origin at the wall in the middle. The board's origin is on the wall where the middle
hook of the lower row goes. The hooks are not in the file: HOOKS says where iron-hook.glb goes.

    python blender/oilskins/bench.py bench|board|all [quick] [look]
"""
import sys, pathlib
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
from kit import *
from land import mix, smooth
from dress import g
import coat, kit
V = lambda *a: np.array(a, float)
kit.OUT = pathlib.Path(os.environ.get("OUT", HERE.parents[1] / "assets_src/models/bench")); kit.LOOK = pathlib.Path(os.environ.get("LOOK", kit.OUT / "pictures"))
FRONT = .046                                   # the board's face, from the wall
HOOKS = dict(coat=(-.365, 0.), scarf=(0., 0.), gansey=(.365, 0.), cap=(-.185, .225), souwester=(.185, .225)); HIGH = 1.80


def timber(path, wide, thick, seed, square=6., knots=(), fine_=True, end=.010, step=None, upright=False):
    """A grown piece along `path`, worn round by the sea. `wide`, `thick`: half sizes along it. Returns mesh, colour, roughness."""
    step = step or (.0022 if fine_ else .011); step = step * (2 if QUICK and fine_ else 1); C = np.array(path, float); d = np.r_[0, np.cumsum(np.linalg.norm(np.diff(C, axis=0), axis=1))]; L = d[-1]; n = max(int(L / step), 8); s = np.linspace(0, L, n); C = np.stack([np.interp(s, d, C[:, i]) for i in range(3)], 1)
    if len(path) > 2: k = max(int(.10 / (L / n)), 1); C = np.stack([np.convolve(np.pad(C[:, i], k, "reflect", reflect_type="odd"), np.ones(2 * k + 1) / (2 * k + 1), "valid") for i in range(3)], 1)
    T = np.gradient(C, axis=0); T /= np.linalg.norm(T, axis=1)[:, None]; side = V(0, 0, 1) if upright else V(0, 1, 0) if abs(T[:, 0]).mean() > .7 else V(1, 0, 0); U = side - T * (T @ side)[:, None]; U /= np.linalg.norm(U, axis=1)[:, None]; W = np.cross(T, U); big = 2 * (np.max(wide) + np.max(thick)) * 1.75; m = max(int(big / step), 12); m += m % 2; a = np.linspace(0, 2 * np.pi, m, endpoint=False)
    ca, sa = np.cos(a), np.sin(a); rr = (np.abs(ca) ** square + np.abs(sa) ** square) ** (-1 / square); cu, cv = ca * rr, sa * rr; w = np.interp(s / L, np.linspace(0, 1, np.size(wide)), np.atleast_1d(wide)); h = np.interp(s / L, np.linspace(0, 1, np.size(thick)), np.atleast_1d(thick))
    # rings towards the middle at both ends, so that the ends are wood too
    e = max(int(min(np.min(wide), np.min(thick)) / step), 3); inn = np.linspace(.06, 1, e, endpoint=False); idx = np.r_[np.zeros(e, int), np.arange(n), np.full(e, n - 1)]; sc = np.r_[inn, np.ones(n), inn[::-1]]; S_ = s[idx]; q = np.minimum(S_, L - S_); rnd = 1 - (1 - np.sqrt(np.clip(1 - (1 - np.clip(q / end, 0, 1)) ** 2, 0, 1))) * end / np.minimum(w, h)[idx]
    u = (w[idx] * rnd * sc)[:, None] * cu; v = (h[idx] * rnd * sc)[:, None] * cv; ss = np.repeat(S_[:, None], m, 1); X = np.stack([ss, u, v], 2).reshape(-1, 3); I = np.repeat(idx, m); N0 = np.stack([np.zeros_like(u), cu * np.abs(cu) ** (square - 2) / w[idx][:, None], cv * np.abs(cv) ** (square - 2) / h[idx][:, None]], 2).reshape(-1, 3); N0 /= np.linalg.norm(N0, axis=1)[:, None] + 1e-9
    cap = np.repeat(np.r_[np.full(e, -1.), np.zeros(n), np.full(e, 1.)], m); N0 = np.where(cap[:, None] != 0, np.c_[cap, cap * 0, cap * 0], N0); off = V(seed * 1.7, seed * .9, seed * 2.3); K = lambda a_, b_, k: g(X * (a_, 1, 1) + off, b_, k)[:, 0]
    # what is big enough to be shape: sea-worn hollows and an uneven outline
    low = .0045 * K(.35, .055, 1) + .0022 * K(.6, .020, 2) - .004 * np.exp(-((X[:, 0] - L * (.3 + .4 * ((seed * .37) % 1))) / (L * .10)) ** 2) * smooth(.3, .9, np.abs(X[:, 1]) / np.max(wide)); low = low - .010 * smooth(.030, .0, q.repeat(m).reshape(-1)) * np.clip(K(1, .030, 3) + .2, 0, 1)
    knot = np.zeros(len(X)); bend = np.zeros(len(X))
    for k0, k1, size in knots: r2 = ((X[:, 0] - k0 * L) / (size * 1.5)) ** 2 + ((X[:, 1] - k1 * np.max(wide)) / size) ** 2; knot = np.maximum(knot, np.exp(-r2 * 1.6)); bend += size * .9 * np.exp(-r2 * .28)
    pith = np.hypot(X[:, 1] - .3 * np.max(wide) * np.sin(seed * 5), X[:, 2] + (1.6 if square > 3 else .15) * np.max(thick)); ring = (pith + .0040 * K(.10, .040, 5) + .0016 * K(.12, .012, 6) + bend) / .0048; grain = .5 + .5 * np.sin(ring * 2 * np.pi); fibre = K(.030, .0030, 7); rough_ = K(.05, .009, 8)
    check = smooth(.045, .012, np.abs(K(.045, .019, 9))) * smooth(.12, .5, K(.12, .060, 10)); check = np.where(cap != 0, np.maximum(check, smooth(.05, .01, np.abs(K(1, .016, 12))) * .8), check); P0 = C[I] + U[I] * X[:, 1:2] + W[I] * X[:, 2:3]; M = T[I] * N0[:, :1] + U[I] * N0[:, 1:2] + W[I] * N0[:, 2:3]
    hgt = low + (.0011 * (grain ** 1.6 - .5) + .00045 * fibre + .0006 * rough_ - .0042 * check + .0022 * knot * (1 - .8 * np.exp(-((knot - .72) / .05) ** 2)) if fine_ else 0); P = P0 + M * hgt[:, None]; R = len(idx); i, j = [z.ravel() for z in np.meshgrid(np.arange(R - 1), np.arange(m), indexing="ij")]; at = lambda i, j: i * m + j % m
    F = np.c_[at(i, j), at(i, j + 1), at(i + 1, j + 1), at(i + 1, j)].tolist() + [list(range(m))[::-1], list(range((R - 1) * m, R * m))]; me = bpy.data.meshes.new("t"); me.from_pydata(P.tolist(), [], F); me.update(); p, nn = points(me)
    if ((nn * M).sum(1)).mean() < 0: me.flip_normals()
    me.shade_smooth()
    if not fine_: return me, None, None
    B = lambda *z: K(*z)[:, None]; c = V(.262, .238, .200) * (1 + .15 * B(.25, .05, 20) + .10 * B(.05, .008, 21) + .06 * fibre[:, None]); c = mix(c, V(.215, .178, .132), smooth(.05, .75, B(.22, .075, 22)) * .65); c = c * (.66 + .46 * grain ** 1.3)[:, None]; c = mix(c, V(.37, .36, .335), (smooth(.55, .95, grain) * smooth(-.2, .5, K(.3, .06, 23)))[:, None] * .45)
    c = mix(c, V(.070, .050, .034), check[:, None] * .85); c = mix(c, V(.115, .078, .048), knot[:, None] * .70); c = mix(c, V(.165, .150, .118), (cap != 0)[:, None] * .45); c = mix(c, V(.160, .172, .110), smooth(.35, .85, B(.6, .05, 24)) * smooth(.2, -.6, nn[:, 2:3] * (1 if ((nn * M).sum(1)).mean() > 0 else -1)) * .5); r = .86 + .05 * rough_ - .10 * smooth(.3, .9, K(.3, .07, 25)); return me, c, r


def nail(p, n, r=.0055):
    n = V(*n); u = np.cross(n, V(.3, .2, .9)); u /= np.linalg.norm(u); v = np.cross(n, u); me = solid([[tuple(V(*p) + (u * math.cos(t) + v * math.sin(t)) * r * k + n * h) for t in np.linspace(0, 2 * math.pi, 9, endpoint=False)] for k, h in ((1, -.004), (1.05, .0005), (.85, .0018), (.3, .0026))]); q, w = points(me)
    if ((q - q.mean(0)) * w).sum() < 0: me.flip_normals()
    return me, V(.060, .036, .024) * (1 + .3 * g(q, .004, 4)), np.full(len(q), .72)


def on_top(planks, p, n):
    """The wood is uneven: the head goes where the surface really is."""
    k = int(np.argmax(n)); o = [i for i in range(3) if i != k]; q = np.concatenate([points(me)[0] for me, _, _ in planks]); q = q[np.hypot(q[:, o[0]] - p[o[0]], q[:, o[1]] - p[o[1]]) < .0065]; p = list(p); p[k] = np.percentile(q[:, k], 98); return tuple(p)


def bench(fine_):
    t = lambda *a, **k: timber(*a, fine_=fine_, **k); out = []; SEAT = .432
    out.append(t([(-.550, .115, SEAT), (-.2, .112, SEAT - .003), (.2, .116, SEAT - .002), (.548, .110, SEAT + .001)], [.080, .086, .083, .087, .078], [.0215, .0235, .0225, .021], 1, knots=((.22, .3, .013), (.71, -.4, .010))))
    out.append(t([(-.535, .287, SEAT - .002), (-.15, .291, SEAT), (.25, .286, SEAT - .004), (.552, .290, SEAT - .001)], [.070, .082, .085, .080, .083, .064], [.021, .022, .0235, .021], 2, knots=((.45, .2, .015), (.86, .1, .009))))
    for m, sd in ((-1, 3), (1, 4)):
        x = m * .400
        out.append(t([(x, .035, .385), (x + m * .004, .20, .381), (x, .355, .386)], [.030, .036, .031], [.024, .027, .023], 10 + sd, square=4))
        out.append(t([(x + m * .070, .030, .004), (x + m * .045, .048, .16), (x + m * .012, .075, .30), (x + m * .002, .085, .412)], [.031, .028, .030, .032], [.029, .027, .029, .030], 20 + sd, square=2.2, knots=((.35, .5, .012),)))
        out.append(t([(x + m * .058, .372, .004), (x + m * .052, .350, .14), (x + m * .010, .325, .29), (x - m * .002, .315, .412)], [.033, .028, .029, .031], [.030, .027, .028, .029], 30 + sd, square=2.2, knots=((.62, -.4, .011),)))
    out.append(t([(-.470, .195, .172), (-.2, .215, .158), (.12, .190, .150), (.475, .202, .176)], [.021, .025, .022, .019], [.020, .023, .021, .019], 41, square=2.2, knots=((.3, .4, .009),)))
    for m in (-1, 1): out.append(t([(m * .450, .045, .176), (m * .447, .20, .166), (m * .443, .362, .178)], [.017, .020, .017], [.017, .019, .016], 50 + m, square=2.3))
    if fine_: out += [nail(on_top(out[:2], (x + dx, y + dy, 0), (0, 0, 1)), (0, 0, 1), .0062) for x in (-.4, .4) for y, dy in ((.115, .035), (.115, -.038), (.288, .036)) for dx in (.008 * np.sin(x * 9 + y * 70),)]
    return out


def board(fine_):
    t = lambda *a, **k: timber(*a, fine_=fine_, **k); out = []
    for z, sd, w in ((-.004, 61, .058), (.224, 62, .054)): out.append(t([(-.550, .034, z), (-.15, .0335, z + .003), (.2, .034, z - .002), (.550, .0335, z + .001)], [w * .92, w, w * .97, w * 1.03, w * .90], [.0110, .0118, .0112], sd, knots=((.30 if sd == 61 else .62, .3, .010), (.88, -.3, .008)), end=.006, upright=True))
    for m in (-1, 1): out.append(t([(m * .462, .0115, -.085), (m * .458, .0115, .11), (m * .463, .0115, .300)], [.024, .027, .023], [.0105, .0110, .0105], 70 + m, square=5, end=.005))
    if fine_: out += [nail(on_top(out[:2], (m * .460 + .004 * s_, 0, z + s_ * .026), (0, 1, 0)), (0, 1, 0), .0058) for m in (-1, 1) for z in (-.004, .224) for s_ in (-1, 1)]
    return out


def make(what):
    parts = globals()[what](True); done = []
    for me, c, r in parts: paint(me, c, r); done.append(me)
    A = join_all("fine_" + what, done); A.data.materials.clear(); A.data.materials.append(fine("grain", .0007, .00012)); say(what, "fine", triangles(A.data)); return A


def views(name, T, far):
    for tag, at in (("1-front", V(.45, 1.75, .55)), ("2-left", V(-1.35, 1.10, .45)), ("3-right", V(1.45, .95, .20))): shot(f"{name}-{tag}", T + at * far, T, 50, (1100, 760))
    side = -.40 if name == "bench" else .42; shot(f"{name}-close", T + V(side, .10, .02) + V(-.18, .62, .34) * far, T + V(side, .0, 0), 50, (1000, 760))


if __name__ == "__main__":
    whats = [w for w in ("bench", "board") if w in sys.argv or "all" in sys.argv]
    for what in whats:
        fresh(); A = make(what); T = dict(bench=V(0, .2, .24), board=V(0, .03, .11))[what]; floor = dict(bench=-.0004, board=-HIGH)[what]; big = dict(bench=1., board=.9)[what]
        if "look" in sys.argv: day(wall=0., floor=floor); views(what, T, big); continue
        title = dict(bench="DriftwoodBench", board="HookBoard")[what]; L = join_all("low", [m for m, _, _ in globals()[what](False)]); near, small = dict(bench=(9800, 990), board=(4200, 480))[what]; C = thin(L, title, near); C.name = title
        unwrap(C, 60, .003); dress(C, [A], 512 if QUICK else 1024, title, out=.0075, reach=.022); F = thin(L, title + "_Far", small); F.name = title + "_Far"; unwrap(F, 66, .006); dress(F, [A], 256 if QUICK else 512, title + "_Far", normal=False, out=.010, reach=.026); file = dict(bench="driftwood-bench", board="hook-board")[what]; export(file, C); export(file + "-far", F)
        for o in bpy.context.scene.objects: o.hide_render = o is not C
        day(wall=0., floor=floor); views(what, T, big); C.hide_render, F.hide_render = True, False; shot(f"{what}-far", T + V(.45, 1.75, .55) * big, T, 50, (1100, 760))
