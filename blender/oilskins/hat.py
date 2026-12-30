"""A sou'wester hung on a hook by the inside of its crown: six gores, a low, dented crown, a short brim turned up in front, a long one behind to keep the
rain out of the collar, rows of stitching round it, tapes to tie under the chin. Wall at y = 0. The origin is where the hook
goes into the wall, and the hook is the coat's: its ball holds the hat. The hook itself is not in the file."""
import sys, pathlib
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
from kit import *
from land import mix, smooth
from sculpt import noise3
from face import bump
from dress import g, ridge
import coat
V = lambda *a: np.array(a, float)
RX, RY, HIGH, THICK = .089, .107, .100, .0030
CROWN = .46                      # how much of the way from the button to the brim's edge is crown
SEAMS = np.arange(6) * np.pi / 3 + .06


def worn(a, s):
    """The hat on a head: `a` round from the front, `s` from the button to the edge of the brim."""
    c = np.clip(s / CROWN, 0, 1); t = np.clip((s - CROWN) / (1 - CROWN), 0, 1); f = c * np.pi / 2; back = .5 - .5 * np.cos(a); fr = np.exp(-(a / .95) ** 2)
    r = np.sin(f) ** .86; up = HIGH * np.cos(f) ** .80; long = .040 + .122 * back ** 1.7 - .004 * np.cos(2 * a); long = long * (1 + .03 * np.sin(3 * a + 1))
    # the brim: down over neck and ears, up again in front
    fall = np.radians(28) + np.radians(26) * back - np.radians(98) * fr; curl = np.radians(18) * back + np.radians(-48) * fr; ang = fall + curl * t; out, down = long * t * np.cos((fall + ang) / 2), long * t * np.sin((fall + ang) / 2)
    n = np.stack([np.sin(a), np.cos(a)]); x, y = RX * r * n[0] + out * n[0], RY * r * n[1] + out * n[1]; return np.stack([x, y, up - down], -1)


def skin(na, ns):
    a = np.linspace(-np.pi, np.pi, na, endpoint=False); s = np.linspace(.012, 1, ns); A, S = np.meshgrid(a, s, indexing="ij"); A, S = A.ravel(), S.ravel(); i, j = np.meshgrid(np.arange(na), np.arange(ns - 1), indexing="ij"); i, j = i.ravel(), j.ravel(); at = lambda i, j: (i % na) * ns + j
    Q = np.c_[at(i, j), at(i, j + 1), at(i + 1, j + 1), at(i + 1, j)].tolist(); return A, S, Q + [[at(i, 0) for i in range(na)]]


def relief(a, s, R):
    G = lambda size, seed: g(R, size, seed)[:, 0]; w = {}; t = (s - CROWN) / (1 - CROWN); r = np.hypot(R[:, 0], R[:, 1]); h = .0016 * G(.050, 5) + .0006 * G(.017, 6); long = np.linalg.norm(worn(a, np.ones_like(s)) - worn(a, np.full_like(s, CROWN)), axis=1); d = np.minimum.reduce([np.abs((a - k + np.pi) % (2 * np.pi) - np.pi) for k in SEAMS]) * r
    crown = smooth(.004, -.004, t * long); h = h + crown * (.0022 * smooth(.0062, .0045, d) - .0016 * bump(d - .0075, .003)); puff = crown * .0040 * np.cos((a - SEAMS[0]) * 6 + np.pi) * smooth(.05, .3, s); h = h + puff
    wob = .0009 * G(.03, 8); e = t * long + wob; rows = np.zeros(len(a)); brim = t > .02
    for k in range(1, 15): on = brim * (k * .0088 < long - .009); q = np.abs(e - k * .0088); rows = np.maximum(rows, np.exp(-(q / .0010) ** 2) * on); h = h - .0011 * np.exp(-(q / .0021) ** 2) * on
    h = h + .0005 * np.sin(a * r * 2 * np.pi / .013 + G(.03, 9) * 3) * brim; edge = long - t * long; h = h + .0014 * smooth(.0065, .0050, edge); rows = np.maximum(rows, np.exp(-((edge - .0085) / .0010) ** 2) * brim); band = np.exp(-((t * long) / .0032) ** 2); h = h - .0022 * band
    st = np.maximum(rows * smooth(-.3, .1, np.sin(a * r * 2 * np.pi / .0062)), np.exp(-((d - .0032) / .0009) ** 2) * crown * smooth(-.3, .1, np.sin(s * 2 * np.pi * 34)))
    cr = lambda size, seed: np.maximum(1 - np.abs(G(size, seed)) * 5, 0) * smooth(-.3, .35, G(size * 2.5, seed + 1)); crack = np.maximum(cr(.040, 31), .7 * cr(.018, 33)); h = h + .0010 * cr(.05, 35)
    w.update(st=st, crack=crack, seam=np.maximum(np.exp(-((d - .0066) / .0014) ** 2) * crown, band), edge=edge, d=d, t=t, crown=crown, G=G); return h, w


