"""The lower half of a person: work trousers, oilskin trousers, sea boots, laced boots. One size, standing straight, soles at 0,
looking along +y. Goes with tops.py. All of it hangs on the bones in rig.py."""
import numpy as np
from land import mix, smooth
from sculpt import Clay, cut, join, keep, melt
from face import bump
from dress import g, dark, ridge, OCHRE, HORN
from rig import HIP, KNEE, ANK, V, unit
import tops
CUT = .375   # below this the work trousers are a piece of their own, left out when sea boots are worn
near_ = tops.near_
WORK, OIL, RUBBER, LEATHER = V(.036, .050, .082), V(.46, .235, .030), V(.020, .021, .022), V(.105, .046, .019)   # what each is dyed when nobody chooses
def kit(s, name, b, dye, base, material, faces):
    """A garment that takes any dye and any wear. Colour: as it is dyed at first, half worn. UV x: how much of that is the dye
    (cloth 1, a button 0). UV y: a quarter of how many times brighter it is all worn than new. Alpha: how rough."""
    keepit = {}
    def first(p, n): keepit["at"] = p, n; return dye(p, n, base, 1.)
    me = s.mesh(name, b, first, material, faces=faces); p, n = keepit["at"]; light = lambda c: np.maximum(c.sum(1), 1e-6); c1 = dye(p, n, base, 1.); share = np.clip((light(dye(p, n, base * 2, 1.)) - light(c1)) / light(c1), 0, 1); ratio = np.clip(light(dye(p, n, base, 2.)) / light(dye(p, n, base, 0.)) / 4, 0, 1)
    q = me.color_attributes[0]; c = np.empty(len(p) * 4, np.float32); q.data.foreach_get("color", c); c = c.reshape(-1, 4); own = {"PaintWet": .38, "PaintBoot": .50}.get(material, .90); c[:, 3] = own + (.88 - own) * smooth(.75, .35, share); q.data.foreach_set("color", c.ravel())   # alpha: how rough, so that wool and rubber may be one piece
    at = np.empty(len(me.loops), int); me.loops.foreach_get("vertex_index", at); uv = me.uv_layers.new(name="Dye"); uv.data.foreach_set("uv", np.c_[share, ratio][at].astype(np.float32).ravel()); print("DYE", name, "takes %.2f, wears %.2f..%.2f" % (share.mean(), ratio.min() * 4, ratio.max() * 4), flush=True); return me
def dyed(c, uv, base, to, worn):   # what the game does with it, for our own pictures
    share, ratio = uv[:, :1], np.maximum(uv[:, 1:] * 4, .05); return np.clip(c * (1 - share + share * to / base) * ratio ** (worn - .5), 0, 1)
def leg_line(k, z):   # where the middle of the leg is at a height
    zs = np.array([ANK[k][2], KNEE[k][2], HIP[k][2]]); return np.interp(z, zs, [ANK[k][0], KNEE[k][0], HIP[k][0]]), np.interp(z, zs, [ANK[k][1], KNEE[k][1], HIP[k][1]])
def pelvis(s, big):
    h = melt(s.ball((0, -.012, .935), (.166 + big, .122 + big, .150)), s.ball((0, -.052, .885), (.140 + big, .092 + big, .100)), .05)
    for k in (-1, 1): h = melt(h, s.ball((k * .070, -.062, .868), (.086 + big, .078 + big, .088)), .035)   # seat
    return h
def legs_(s, big, radii, hem):
    out = None
    for k in (-1, 1):
        A, K, H = ANK[k], KNEE[k], HIP[k]; mid = lambda a, b, t, y=0: a + (b - a) * t + V(0, y, 0)
        q = s.limb([H + V(0, .004, .010), mid(H, K, .28, .008), mid(H, K, .62, .006), K + V(0, .004, 0), mid(K, A, .28, -.012), mid(K, A, .62, -.008), A + V(0, 0, .0), A + V(0, 0, -.05)], [r + big for r in radii])
        q = np.where(s.z < .800, np.maximum(q, .0065 * smooth(.800, .770, s.z) - k * s.x), q)   # the legs never touch below the crotch, or they tear when one walks
        out = q if out is None else np.where(s.z < .770, np.minimum(out, q), melt(out, q, .012))
    return keep(out, hem - s.z + .0022 * np.sin(s.x * 70))
