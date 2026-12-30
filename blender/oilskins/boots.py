"""A pair of worn rubber sea boots, for a foot of 26.5 cm, standing empty by the door. Toes towards +y, soles at 0.
The left one has stood in the salt more and was mended; the right one gives way at the ankle and leans on it."""
import sys, pathlib
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
from kit import *
from land import mix, smooth
from sculpt import Clay, cut, join, keep, melt, noise3
from face import bump
from dress import g, ridge
V = lambda *a: np.array(a, float)
TOP = .388
WALL = .0038


# Seen from above: (y, middle, half width), X towards the outside of the foot. The ends are round.
OUTLINE = [(-.035, .000, .0385), (.000, .002, .0385), (.045, .005, .0385), (.090, .007, .0455), (.130, .005, .0515), (.160, .000, .0490)]
SOLE = [(-.038, .000, .0430), (.000, .002, .0415), (.045, .005, .0390), (.090, .007, .0485), (.130, .005, .0555), (.162, .000, .0530)]


class Boot:
    """`side` -1 left, 1 right. Lean: how far the top has gone, (x, y). `flat`: how far the empty top has fallen together."""
    def __init__(me, side, lean, flat, buckle, seed, step):
        me.side, me.lean, me.flat, me.buckle, me.seed = side, lean, flat, buckle, seed
        me.s = s = Clay((-.135, -.115, -.004), (.135, .240, TOP + .024), step)
        for k in "xyz": setattr(s, k, getattr(s, k).astype(np.float32))

    def lo2(me, x, y): return x[:, :, 0] * me.side, y[:, :, 0]

    def outline(me, line, at, heel=.047, toe=.056):
        """Distance to an outline drawn from above."""
        ys, mid, w = np.array(line).T; Y = np.linspace(ys[0], ys[-1], 60); M, W = [np.convolve(np.pad(np.interp(Y, ys, q), 4, "edge"), np.ones(9) / 9, "valid") for q in (mid, w)]; a = np.linspace(0, np.pi, 40)[1:-1]
        P = np.concatenate([np.c_[M + W, Y], np.c_[M[-1] + W[-1] * np.cos(a) - .011 * np.sin(a) ** 2, Y[-1] + toe * np.sin(a)], np.c_[M - W, Y][::-1], np.c_[M[0] - W[0] * np.cos(a), Y[0] - heel * np.sin(a)]]); A, B = P, np.roll(P, -1, 0)
        X, Yy = at[0].ravel(), at[1].ravel(); best = np.full(X.shape, 9.); inside = np.zeros(X.shape, bool)
        for (ax, ay), (bx, by) in zip(A, B):
            ex, ey = bx - ax, by - ay; t = np.clip(((X - ax) * ex + (Yy - ay) * ey) / (ex * ex + ey * ey), 0, 1); best = np.minimum(best, np.hypot(X - ax - ex * t, Yy - ay - ey * t)); c = (ay > Yy) != (by > Yy); inside ^= c & (X < ax + ex * (Yy - ay) / np.where(ey == 0, 1e-12, ey))
        return np.where(inside, -best, best).reshape(at[0].shape)[:, :, None].astype(np.float32)

    def shift(me, z):
        """How far the shaft has moved from standing straight: it kinks at the ankle, then again where it folds."""
        t = np.clip((z - .10) / (TOP - .10), 0, 1); k = smooth(.0, 1., np.clip((z - .115) / .09, 0, 1))
        return me.lean[0] * (t * .75 + .25 * k * t), me.lean[1] * t ** 1.25 - me.buckle * .010 * bump(z - .175, .035)

    def body(me, x, y, z, grow=0.):
        """The outside of foot and shaft, as distance."""
        s1 = me.side; dx, dy = me.shift(z); X, Y = (x - dx) * s1, y - dy        # X towards the outside of the foot
        # foot: drawn from above by its middle line and half widths, from the side by its height
        ys = [-.080, .000, .045, .090, .130, .165, .195, .217]
        h = np.interp(y, ys, [.092, .100, .094, .082, .070, .063, .057, .049]).astype(np.float32) + grow
        d2 = me.outline(OUTLINE, me.lo2(x, y)) - grow; R_ = .038; u = np.maximum(d2 + R_, 0) / R_; zz = np.maximum((z - .012) / (h - .012), 0); p = 2.5
        foot = ((u ** p + zz ** p) ** (1 / p) - 1) * R_
        # shaft: a tube, wider towards the top, a little deeper than wide until it falls together
        zs = [.05, .10, .16, .24, .32, .40]; rx = np.interp(z, zs, [.0410, .0425, .0480, .0560, .0605, .0625]) + grow; ry = np.interp(z, zs, [.0480, .0530, .0560, .0630, .0675, .0690]) + grow
        f = me.flat * smooth(.20, TOP, z); rx, ry = rx * (1 - f), ry * (1 + .45 * f); cy = np.interp(z, zs, [-.022, -.018, -.016, -.022, -.024, -.022])
        r = np.hypot(X / rx, (Y - cy) / ry); tube = np.maximum((r - 1) * np.minimum(rx, ry), .045 - z); me.turn = np.arctan2(X, Y - cy)
        return melt(foot, tube, .040)

    def build(me, far=False):
        """`far`: thick walls, hollow only at the mouth and no strap, so that few triangles can hold it."""
        s, sd = me.s, me.seed; x, y, z = s.x, s.y, s.z; b = me.body(x, y, z); t = me.turn; X = x * me.side; front, back = .5 + .5 * np.cos(t), .5 - .5 * np.cos(t); n1 = s.noise(.075, sd)
        # Creases. At the ankle they run round and dip to the front; over the ball of the foot they run across.
        way = z + .030 * np.cos(t) + .006 * np.sin(t + sd) + n1 * .010
        ank = 0
        for h, w, much, side in ((.118, .0085, .0062, front), (.143, .0100, .0078 * (1 + .5 * me.buckle), front), (.172, .0110, .0066 * (1 + .6 * me.buckle), .35 + .65 * front), (.120, .0075, .0050, back), (.196, .0125, .0036 * (1 + .9 * me.buckle), .4 + .6 * back)):
            d = way - h - .004 * np.sin(t * 2 + h * 90); ank = ank + much * side * (bump(d, w) - .55 * bump(d - w * 1.75, w * .9))
        d = y - .121 - .10 * np.abs(X - .005) + n1 * .007; ball = (z > .036) * smooth(.034, .046, z); ank = ank + ball * (.0036 * bump(d, .0058) - .0024 * bump(d - .0105, .0060) + .0026 * bump(d + .0190, .0050) - .0018 * bump(d + .0100, .0048))
        dents = .0030 * s.noise(.090, sd + 3) * smooth(.12, .24, z) + .0013 * s.noise(.034, sd + 4); soft = .0040 * me.flat * 2.2 * (ridge(t * 1.0 + 1.1 + z * 7 + n1) - .35) * smooth(.22, .36, z)
        b = b + ank + dents + soft; me.crease = ank
        # Layers of rubber laid on: toe cap, heel piece, a strip up the back, the thick rolled rim.
        cap = y - .152 - .012 * np.cos(X * 34) + .10 * np.maximum(z - .05, 0); heel = np.maximum(y + .030 + .45 * (z - .05) * (z > .05), z - .088 - .020 * back); shin = np.maximum(np.abs((np.abs(t) - np.pi) * .06) - .0105, .06 - z)
        lay = smooth(-.0010, .0012, cap) * .0017 + smooth(.0010, -.0012, heel) * .0019 + smooth(.001, -.001, shin) * .0013; me.edges = np.minimum(np.minimum(np.abs(cap), np.abs(heel)), np.abs(shin)); b = b - lay
        rim = TOP + .0040 * np.sin(t + sd) + .0025 * np.sin(2 * t + 1.7 * sd) - me.flat * .020 * np.cos(t); me.rim = rim - z
        b = b - .0026 * smooth(.0205, .0190, rim - z) - .0016 * bump(rim - z - .004, .005)
        patch = None
        if me.side < 0:   # a square of old inner tube over a split, on the outside of the shaft
            u, v = (t - 1.05) * .058, z - .262; a = .16; u, v = u * np.cos(a) + v * np.sin(a), v * np.cos(a) - u * np.sin(a); q = np.hypot(np.maximum(np.abs(u) - .0170, 0), np.maximum(np.abs(v) - .0215, 0)) - .0055 + .0012 * n1; patch = np.where(np.abs(t - 1.05) < 1, q, 1.)
            b = b - .0021 * smooth(.0008, -.0010, q) * (1 - .5 * bump(q + .0060, .0015)) + .0011 * bump(q - .0012, .0011)
        me.patch = patch if patch is not None else np.ones_like(b)
        # The sole and the band that joins it. Cleats show at its edge.
        flat_ = me.outline(SOLE, me.lo2(x, y), .0475, .0600); wear = .0035 * smooth(-.055, -.090, y) + .0030 * smooth(.02, .05, X) * (y < 0); toe = .0085 * smooth(.150, .222, y) ** 1.3
        low = np.where(y < .012, wear, .0035 + toe); arch = .0130 * bump(y - .042, .023) * 1.0; under = low + arch
        cleat = .0042 * smooth(.35, .65, np.sin((y + .15 * np.abs(X)) * 2 * np.pi / .0172) * .5 + .5) * ((y > .066) | (y < .010)); sole = np.maximum(flat_, np.maximum(under + cleat - z, z - .0235)); band = np.maximum(flat_ + .0024 + .0010 * np.sin(z * 2 * np.pi / .0046), np.maximum(.022 - z, z - .0400 - .004 * smooth(.14, .21, y) + .0014 * n1)); band = np.maximum(band, b - .0046)
        me.sole = np.minimum(sole, band); solid = keep(b, .020 - z)
        # Hollow, down to the insole; the wall is as thick all the way round.
        steep = np.sqrt(sum(q * q for q in np.gradient(b, s.step))); hole = keep(b + lay + WALL * np.clip(steep, 1, 2.6), .0300 - z); hole = np.where(z > rim - .03, np.minimum(hole, 9), hole); me.hole = hole
        if far:
            me.strap = me.rivet = np.ones_like(b); return keep(join(cut(keep(b, .020 - z), keep(b + .010, TOP - .045 - z)), np.maximum(flat_, np.maximum(under - z, z - .040))), z - rim)
        out = cut(solid, hole, .0012); out = keep(out, z - rim); out = join(out, me.sole)
        out = np.where(hole < -.0004, np.maximum(out, -hole), out)
        # The loop to pull it on by: a strap over the rim at the back, riveted at both its ends.
        i = lambda zz: me.shift(np.float32(zz)); ry = lambda zz: np.interp(zz, [.32, .40], [.0675, .069]) * (1 + .45 * me.flat * smooth(.20, TOP, zz)); L = []
        for zz, o in ((TOP - .058, .0040), (TOP - .030, .0046), (TOP + .004, .0046), (TOP + .0150, -.0010), (TOP + .006, -.0085), (TOP - .024, -.0098)): dx, dy = i(zz); L.append((dx, dy - .0235 - ry(zz) - o, zz))
        strap = None
        for m in (-1, -.5, 0, .5, 1): p = s.limb([(a + m * .0068, b_, c) for a, b_, c in L], [.0017] * 6); strap = p if strap is None else np.minimum(strap, p)
        dx, dy = i(TOP - .050); rivet = s.ball((dx, dy - .0235 - ry(TOP - .05) - .0052, TOP - .050), (.0036, .0022, .0036)); me.strap, me.rivet = strap, rivet; out = melt(out, join(strap, rivet), .0008)
        me.out = out; return out

    def read(me, f, p):
        s = me.s; q = np.clip((p - s.lo) / s.step, 0, np.array(f.shape) - 1.001); i = q.astype(int); e = q - i; o = 0
        for a in (0, 1):
            for b in (0, 1):
                for c in (0, 1): o = o + f[i[:, 0] + a, i[:, 1] + b, i[:, 2] + c] * np.abs(1 - a - e[:, 0]) * np.abs(1 - b - e[:, 1]) * np.abs(1 - c - e[:, 2])
        return o[:, None]

    def colour(me, p, n):
        sd = me.seed; R = lambda f: me.read(f, p); x, y, z = p[:, :1], p[:, 1:2], p[:, 2:3]; big, middle, small = g(p, .07, sd), g(p, .022, sd + 1), g(p, .006, sd + 2); one = np.ones_like(z)
        c = V(.0235, .0225, .0195) * (1 + .20 * big + .12 * middle); r = .44 + .07 * big + .05 * middle
        # Old rubber goes grey and dull where it is bent, polished where it rubs the other boot and the hands.
        cr = np.clip(-R(me.crease) / .0040, 0, 1); inn = np.clip(R(me.crease) / .0050, 0, 1); c = mix(c, V(.072, .072, .066) * one, cr * smooth(-.5, .6, middle) * .50); r = mix(r, .74, cr * .5); c = mix(c, V(.105, .092, .070) * one, inn * smooth(-.6, .4, small + big) * .42); r = mix(r, .88, inn * .6)
        near = R(me.rim); hand = smooth(.075, .02, near) * smooth(-.2, .5, big); r = r - .10 * hand
        # Scuffs: along the toe, across the ankle bone, all roughly the same way.
        q = np.c_[p[:, 0] / .0035, p[:, 1] / .030, p[:, 2] / .0045]; sc = noise3(q[:, 0], q[:, 1], q[:, 2], sd + 9)[:, None]; where = np.clip(smooth(.135, .195, y) * smooth(.10, .03, z) + .55 * bump(z - .085, .028) * smooth(.015, .045, np.abs(x)) * (y < .05) + .5 * smooth(-.055, -.085, y) * bump(z - .06, .03), 0, 1); s_ = smooth(.18, .62, sc + .25 * big) * where; c = mix(c, V(.110, .102, .088) * one, s_ * .45); r = mix(r, .86, s_)
        e = R(me.edges); c = mix(c, V(.085, .078, .062) * one, np.exp(-(e / .0011) ** 2) * smooth(-.4, .5, middle) * .6 * (z > .04))
        so = R(me.sole); isso = smooth(.0009, -.0002, so); sol = V(.128, .098, .064) * (1 + .20 * big + .16 * small); sol = mix(sol, sol * .45, smooth(-.1, .7, middle) * .6); sol = mix(sol, V(.040, .034, .026) * one, smooth(.012, .002, z) * .6); c = mix(c, sol, isso); r = mix(r, .80, isso)
        c = np.where((np.abs(near - .0245) < .0026) & (R(me.hole) > .001), V(.150, .036, .022) * (1 + .25 * middle), c)
        # Salt: where the water stood it dried in lines, one above the other, and a bloom under each.
        dx = .010 * big + .004 * middle; salt = 0
        for h, w, m in (((.071, .0017, .95), (.096, .0012, .6), (.058, .002, .4)) if me.side < 0 else ((.063, .0020, .7), (.080, .0015, .35))):
            d = z + dx + .012 * y - h; salt = salt + m * np.exp(-(d / w) ** 2) * smooth(-.55, .25, small + .7 * big) + m * .30 * smooth(-.030, -.002, d) * (d < 0) * smooth(-.1, .7, middle + .5 * small)
        salt = np.clip(salt, 0, 1) * (1 - .4 * isso); c = mix(c, V(.40, .385, .345) * one, salt * .40); r = mix(r, .93, salt)
        mud = smooth(.055, .010, z) * smooth(-.35, .5, middle + .6 * big + .3 * small); c = mix(c, V(.135, .105, .068) * one, mud * .52); r = mix(r, .95, mud * .8)
        pa = R(me.patch); on = smooth(.0006, -.0006, pa); c = mix(c, V(.066, .030, .022) * (1 + .22 * middle), on); r = mix(r, .66, on); glue = np.exp(-((pa - .0035) / .0030) ** 2) * smooth(-.3, .4, middle); c = mix(c, V(.150, .118, .062) * one, glue * .55); r = mix(r, .35, glue * .6)
        # Inside: brown cotton lining, darker the deeper, rubbed pale at the lip.
        h = R(me.hole); ins = smooth(.0016, .0004, np.abs(h)) * (near > .006) * (so > .001); lin = V(.205, .150, .088) * (1 + .14 * small + .12 * big) * (.92 + .10 * np.sin(z * 2 * np.pi / .0032)); lin = lin * mix(.42, 1, smooth(.16, .36, z)); c = mix(c, lin, ins); r = mix(r, .95, ins)
        st = smooth(.0010, .0002, R(me.strap)); c = mix(c, V(.115, .098, .070) * (1 + .25 * np.sin(x * 2 * np.pi / .0030)) * (1 + .2 * small), st); r = mix(r, .92, st); ri = smooth(.0008, .0, R(me.rivet)); c = mix(c, V(.16, .125, .055) * one, ri); r = mix(r, .5, ri)
        return c, r[:, 0]