def hang(P):
    """Tip it on the hook, let the long brim bend where it meets the wall, and let the old crown sink over the ball."""
    P = P.copy(); q = P[:, 2] / HIGH; P[:, 0] += .010 * np.exp(-((P[:, 1] + .03) / .06) ** 2) * smooth(.3, .9, q) * -1; dent = np.exp(-((P[:, 0] - .052) / .034) ** 2 - ((P[:, 1] - .055) / .040) ** 2) * smooth(.2, .6, q); P -= dent[:, None] * V(.030, .022, .022)
    fold = np.exp(-((P[:, 1] - .30 * P[:, 0] - .012) / .017) ** 2) * smooth(.35, .8, P[:, 2] / HIGH) * smooth(.085, .02, np.abs(P[:, 0])); P[:, 2] -= .015 * fold      # the crease where a hand always takes it
    knob = V(.004, -.040, HIGH * .905); P[:, 2] -= .010 * (1 - np.exp(-((P[:, 0] - knob[0]) ** 2 + (P[:, 1] - knob[1]) ** 2) / .045 ** 2)) * smooth(.4, 1, q)
    a, b, c = np.radians((-17., 7., float(os.environ.get('TURN', 58)))); X = lambda t: np.array([[1, 0, 0], [0, np.cos(t), -np.sin(t)], [0, np.sin(t), np.cos(t)]]); Y = lambda t: np.array([[np.cos(t), 0, np.sin(t)], [0, 1, 0], [-np.sin(t), 0, np.cos(t)]]); Z = lambda t: np.array([[np.cos(t), -np.sin(t), 0], [np.sin(t), np.cos(t), 0], [0, 0, 1]]); M = Z(c) @ Y(b) @ X(a); P = (P - knob) @ M.T + V(0, .0955, .0405 + THICK + .001)
    over = np.maximum(.030 - P[:, 1], 0); y = np.where(P[:, 1] < .030, .0055 + .0245 * np.exp(-over / .0245), P[:, 1]); P[:, 2] -= .55 * np.maximum(y - P[:, 1], 0); P[:, 1] = y; return P


def outside(R, w):
    z = R[:, 2:3]; q = lambda k: w[k][:, None]; G = lambda a, b: w["G"](a, b)[:, None]; c = V(.360, .198, .036) * (1 + .13 * G(.07, 1) + .10 * G(.015, 2) + .05 * G(.005, 3)); r = .46 + .05 * G(.04, 4); stain = smooth(.0, .7, G(.05, 19) + .4 * G(.018, 20)); c = mix(c, c * V(.48, .42, .44), stain * .62); r = r + .08 * stain
    sun = smooth(.05, .11, z) * smooth(-.5, .4, G(.045, 23)); c = mix(c, V(.42, .285, .100) * (1 + .1 * G(.008, 24)), sun * .42); r = mix(r, .64, sun * .6); hand = smooth(.030, .006, q("edge")) * smooth(-.4, .5, G(.035, 25)) + .7 * smooth(.02, .0, np.abs(z - .01)) * smooth(0, .6, G(.05, 26)); hand = np.clip(hand, 0, 1); c = mix(c, V(.095, .056, .025), hand * .55); r = mix(r, .38, hand * .4)
    c = mix(c, V(.110, .062, .022), q("crack") * smooth(-.3, .5, G(.08, 27)) * .58); r = mix(r, .82, q("crack") * .5); c = c * (1 - .48 * q("seam")); c = mix(c, V(.40, .33, .205), q("st") * .55); r = mix(r, .85, q("st") * .7); fray = smooth(.0032, .0008, q("edge")) * smooth(-.1, .5, G(.02, 28)); c = mix(c, V(.33, .27, .17), fray * .7)
    d = q("t") - .52 - .22 * G(.05, 31) - .06 * G(.014, 32); line = np.exp(-(d / .018) ** 2) * smooth(-.3, .35, G(.02, 33)) * (q("t") > .05); c = mix(c, V(.46, .42, .34), line * .42); r = mix(r, .92, line); return c, r[:, 0]


def inside(R, w):
    G = lambda a, b: w["G"](a, b)[:, None]; z = R[:, 2:3]; c = V(.150, .052, .036) * (1 + .16 * G(.05, 71) + .16 * G(.004, 72)); check = (np.sin(R[:, :1] * 2 * np.pi / .017) > .62) * 1. + (np.sin((z + R[:, 1:2]) * 2 * np.pi / .017) > .62) * 1.; c = mix(c, V(.050, .044, .040), check * .40)
    grease = smooth(.035, .0, np.abs(z - .012)); c = mix(c, V(.060, .036, .022), grease * smooth(-.5, .4, G(.03, 73)) * .7); return c, np.full(len(R), .93) - .25 * grease[:, 0]