def around(s, k):   # the angle round one leg, 0 in front, and how far from its middle
    x, y = leg_line(k, s.z); return np.arctan2((s.x - x) * k, s.y - y)
def wrinkles(s, b, much, seed):
    b = b + much * (s.noise(.085, seed) * .0040 + s.noise(.036, seed + 1) * .0016)
    for k in (-1, 1):
        t = around(s, k); on = smooth(0, .004, k * s.x); back = .5 - .5 * np.cos(t)
        # behind the knee it always creases, in front it is worn smooth and a little baggy
        b = b - on * much * .0075 * ridge(s.z * 27 + np.sin(t) * .55 + s.noise(.07, seed + 5 + k) * 1.3) * np.exp(-((s.z - .505) / .062) ** 2) * (.18 + .82 * back)
        b = b - on * much * .0060 * bump(s.z - .515, .055) * (1 - back) ** 2
        # from the crotch the cloth pulls aslant to the hip
        for i in range(3): line = (s.z - .806 - i * .034) - (k * s.x) * (.50 + .16 * i) + s.noise(.07, seed + 20 + i) * .010; b = b - on * much * (.0026, .0018, .0011)[i] * (bump(line, .012) - .6 * bump(line + .021, .011)) * smooth(.158, .10, k * s.x) * smooth(-.02, .05, s.y)
        # and under the seat
        for i in range(2): line = (s.z - .775 + i * .026) - .10 * (k * s.x) + .012 * np.sin(k * s.x * 40); b = b - on * much * .0042 * bump(line, .008) * smooth(-.01, -.05, s.y)
        # it stacks above the shoe
        b = b - on * much * .0085 * ridge(s.z * 25 + np.sin(t + k) * .7 + s.noise(.08, seed + 9 + k) * 1.4) * smooth(.285, .17, s.z)
    b = np.where(s.z < .800, np.maximum(b, .0060 * smooth(.800, .770, s.z) - np.abs(s.x)), b)   # creases may not close the gap either
    return b