def make(b, name, at, turn, mat, far=False):
    f = b.build(far); say(name, "field", f.shape); keepc = {}
    def col(p, n): c, r = b.colour(p, n); keepc["r"] = r; return c
    me = b.s.mesh(name, f, col); c = np.empty(len(me.vertices) * 4, np.float32); me.color_attributes[0].data.foreach_get("color", c); paint(me, c.reshape(-1, 4)[:, :3], keepc["r"])
    me.materials.clear(); me.materials.append(mat); p, _ = points(me); a = math.radians(turn); q = np.c_[p[:, 0] * math.cos(a) - p[:, 1] * math.sin(a) + at[0], p[:, 0] * math.sin(a) + p[:, 1] * math.cos(a) + at[1], p[:, 2]]; me.vertices.foreach_set("co", q.ravel()); me.update()
    o = put(name, me); say(name, len(me.polygons) * 2, "fine triangles"); return o


if __name__ == "__main__":
    fresh(); step = .0024 if QUICK else .00135; rubber = fine("rubber", .0007, .00006)
    pair = lambda step, far: [make(Boot(-1, (-.004, .012), .10, .25, 3, step), "BootL", (-.074, -.045), 7, rubber, far), make(Boot(1, (-.034, -.010), .30, 1.0, 17, step), "BootR", (.077, -.070), -15, rubber, far)]
    L, R = pair(step, False)
    if "look" in sys.argv:
        day(); objs = [L, R]
    else:
        near = [thin(o, "t", 7350) for o in (L, R)]; only(*near); bpy.ops.object.join(); N = bpy.context.view_layer.objects.active; N.name = N.data.name = "SeaBoots"; unwrap(N); dress(N, [L, R], 512 if QUICK else 1024, "SeaBoots")
        # From afar the hollow is only a dark mouth: the far one is not hollow below the ankle.
        far = [thin(o, "f", 500) for o in pair(.0045, True)]; only(*far); bpy.ops.object.join(); F = bpy.context.view_layer.objects.active; F.name = F.data.name = "SeaBoots_Far"; unwrap(F, 70, .006); dress(F, [L, R], 256 if QUICK else 512, "SeaBoots_Far", normal=False, out=.008, reach=.022)
        export("sea-boots", N); export("sea-boots-far", F); day()
        for o in bpy.context.scene.objects: o.hide_render = o.type == "MESH" and o is not N and not o.name.startswith("Plane")
    shot("boots-1-front", (.42, .95, .62), (0, .02, .17)); shot("boots-2-side", (-1.05, .10, .42), (0, .02, .18)); shot("boots-3-behind", (.45, -.92, .72), (0, 0, .18))
    if "look" not in sys.argv: N.hide_render, F.hide_render = True, False; shot("boots-far", (.42, .95, .62), (0, .02, .17))
