"""Tops for the character page and the card: seen to the breast. One size for all heads, whose necks are alike from the jaw down."""
import numpy as np
from land import mix, smooth
from sculpt import Clay, cut, join, keep, melt, noise3
from face import bump
from dress import g, dark, ridge, OCHRE, HORN
N_, LOW = -.014, 1.165
OILC = np.array((.46, .235, .030)); WOOL, LINEN, TWEED = np.array((.030, .052, .088)), np.array((.52, .46, .36)), np.array((.105, .078, .050))
def bust(s, big=0., slope=0.):   # chest, shoulders and the beginning of the arms, cut off below what is seen
    chest = melt(s.ball((0, -.006, 1.205), (.158 + big, .120 + big, .235)), s.ball((0, .022, 1.255), (.128 + big, .104 + big, .115)), .05); yoke = s.limb([(-.152, -.018, 1.338 - slope), (-.060, -.022, 1.396), (.060, -.022, 1.396), (.152, -.018, 1.338 - slope)], [.050 + big, .046 + big, .046 + big, .050 + big]); b = melt(chest, yoke, .055)
    for x in (-1, 1): b = melt(b, s.limb([(x * .160, -.014, 1.330 - slope), (x * .200, -.022, 1.130)], [.053 + big, .053 + big]), .024)
    for x in (-1, 1): b = b + .0040 * bump(np.abs(x * s.x - .150 - .10 * (1.36 - s.z)) * .9, .006) * smooth(1.18, 1.24, s.z) * (np.abs(s.x) > .1)
    return b
def folds(s, b, much=1., seed=3):
    for x, tilt in ((-1, 1.), (1, 1.25)):
        for k in range(3): pull = s.limb([(x * .030, .118, 1.290 - k * .034), (x * .140, .070, 1.318 - k * .050 * tilt)], [0., 0.]); b = b - much * (.0034 * bump(pull, .0085) - .0022 * bump(pull - .016, .008))
        b = b - much * .0045 * ridge(s.z * 34 + s.y * 22 * x + s.noise(.10, seed + 4) * 1.6) * smooth(.150, .180, x * s.x) * smooth(1.34, 1.27, s.z)
    return b + much * (s.noise(.100, seed) * .0045 + s.noise(.042, seed + 1) * .0020)
def clay(step=.0034): return Clay((-.262, -.180, LOW - .012), (.262, .190, 1.530), step)
def finish(s, b): return keep(b, LOW + .004 * np.sin(s.x * 30) - s.z)
def near_(s, field, p):   # a field read between its grid points, so that colours have clean edges
    q = np.clip((p - s.lo) / s.step, 0, np.array(field.shape) - 1.001); i = q.astype(int); f = q - i; o = 0
    for dx in (0, 1):
        for dy in (0, 1):
            for dz in (0, 1): o = o + field[i[:, 0] + dx, i[:, 1] + dy, i[:, 2] + dz] * np.abs(1 - dx - f[:, 0]) * np.abs(1 - dy - f[:, 1]) * np.abs(1 - dz - f[:, 2])
    return o[:, None]
def cable(u, z, wide, turn):   # two strands winding round each other: how high they stand, -1..1
    w = np.sin(z * 2 * np.pi / turn); one, two = np.exp(-((u - wide * .5 * w) / (wide * .42)) ** 2), np.exp(-((u + wide * .5 * w) / (wide * .42)) ** 2); over = np.cos(z * 2 * np.pi / turn); return np.maximum(one * (.78 + .22 * over), two * (.78 - .22 * over))