def work():
    """Heavy blue wool-cotton, straight legs, a waistband with loops and a horn button, slanted pockets, a patch on the left knee."""
    s = Clay((-.262, -.205, .085), (.262, .190, 1.000), .0040); hem = .100
    b = melt(pelvis(s, .004), legs_(s, .0, [.0880, .0860, .0770, .0690, .0705, .0690, .0720, .0740], hem), .034); b = wrinkles(s, b, 1., 41); ax = np.abs(s.x)
    band = bump(s.z - .967, .022); b = b - .0036 * smooth(.944, .948, s.z); b = keep(b, s.z - .987)
    fly = keep(np.abs(s.x - .012) - .024, np.maximum(.845 - s.z, s.z - .944)); b = b - .0022 * smooth(.003, -.003, fly) * (s.y > .02)
    hemq = s.z - hem; b = b - .0030 * smooth(.030, .026, hemq)
    side = 0
    for k in (-1, 1): side = side + bump(np.abs(around(s, k)) - np.pi / 2, .040) * (k * s.x > .10) * (s.z < .94)
    b = b - .0014 * side
    pocket = (s.z - .905) + (ax - .120) * 1.25; mouth = bump(pocket, .0045) * smooth(.090, .098, ax) * smooth(.168, .160, ax) * (s.y > -.01) * smooth(.850, .858, s.z); b = b + .0040 * mouth - .0024 * bump(pocket + .010, .006) * smooth(.090, .098, ax) * (s.y > -.01) * (s.z > .85)
    kx, ky = leg_line(-1, s.z); patch = np.maximum(np.abs(s.x - kx + .004) - .047, np.abs(s.z - .508) - .062) + .003 * np.sin(s.z * 90); onp = (s.y > ky + .012) * (s.x < 0); b = b - .0026 * smooth(.002, -.002, patch) * onp
    loops = None
    for a in (.35, 1.15, 2.15, np.pi, -.35, -1.15, -2.15):
        r = 1 / np.sqrt((np.sin(a) / .1665) ** 2 + (np.cos(a) / .1235) ** 2); c = V(np.sin(a) * r, -.012 + np.cos(a) * r, 0); q = s.limb([c + V(0, 0, .944), c + V(0, 0, .984)], [.0068, .0068]); loops = q if loops is None else join(loops, q)
    b = melt(b, loops, .003); i = int(round((.012 - s.lo[0]) / s.step)); kk = int(round((.967 - s.lo[2]) / s.step)); col = np.nonzero(b[i, :, kk] < 0)[0]; yb = s.lo[1] + s.step * col.max(); button = s.ball((.012, yb + .003, .967), (.0085, .004, .0085)); b = join(b, button)
    def dye(p, n, base, worn_):
        x, y, z = p[:, :1], p[:, 1:2], p[:, 2:3]; a = np.abs(x); c = base * (1 + .20 * g(p, .10) + .12 * g(p, .010, 3)); c = c * (1 + .10 * np.sin((z * 1.0 + a * .8) * 2 * np.pi / .0085))   # twill
        front = smooth(0, .05, y - .0); worn = np.exp(-((z - .52) / .085) ** 2) * front + .6 * np.exp(-((z - .72) / .10) ** 2) * front + .5 * smooth(-.09, -.13, y) * np.exp(-((z - .86) / .06) ** 2)
        c = mix(c, c * V(2.3, 2.1, 1.75), np.clip(worn * smooth(-.3, .7, g(p, .05, 19)), 0, 1) * .55 * worn_)
        st = np.exp(-((near_(s, side, p) - .55) / .10) ** 2); c = mix(c, V(.17, .145, .10), st * .30 * (np.sin(z * 2 * np.pi / .006) > -.3))
        q = near_(s, patch, p); f = near_(s, onp.astype(float), p) > .5; c = np.where((q < 0) & f, V(.075, .080, .086) * (1 + .18 * g(p, .012, 4) + .15 * g(p, .05, 5)), c); c = np.where((np.abs(q + .005) < .0013) & f & (np.sin((x + z) * 2 * np.pi / .009) > -.2), V(.30, .26, .18), c); c = c * (1 - .45 * np.exp(-((q - .002) / .002) ** 2) * f)
        c = c * (1 - .5 * np.exp(-((z - .9445) / .0022) ** 2)); c = np.where((np.hypot(x - .012, z - .967) < .0095) & (y > yb - .001), HORN * 2.0, c); c = c * (1 - .6 * near_(s, mouth, p)); c = c * (1 - .35 * np.exp(-((z - hem - .029) / .0022) ** 2))
        c = mix(c, V(.17, .145, .115), smooth(.2, .8, g(p, .035, 21) + .3) * smooth(.24, .10, z) * .45 * worn_); return c * dark(p, n)
    return kit(s, "Bottom_Work", b, dye, WORK, "PaintWool", faces=17000)