def sheet(na, ns):
    a, s, Q = skin(na, ns); R = worn(a, s); h, w = relief(a, s, R); me = bpy.data.meshes.new("s"); me.from_pydata(hang(R).tolist(), [], Q); me.update(); P, N = points(me)
    if (N[:, 2] * (s < .2)).sum() < 0: me.flip_normals(); P, N = points(me)
    P = P + N * h[:, None]; me.vertices.foreach_set("co", P.ravel()); me.update(); return me, P, points(me)[1], R, w, a, s


def bits(P, N, a, s, small=False):
    """The button on top and the tapes, one of them longer and with a knot."""
    made = []; near = lambda A, S: np.hypot((a - A) * .1, (s - S) * .2).argmin(); top = P[s < .02].mean(0); n = N[s < .02].mean(0); n /= np.linalg.norm(n); u = np.cross(n, V(1, 0, 0)); u /= np.linalg.norm(u); v = np.cross(n, u); k = 6 if small else 14
    made.append((solid([[tuple(top + (u * math.cos(t) + v * math.sin(t)) * r + n * h) for t in np.linspace(0, 2 * math.pi, k, endpoint=False)] for r, h in ((.0085, -.001), (.0088, .0022), (.0060, .0046), (.0020, .0054))]), V(.250, .135, .030), .5))
    if small: return paint_bits(made)
    for m, L in ((-1, .215), (1, .160)):
        i = near(m * 1.62, CROWN + .03); p0 = P[i] - N[i] * (THICK + .0015); path = [p0 + V(0, 0, .001)]
        for t in np.linspace(0, 1, 15): path.append(p0 + V(m * -.012 * smooth(0, .3, t) + .005 * np.sin(t * 7 + m), .004 * np.sin(t * 5 + 2 * m) - .010 * t, -L * t))
        made.append((tube([tuple(p) for p in path], .0058, 6, flat=.17, up=(m * .35, 1, 0)), V(.335, .285, .190), .92))
        if m < 0: made.append((tube([tuple(path[11] + V(.0062 * math.cos(t), .0052 * math.sin(t), .0030 * math.sin(2 * t))) for t in np.linspace(0, 2 * math.pi, 9, endpoint=False)], .0032, 5, True), V(.290, .245, .160), .92))
    return paint_bits(made)


def paint_bits(made):
    out = []
    for me, c, r in made: p, _ = points(me); paint(me, c * (1 + .16 * g(p, .006, 5) + .16 * g(p, .025, 6)) * (1 - .35 * smooth(.1, .7, g(p, .018, 7))), r + .05 * g(p, .008, 8)[:, 0]); out.append(me)
    return out


if __name__ == "__main__":
    fresh(); me, P, N, R, w, a, s = sheet(*((420, 230) if QUICK else (860, 460))); (co, ro), (ci, ri) = outside(R, w), inside(R, w); full = two_sided("Hat_fine", me, P, N, THICK); paint(full, np.r_[co, ci], np.r_[ro, ri]); oil = fine("oiled", .0008, .00007); full.materials.append(oil); A = put("Hat_fine", full); B = join_all("bits_fine", bits(P, N, a, s)); B.data.materials.clear(); B.data.materials.append(oil); say("fine", triangles(full), "bits", triangles(B.data))
    mid = (P.min(0) + P.max(0)) / 2; say("size", (P.max(0) - P.min(0)).round(3), "from", P.min(0).round(3)); T = V(0, mid[1], mid[2] - .02)
    def views(tag=""):   # with the coat's hook, which is not part of the hat
        hk = join_all("hook", [m for m in coat.hook()]); hk.data.materials.append(oil); shot(f"hat-1-front{tag}", T + V(.28, 1.05, .22), T, 60, (900, 900)); shot(f"hat-2-side{tag}", T + V(-.98, .42, .05), T, 60, (900, 900)); shot(f"hat-3-below{tag}", T + V(.50, .72, -.62), T, 60, (900, 900))
    if "look" in sys.argv: day(wall=0., floor=-1.42); views(); sys.exit()
    small = thin(put("sheet", me), "small", 6300); p, n = points(small.data); C = join_all("Souwester", [two_sided("near", small.data, p, n, THICK), B.data.copy()]); unwrap(C, 66, .003); [C.data.color_attributes.remove(q) for q in list(C.data.color_attributes)]; dress(C, [A, B], 512 if QUICK else 1024, "Souwester", out=.0014, reach=.005)
    far = thin(bpy.data.objects["sheet"], "far", 940); F = join_all("Souwester_Far", [far.data.copy(), *bits(P, N, a, s, True)]); unwrap(F, 70, .006); [F.data.color_attributes.remove(q) for q in list(F.data.color_attributes)]; dress(F, [A, B], 256 if QUICK else 512, "Souwester_Far", normal=False, out=.006, reach=.018, two=True)
    for o in bpy.context.scene.objects: o.hide_render = o is not C
    export("souwester", C); export("souwester-far", F); day(wall=0., floor=-1.42); views(); C.hide_render, F.hide_render = True, False; shot("hat-far", T + V(.28, 1.05, .22), T, 60, (900, 900))