def gansey():
    s = clay(.0024); b = folds(s, bust(s, .005), .6); t = np.arctan2(s.x, s.y - N_); ax = np.abs(s.x); trunk = smooth(.158, .148, ax); f = 0
    for u0 in (0., .062, .118): f = f + cable(ax - u0, s.z + u0 * .4, .021, .058)   # cables, and a purl ditch on both sides of each
    ditch = sum(np.exp(-((np.abs(ax - u0) - .0185) / .0035) ** 2) for u0 in (0., .062, .118)); moss = np.sin(ax * 2 * np.pi / .0098) * np.sin(s.z * 2 * np.pi / .0105)
    away = np.prod([smooth(.016, .022, np.abs(ax - u0)) for u0 in (0., .062, .118)], 0); up = smooth(1.425, 1.405, s.z); b = b - trunk * up * (.0056 * f - .0022 * ditch + .0011 * moss * away)
    b = b - .0017 * np.sin(s.z * 2 * np.pi / .0125 + .25 * np.sin(s.y * 60)) * smooth(.158, .172, ax)
    ribs = lambda k: .0021 * np.cos(t * 30); roll = s.ring((0, N_ + .004, 1.446), (.0665, .0645), .0150, 1.45); top = s.ring((0, N_ + .004, 1.470), (.0655, .0635), .0125, 1.45); neck = melt(roll, top, .005) - ribs(0) + .003 * np.sin(t * 2 + 1) * bump(s.z - 1.455, .02); b = melt(b, neck, .007); high = trunk * up * f
    def dye(p, n):
        h = near_(s, high, p); c = WOOL * (1 + .20 * g(p, .006) + .14 * g(p, .05, 6)); c = c * (.66 + .50 * np.clip(h, 0, 1)); th = np.arctan2(p[:, :1], p[:, 1:2] - N_); c = c * np.where(p[:, 2:3] > 1.425, .80 + .26 * np.cos(th * 30), 1); c = mix(c, np.array((.085, .105, .13)), smooth(.35, .8, g(p, .035, 12)) * .25); return c * dark(p, n)
    return s.mesh("Top_Gansey", finish(s, b), dye, "PaintWool", faces=30000)
def oilskin():
    s = clay(); b = folds(s, bust(s, .013, -.004), 1.55, 11); lap = .034 + .004 * np.sin(s.z * 9); f = s.y > .03; b = b - .0060 * smooth(lap + .004, lap - .003, s.x) * smooth(lap - .085, lap - .060, s.x) * f + .0048 * bump(s.x - lap - .006, .005) * f
    cape = smooth(1.262 - .02 * np.cos(np.arctan2(s.x, s.y) * 2), 1.268 - .02 * np.cos(np.arctan2(s.x, s.y) * 2), s.z); b = b - .0062 * cape   # the second layer over the shoulders
    col = s.ring((0, N_ - .002, 1.452), (.083, .078), .0085, 3.6) ; col = keep(col, -(s.y - .040 - .5 * (1.50 - s.z)) * 0 - 1 + 0 * s.x); gap = np.maximum(np.abs(s.x) - .016 - .30 * np.maximum(s.z - 1.420, 0), .02 - s.y); col = cut(col, gap, .004); b = melt(b, col, .006)
    under = s.ring((0, N_ + .002, 1.446), (.063, .061), .011, 1.7) - .0010 * np.sin(np.arctan2(s.x, s.y - N_) * 40); b = join(b, under)
    clasps = None
    for z in (1.385, 1.305, 1.225):
        y = .118 + .075 * np.clip((1.40 - z) / .1, 0, 1) * .45; i, k = int(round((lap[0, 0, 0] * 0 + .022 - s.lo[0]) / s.step)), int(round((z - s.lo[2]) / s.step)); y = s.lo[1] + s.step * np.max(np.nonzero(b[i, :, k] < 0)[0]); bar = s.limb([(-.004, y + .003, z), (.050, y + .003, z)], [.0050, .0050]); clasps = bar if clasps is None else join(clasps, bar)
    s.clasps = clasps; b = melt(b, clasps, .002)
    def dye(p, n):
        x, y, z = p[:, 0:1], p[:, 1:2], p[:, 2:3]; c = OILC * (1 + .12 * g(p, .10) + .07 * g(p, .012, 3)); c = mix(c, c * (.46, .42, .5), smooth(.25, .8, g(p, .07, 19) + .4 * g(p, .025, 20)) * .7); e = 1.262 - .02 * np.cos(np.arctan2(x, y) * 2); c = c * (1 - .5 * bump(z - e - .010, .0030)) * (1 - .45 * bump(x - lap[0, 0, 0] - .004, .004) * (y > .03)); inner = (np.hypot(x, y - N_) < .0765) & (z > 1.425); c = np.where(inner, np.array((.20, .175, .135)) * (1 + .2 * g(p, .006)), c)
        for zc in (1.385, 1.305, 1.225): c = np.where((np.abs(z - zc) < .0062) & (x > -.010) & (x < .056) & (y > .08), HORN * 1.8, c)
        return c * dark(p, n)
    return s.mesh("Top_Oilskin", finish(s, b), dye, "PaintWool", faces=17000)
