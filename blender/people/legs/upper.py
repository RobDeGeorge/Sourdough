"""The upper half of a whole person: the same tops as on the character page, down over the waistband and with whole sleeves, and the
gloves that end them. Arms stand off a little in the rest pose, so that nothing sticks to the trunk when they move. z up, looking along +y."""
import numpy as np
from land import mix, smooth
from sculpt import Clay, cut, join, keep, melt
from dress import g, dark, ridge
from face import bump
import tops
V = lambda *a: np.array(a, float); unit = lambda a: np.asarray(a, float) / (np.linalg.norm(a) + 1e-12)
HEM = .900
SHO = {k: V(k * .165, -.016, 1.345) for k in (-1, 1)}; OUT = {k: unit(V(k * .50, -.02, -.86)) for k in (-1, 1)}; FORE = {k: unit(V(k * .46, .10, -.88)) for k in (-1, 1)}
ELB = {k: SHO[k] + OUT[k] * .280 for k in (-1, 1)}; WRI = {k: ELB[k] + FORE[k] * .250 for k in (-1, 1)}
S = {-1: "l", 1: "r"}
BONES = [("spine", "hips", V(0, -.005, 1.03), V(0, -.010, 1.18)), ("chest", "spine", V(0, -.010, 1.18), V(0, -.014, 1.41)), ("neck", "chest", V(0, -.014, 1.41), V(0, -.005, 1.52)), ("head", "neck", V(0, -.005, 1.52), V(0, -.005, 1.70))]
for k in (-1, 1):
    n = S[k]; BONES += [(f"upper_half_{n}", "chest", SHO[k], SHO[k] + OUT[k] * .08), (f"upper_{n}", "chest", SHO[k], ELB[k]), (f"fore_half_{n}", f"upper_{n}", ELB[k], ELB[k] + FORE[k] * .08), (f"fore_{n}", f"upper_{n}", ELB[k], WRI[k]), (f"hand_{n}", f"fore_{n}", WRI[k], WRI[k] + FORE[k] * .09)]
NAMES = ["hips"] + [b[0] for b in BONES]; AT = {n: i for i, n in enumerate(NAMES)}
def step3(h, wide):
    t = np.clip((h / wide + 1) / 2, 0, 1); t = t * t * (3 - 2 * t); a = np.clip(2 * t - 1, 0, 1); c = np.clip(1 - 2 * t, 0, 1); return a, 1 - a - c, c
def weights(P):
    W = np.zeros((len(P), len(NAMES))); z = P[:, 2]; arm = np.zeros(len(P))
    for k in (-1, 1):
        n = S[k]; along = (P - SHO[k]) @ OUT[k]; side = np.linalg.norm(P - SHO[k] - np.outer(np.clip(along, 0, .28), OUT[k]), axis=1); f = (P - ELB[k]) @ unit(OUT[k] + FORE[k])
        far = np.linalg.norm(P - ELB[k] - np.outer(np.clip((P - ELB[k]) @ FORE[k], 0, .5), FORE[k]), axis=1); near = np.minimum(side, far)
        x = k * P[:, 0]; edge = .128 + .40 * np.clip(1.235 - z, 0, 1); wide = .024 + .030 * smooth(1.20, 1.33, z)   # through the shoulder, and below the armpit between trunk and sleeve
        t = np.clip((x - edge) / wide / 2 + .5, 0, 1); up = smooth(.45, 1., t); half = (smooth(0, .55, t) - up).clip(0)
        a, b, c = step3(-f, .058); hand = smooth(-.012, .012, (P - WRI[k]) @ FORE[k])
        W[:, AT[f"upper_half_{n}"]] += half; W[:, AT[f"upper_{n}"]] += up * a; W[:, AT[f"fore_half_{n}"]] += up * b; W[:, AT[f"fore_{n}"]] += up * c * (1 - hand); W[:, AT[f"hand_{n}"]] += up * c * hand; arm += half + up
    rest = 1 - arm; hip = smooth(1.07, .97, z); ch = smooth(1.12, 1.24, z); neck = smooth(1.415, 1.475, z) * (np.abs(P[:, 0]) < .1)
    W[:, 0] += rest * hip; W[:, 1] += rest * (1 - hip) * (1 - ch); W[:, 2] += rest * (1 - hip) * ch * (1 - neck); W[:, 3] += rest * (1 - hip) * ch * neck
    order = np.argsort(-W, 1)[:, 4:]; np.put_along_axis(W, order, 0, 1); W[W < .004] = 0; return W / W.sum(1, keepdims=True)
def body(s, big=0., slope=0.):
    chest = melt(s.ball((0, -.006, 1.205), (.158 + big, .120 + big, .235)), s.ball((0, .022, 1.255), (.128 + big, .104 + big, .115)), .05)
    yoke = s.limb([(-.152, -.018, 1.338 - slope), (-.060, -.022, 1.396), (.060, -.022, 1.396), (.152, -.018, 1.338 - slope)], [.050 + big, .046 + big, .046 + big, .050 + big]); b = melt(chest, yoke, .055)
    q = np.hypot(s.x / (.150 + big), (s.y + .006) / (.112 + big)); flare = 1 + .10 * smooth(1.06, .92, s.z); trunk = keep((q / flare - 1) * .122, np.abs(s.z - 1.02) - .17); b = melt(b, trunk, .05)
    for k in (-1, 1):
        b = melt(b, s.limb([SHO[k] - V(0, 0, slope), ELB[k], WRI[k] - FORE[k] * .004], [.055 + big, .047 + big, .036 + big * .8]), .026)
    return b