def oilskin():
    """Wide, stiff, waxed; worn over the boots. Few and big folds, a double seam down the outside, a drawstring at the waist."""
    s = Clay((-.285, -.225, .060), (.285, .215, 1.000), .0042); hem = .072
    b = melt(pelvis(s, .012), legs_(s, .010, [.0900, .0890, .0830, .0780, .0790, .0800, .0830, .0850], hem), .040); b = wrinkles(s, b, .55, 71)
    for k in (-1, 1):   # stiff cloth breaks in few long creases
        t = around(s, k); on = smooth(0, .004, k * s.x)
        b = b - on * .0070 * ridge(s.z * 9.5 + np.sin(t * 1 + .8 * k) * .45 + s.noise(.16, 80 + k) * 1.1) * smooth(.78, .62, s.z) * smooth(.08, .14, s.z); b = b - on * .0050 * ridge(t * .8 + s.z * 2.4 + s.noise(.20, 90 + k) * .8) * smooth(.40, .20, s.z)
    side = 0
    for k in (-1, 1): a = np.abs(around(s, k)) - np.pi / 2; side = side + (bump(a - .10, .030) + bump(a + .02, .030)) * (k * s.x > .10)
    b = b - .0020 * side; b = b - .0034 * bump(s.z - hem - .010, .009); b = keep(b, s.z - .988); t = np.arctan2(s.x, s.y + .012); gather = np.cos(t * 26 + s.noise(.05, 7) * 2) * smooth(.90, .955, s.z); b = b - .0024 * gather + .0050 * bump(s.z - .964, .006)
    cord = join(s.limb([(-.010, .126, .964), (-.018, .1265, .945), (-.022, .1265, .925)], [.0030] * 3), s.limb([(.008, .126, .964), (.017, .1265, .943), (.020, .1265, .920)], [.0030] * 3), s.ball((0, .126, .964), (.013, .008, .008))); cord_ = cord; b = melt(b, cord, .002)
    def dye(p, n, base, worn_):
        z = p[:, 2:3]; c = base * (1 + .12 * g(p, .10) + .07 * g(p, .012, 3)); c = mix(c, c * V(.46, .42, .5), smooth(.25, .8, g(p, .07, 19) + .4 * g(p, .025, 20)) * np.minimum(.7 * worn_, 1)); c = c * (1 - .42 * np.clip(near_(s, side, p), 0, 1) * (.6 + .4 * np.sin(z * 2 * np.pi / .007)))
        c = np.where(near_(s, cord_, p) < .0018, V(.42, .36, .26) * (1 + .25 * np.sin(z * 2 * np.pi / .006)), c); c = c * (1 - .4 * np.exp(-((z - hem - .0205) / .002) ** 2)); c = mix(c, c * V(.40, .42, .50), smooth(.32, .08, z) * smooth(-.5, .6, g(p, .05, 23)) * np.minimum(.75 * worn_, 1)); return c * dark(p, n)
    return kit(s, "Bottom_Oilskin", b, dye, OIL, "PaintWet", faces=13000)
def foot(s, k, big=0., high=0.):   # a shoe's body: heel, waist, ball and toe, turned a little outward
    A = ANK[k]; d = unit(V(k * .16, 1, 0)); at = lambda y, z, x=0.: V(A[0], A[1], 0) + d * y + V(k * x, 0, z)
    return s.limb([at(-.036, .046), at(.030, .050 + high), at(.098, .042), at(.150, .037)], [.0375 + big, .0360 + big, .0415 + big, .0350 + big]), at, d
def along(s, k): A = ANK[k]; d = unit(V(k * .16, 1, 0)); return (s.x - A[0]) * d[0] + (s.y - A[1]) * d[1], ((s.x - A[0]) * d[1] - (s.y - A[1]) * d[0]) * k
def sole_(s, k, wide, z0, z1, heel):   # drawn from above: narrow under the arch, and a heel of its own
    y, x = along(s, k); q = None
    for ya, yb, ra, rb in ((-.036, .030, .0375, .0325), (.030, .098, .0325, .0415), (.098, .150, .0415, .0350)): t = np.clip((y - ya) / (yb - ya), 0, 1); e = np.hypot(x, y - ya - (yb - ya) * t) - mix(ra, rb, t); q = e if q is None else np.minimum(q, e)   # the shoe's own outline, a little wider
    q = q - wide; r = q
    whole = np.maximum(np.maximum(q, r), np.maximum(z0 + .008 - s.z, s.z - z1)); hl = np.maximum(np.maximum(q, y + .012), np.maximum(-s.z, s.z - z1)); fore = np.maximum(np.maximum(q, .040 - y), np.maximum(z0 - s.z + .006 * smooth(.14, .19, y), s.z - z1)); return join(whole, hl, fore) if heel else np.maximum(q, np.maximum(z0 - s.z, s.z - z1))