def shirt():   # linen with a turned-down collar, open at the throat; a tweed waistcoat over it
    s = clay(.0026); b = folds(s, bust(s, .002), 1.2, 23); t = np.arctan2(s.x, s.y - N_); ax = np.abs(s.x); rad = np.hypot(s.x * .985, s.y - N_ - .003); front = np.cos(t)
    top = 1.462; cone = np.abs(rad - (.0635 + .34 * np.maximum(top - s.z, 0) + .10 * np.maximum(front, 0) * np.maximum(top - s.z, 0))); cone = np.maximum(cone_ := rad - (.0635 + .34 * np.maximum(top - s.z, 0) + .10 * np.maximum(front, 0) * np.maximum(top - s.z, 0)), -cone_ - .018 * smooth(1.450, 1.432, s.z)) - .0042; low = 1.424 - .044 * smooth(.35, .93, front); leaf = keep(keep(cone, s.z - top), low - s.z); leaf = cut(leaf, keep(ax - .009 - .72 * np.maximum(top - s.z, 0), .02 - s.y), .006)
    stand = keep(np.abs(rad - .0615) - .0042, np.abs(s.z - 1.440) - .021); stand = cut(stand, keep(ax - .009, .02 - s.y), .002); b = melt(b, stand, .004); throat = keep(ax - .004 - .30 * np.maximum(s.z - 1.375, 0), .03 - s.y); b = b + .0060 * smooth(.003, -.002, throat); b = b - .0022 * bump(s.x - .014, .0030) * (s.y > .03) * (s.z < 1.375); b = melt(b, leaf, .0045)
    neckline = np.where(s.y > N_, .012 + .46 * np.maximum(s.z - 1.235, 0) - .35 * np.maximum(s.z - 1.36, 0), .30 - 4.2 * np.maximum(s.z - 1.385, 0)); hole = .142 + .16 * np.maximum(1.27 - s.z, 0); inner = np.where(s.y > N_, neckline - ax, ax * 0 + s.z - 1.436); edge_ = np.maximum(inner, ax - hole); body = bust(s, .0095) + s.noise(.09, 31) * .0020
    vest = keep(body - .0030 * bump(edge_ + .0045, .0042), edge_); lapf = (s.y > .03) & (s.z < 1.262); vest = vest - .0030 * smooth(.016, .009, s.x) * smooth(-.06, -.03, s.x) * lapf; rim = edge_
    def linen(p, n):
        x, y, z = p[:, 0:1], p[:, 1:2], p[:, 2:3]; lin = LINEN * (1 + .07 * g(p, .05) + .06 * g(p, .006, 7)); lin = mix(lin, lin * (.72, .66, .56), smooth(.2, .8, g(p, .06, 5)) * .40); lin = lin * (1 - .45 * np.exp(-((x - .008) / .0014) ** 2) * (y > .03) * (z < 1.37))
        for zc in (1.345, 1.300): lin = np.where((np.hypot(x - .014, z - zc) < .0048) & (y > .03), np.array((.62, .58, .50)), lin)
        return lin * dark(p, n) * mix(.45, 1, smooth(-.002, .010, near_(s, vest, p)))   # in the shade of the waistcoat's edge
    def tweed(p, n):
        x, y, z = p[:, 0:1], p[:, 1:2], p[:, 2:3]; tw = TWEED * (1 + .10 * np.sin(z * 2 * np.pi / .011) + .16 * g(p, .0055, 8) + .12 * g(p, .06, 9)); tw = tw * (1 - .45 * np.exp(-((near_(s, rim, p) + .0085) / .0016) ** 2)) * mix(.5, 1, smooth(0, -.0035, near_(s, rim, p)))
        for zc in (1.245, 1.200): tw = np.where((np.hypot(x, z - zc) < .0072) & (y > .03), HORN * 2.2, tw)
        return tw * dark(p, n)
    return s.mesh("Top_Shirt", finish(s, b), linen, "PaintWool", faces=22000), s.mesh("Top_Waistcoat", finish(s, vest), tweed, "PaintWool", faces=15000)
ALL = dict(gansey=gansey, oilskin=oilskin, shirt=shirt)