def clay(step=.0034): return Clay((-.500, -.175, HEM - .012), (.500, .185, 1.530), .0036)
def folds(s, b, much=1., seed=3):
    b = tops_folds(s, b, much, seed); low = smooth(1.12, 1.0, s.z) * (np.abs(s.x) < .19); b = b - much * .0042 * ridge(s.z * 30 + s.x * 9 + s.noise(.09, seed + 7) * 1.8) * low
    for k in (-1, 1):   # cloth gathers at the elbow and above the cuff
        f = (s.x - ELB[k][0]) * FORE[k][0] + (s.y - ELB[k][1]) * FORE[k][1] + (s.z - ELB[k][2]) * FORE[k][2]; on = (k * s.x > .19)
        b = b - on * much * ridge(f * 46 + s.noise(.05, seed + 9 + k) * 1.7) * (.0040 * np.exp(-(f / .06) ** 2) + .0030 * np.exp(-((f - .205) / .035) ** 2))
    return b
def finish(s, b):
    b = keep(b, HEM + .004 * np.sin(s.x * 26) + .003 * np.sin(s.y * 40 + 1) - s.z)
    for k in (-1, 1): b = keep(b, np.where(k * s.x > .19, (s.x - WRI[k][0]) * FORE[k][0] + (s.y - WRI[k][1]) * FORE[k][1] + (s.z - WRI[k][2]) * FORE[k][2] - .004, -1))
    return b
tops_folds = tops.folds
def make(name):
    keepers = {k: getattr(tops, k) for k in ("bust", "clay", "folds", "finish", "LOW")}
    try:
        tops.bust, tops.clay, tops.folds, tops.finish, tops.LOW = body, clay, folds, finish, HEM; out = tops.ALL[name]()
    finally:
        for k, v in keepers.items(): setattr(tops, k, v)
    return out if isinstance(out, tuple) else (out,)
def gloves(kind):   # "grip": round a stick; "rest": loose, as on the lever and at one's side
    out = []
    for k in (-1, 1):
        d = FORE[k]; fwd = unit(V(0, 1, 0) - d * d[1]); inn = unit(np.cross(d, fwd)) * 1.; inn = inn if inn[0] * k < 0 else -inn   # fingers' way, ahead, towards the body
        W = WRI[k]; at = lambda a, b, c: W + d * a + fwd * b + inn * c
        s = Clay(np.minimum.reduce([at(-.075, -.07, -.05), at(.20, .07, .08), at(-.075, .07, .08), at(.2, -.07, -.05)]) - .02, np.maximum.reduce([at(-.075, -.07, -.05), at(.20, .07, .08), at(-.075, .07, .08), at(.2, -.07, -.05)]) + .02, .0022)
        h = s.limb([at(.012, 0, 0), at(.080, .012, .004)], [.027, .030]); h = melt(h, s.limb([at(.040, -.020, .004), at(.080, -.026, .006)], [.022, .019]), .02)
        flat = (s.x - W[0]) * inn[0] + (s.y - W[1]) * inn[1] + (s.z - W[2]) * inn[2]; h = keep(h, np.abs(flat - .003) - .0195)
        curl = (1.02, 1.12, 1.05) if kind == "grip" else (.34, .46, .30)
        for i, (L, r) in enumerate(((.92, .0104), (1.02, .0108), (.97, .0104), (.78, .0094))):
            c = .033 - .0215 * i; p = at(.082 - .004 * abs(i - 1), c, .003); a = .12 + .05 * i; pts = [p]
            for j, seg in enumerate((.044, .027, .021)): a += curl[j] * (1 + .10 * np.sin(i * 2.3 + j)); q = pts[-1] + (d * np.cos(a) + inn * np.sin(a)) * seg * L + fwd * (-.0015 * i + .001); pts.append(q)
            h = melt(h, s.limb(pts, [r * 1.10, r, r * .95, r * .86]), .0048)
        t = (at(.022, .026, .008), at(.050, .046, .022), at(.074, .044, .040), at(.092, .030, .050)) if kind == "grip" else (at(.022, .026, .008), at(.052, .050, .016), at(.080, .056, .022), at(.102, .054, .026)); h = melt(h, s.limb(t, [.0165, .0135, .0120, .0100]), .009)
        cuff = s.limb([at(-.060, 0, 0), at(.012, 0, 0)], [.0440, .0330]); al = (s.x - W[0]) * d[0] + (s.y - W[1]) * d[1] + (s.z - W[2]) * d[2]; cuff = keep(cuff - .0014 * ridge(al * 60 + s.noise(.03, 3)), -.052 - al); h = melt(h, cuff, .008)
        h = h - .0008 * s.noise(.012, 5 + k)
        def dye(p, n, W=W, d=d):
            c = V(.105, .052, .024) * (1 + .22 * g(p, .012) + .16 * g(p, .05, 4)); a = ((p - W) @ d)[:, None]; c = mix(c, c * 1.7, smooth(.3, .8, g(p, .02, 9)) * .45); c = c * (1 - .5 * np.exp(-((a + .044) / .0018) ** 2)); return c * dark(p, n)
        out.append(s.mesh(f"Glove_{kind.title()}_{S[k].upper()}", h, dye, "PaintBoot", faces=4200))
    return out