def seaboots():
    """Black rubber to under the knee, a heavy grey sole with a band, a loop at the back, the top a little wider than the leg."""
    s = Clay((-.255, -.135, -.004), (.255, .235, .430), .0036); out = band = None; rim = .405
    for k in (-1, 1):
        f, at, d = foot(s, k, .0035, .004); A, K = ANK[k], KNEE[k]; up = lambda t: A + (K - A) * t
        shaft = s.limb([at(-.012, .060), A + V(0, -.004, .012), up(.22) + V(0, -.006, 0), up(.50) + V(0, -.012, 0), up(.80) + V(0, -.012, 0), up(1.0) + V(0, -.004, 0)], [.0440, .0470, .0535, .0670, .0765, .0800]); q = melt(f, shaft, .050); t = around(s, k)
        q = q - .0052 * ridge(s.z * 25 + np.cos(t) * .8 + s.noise(.07, 3 + k) * 1.1) * np.exp(-((s.z - .150) / .055) ** 2) + s.noise(.06, 8) * .0016 - .0022 * ridge(s.z * 13 + s.noise(.12, 5 + k) * 1.4) * smooth(.20, .27, s.z)
        q = q - .0036 * bump(s.z - rim + .009, .010); q = q - .0020 * bump(np.abs(around(s, k)) - np.pi, .16) * (s.z > .08)
        q = cut(q, keep(shaft + .0100, .300 - s.z), .002)   # the wall is as thick all round, whichever way the shaft leans
        y, x = along(s, k); q = q - .0030 * smooth(.066, .060, s.z) * smooth(.095, .115, y); so = sole_(s, k, .0060, 0., .026, True); b_ = np.abs(s.z - .031) - .0065; fox = keep(f - .0055, b_); q = keep(q, .012 - s.z); q = join(q, so, fox); band = np.minimum(so, fox) if band is None else np.minimum(band, np.minimum(so, fox)); out = q if out is None else join(out, q)
    out = keep(out, s.z - rim)
    def dye(p, n, base, worn_):
        z = p[:, 2:3]; c = base * (1 + .22 * g(p, .05) + .1 * g(p, .008, 2)); q = near_(s, band, p); c = np.where(q < .0012, V(.105, .098, .084) * (1 + .2 * g(p, .02, 5)), c); c = np.where(np.abs(z - rim + .024) < .0035, V(.20, .045, .025), c); c = mix(c, V(.155, .140, .110), smooth(.15, .8, g(p, .04, 14) + .25) * smooth(.15, .02, z) * .55 * worn_); c = mix(c, V(.30, .31, .31), smooth(.55, .9, g(p, .055, 33)) * .10 * worn_); return c * dark(p, n)
    return kit(s, "Feet_SeaBoot", out, dye, RUBBER, "PaintWet", faces=9000)
def laced():
    """Brown leather over the ankle: toe cap, tongue, eyelets and a crossing lace with a bow, a stacked heel."""
    s = Clay((-.240, -.130, -.004), (.240, .225, .262), .0028); out = lace = so_ = None; rim = .236; seam = 0
    for k in (-1, 1):
        f, at, d = foot(s, k, 0., 0.); A, K = ANK[k], KNEE[k]; up = lambda t: A + (K - A) * t
        shaft = s.limb([at(-.012, .056), A + V(0, -.004, .010), up(.18) + V(0, -.006, 0), up(.40) + V(0, -.010, 0)], [.0385, .0405, .0450, .0520]); q = melt(f, shaft, .042); y, x = along(s, k)
        q = q - .0030 * ridge(s.z * 36 + s.noise(.05, 3 + k) * 1.3) * np.exp(-((s.z - .125) / .040) ** 2) * smooth(.03, -.02, y) - .0032 * ridge(y * 42 + x * 6 + s.noise(.04, 9 + k)) * bump(y - .078, .022) * (s.z > .035); q = q + s.noise(.05, 8) * .0012
        cap = y - .118 - .010 * np.cos(x * 40); q = q - .0022 * smooth(-.002, .002, cap); counter = np.maximum(y + .030 - .25 * (s.z - .05), s.z - .098); q = q - .0018 * smooth(.002, -.002, counter)
        # the open front with its tongue, along the instep and up the shin
        front = smooth(.072, .060, y) * smooth(.030, .040, y - 0 * x) + (s.z > .10); gap = np.abs(x) - .0105; slit = (y > .006) * (y < .074) * (s.z > .060); q = q + .0050 * smooth(.002, -.002, gap) * slit; q = q - .0022 * bump(np.abs(x) - .020, .008) * slit
        q = cut(q, keep(shaft + .0085, .185 - s.z), .002)
        def skin_at(xx, zz):   # the front of the boot at a height: where the lace lies
            p = V(A[0], A[1], 0) + V(d[1], -d[0], 0) * k * xx; ys = np.linspace(-.01, .12, 90); P = p + d * ys[:, None]; P[:, 2] = zz; v = near_(s, q, P)[:, 0]; inn = np.nonzero(v < 0)[0]; return P[inn.max()] + d * .0016 if len(inn) else P[0]
        rows = [.092, .107, .123, .141, .160, .180, .200, .219]; L = [skin_at(-.018, z) for z in rows]; R = [skin_at(.018, z) for z in rows]; mids = [skin_at(0, (a + b) / 2) + d * .0055 for a, b in zip(rows, rows[1:])]
        for i in range(len(rows) - 1):
            for a, b in ((L[i], R[i + 1]), (R[i], L[i + 1])): w = s.limb([a, mids[i], b], [.0021] * 3); lace = w if lace is None else np.minimum(lace, w)
        top = skin_at(0, .219) + d * .006
        for m in (-1, 1): e = V(d[1], -d[0], 0) * k * m; lace = np.minimum(lace, s.limb([top, top + e * .022 + d * .004 + V(0, 0, .008), top + e * .034 + d * .004 - V(0, 0, .010), top + e * .014 + d * .003 - V(0, 0, .008), top], [.0019] * 5)); lace = np.minimum(lace, s.limb([top, top + e * .012 + d * .005 - V(0, 0, .024), top + e * .017 + d * .008 - V(0, 0, .050)], [.0019] * 3))
        welt = sole_(s, k, .0035, .012, .0235, False); heel = sole_(s, k, .0010, .010, .019, True); so = join(welt, heel); q = keep(q, .014 - s.z); so_ = so if so_ is None else np.minimum(so_, so); q = join(q, so); out = q if out is None else join(out, q); seam = seam + (np.exp(-((cap + .004) / .0016) ** 2) + np.exp(-((counter + .004) / .0016) ** 2)) * (k * s.x > 0) * (s.z > .026)
    out = keep(out, s.z - rim); out = join(out, lace)
    def dye(p, n, base, worn_):
        z = p[:, 2:3]; c = base * (1 + .22 * g(p, .035) + .10 * g(p, .006, 2)); c = mix(c, c * .42, smooth(.1, .7, g(p, .05, 12)) * .5 * worn_); c = c * (1 - .55 * np.clip(near_(s, seam, p), 0, 1)); q = near_(s, so_, p); c = np.where(q < .0010, V(.060, .036, .020) * (1 + .25 * np.sin(z * 2 * np.pi / .0055)), c); c = np.where(near_(s, lace, p) < .0010, V(.27, .20, .115), c); c = mix(c, V(.17, .145, .11), smooth(.2, .8, g(p, .03, 4) + .2) * smooth(.10, .01, z) * .45 * worn_); return c * dark(p, n)
    return kit(s, "Feet_Laced", out, dye, LEATHER, "PaintBoot", faces=12000)
ALL = dict(work=work, oilskin=oilskin, seaboots=seaboots, laced=laced)
