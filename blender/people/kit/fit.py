"""Slim, middling and heavy bodies fitted to measured people: ANSUR II (US Army, 2012, 4082 men and 1986 women, public data),
means of those with a body mass index of 17-21, 22.5-25.5 and 33-42, everything as a share of the height. python3 fit.py"""
import sys, types, pathlib; H = pathlib.Path(__file__).resolve().parent; sys.path[:0] = [str(H), str(H / "lib")]; sys.modules.setdefault("bpy", types.ModuleType("bpy")); sys.dont_write_bytecode = True
import numpy as np, body, sliders, json
from math import pi
WHAT = ("chest deep", "waist deep", "seat deep", "thigh", "knee", "calf", "arm", "neck", "chest", "waist", "seat")
WANT = {("man", -1): (.119, .105, .114, .291, .201, .194, .167, .203, .514, .427, .502), ("man", 0): (.133, .120, .128, .331, .220, .212, .190, .217, .563, .484, .546), ("man", 1): (.167, .168, .164, .408, .260, .248, .232, .248, .682, .638, .649),
        ("woman", -1): (.130, .107, .123, .326, .217, .206, .161, .189, .518, .447, .561), ("woman", 0): (.146, .123, .137, .367, .241, .225, .181, .199, .562, .506, .612), ("woman", 1): (.186, .173, .176, .449, .290, .261, .229, .225, .685, .657, .726)}
b = body.Base(H / "data"); G = np.array(b.group("body")); P0, seg, _, _ = sliders.dressed(b); Q = [f for f in b.faces["body"]]
E = np.unique(np.sort(np.array([(f[i], f[(i + 1) % len(f)]) for f in Q for i in range(len(f))]), 1), axis=0); J = lambda P, n: P[b.group("joint-" + n)].mean(0)
def hull(p):
    p = p[np.lexsort((p[:, 1], p[:, 0]))]; o = []
    for q in (p, p[::-1]):
        s = []
        for x in q:
            while len(s) > 1 and (s[-1][0] - s[-2][0]) * (x[1] - s[-2][1]) - (s[-1][1] - s[-2][1]) * (x[0] - s[-2][0]) <= 0: s.pop()
            s.append(x)
        o += s[:-1]
    o = np.array(o); return np.linalg.norm(o - np.roll(o, 1, 0), axis=1).sum()
def cut(P, at, n, who):   # where the plane cuts the skin of these pieces, laid flat
    e = E[np.isin(seg[E], who).all(1)]; d = (P - at) @ n; e = e[d[e[:, 0]] * d[e[:, 1]] < 0]; t = d[e[:, 0]] / (d[e[:, 0]] - d[e[:, 1]]); q = P[e[:, 0]] + (P[e[:, 1]] - P[e[:, 0]]) * t[:, None]
    u = np.cross(n, (0, 1, 0)) if abs(n[1]) < .9 else np.array((1, 0, 0)); u = u / np.linalg.norm(u); return np.c_[q @ u, q @ np.cross(n, u)]
UP = np.array((0, 0, 1.))
def measure(P):
    z0, z1 = P[G][:, 2].min(), P[G][:, 2].max(); h = z1 - z0; at = lambda k: np.array((0, 0, z0 + k * h)); level = lambda k, w: cut(P, at(k), UP, w); deep = lambda q: np.ptp(q[:, 1]); s = 1 if P[seg == 1][:, 0].mean() > 0 else -1; k = "l" if J(P, "l-knee")[0] * s > 0 else "r"
    trunk, all_ = (0,), (0, 1, 7); ch = [level(k_, trunk) for k_ in np.arange(.70, .765, .01)]; wa = level(.605, trunk); se = [level(k_, all_) for k_ in np.arange(.47, .54, .01)]
    leg = lambda f, w: hull(cut(P, J(P, k + "-knee") * (1 - f) + J(P, k + "-upper-leg") * f, UP, w)); shin = [hull(cut(P, J(P, k + "-knee") * (1 - f) + J(P, k + "-ankle") * f, UP, (2,))) for f in np.arange(.2, .45, .04)]
    a, e = J(P, k + "-shoulder"), J(P, k + "-elbow"); n = (e - a) / np.linalg.norm(e - a); arm = 4; arm = arm if P[seg == 4][:, 0].mean() * s > 0 else 10; bi = max(hull(cut(P, a + (e - a) * f, n, (arm,))) for f in (.5, .6, .7)); ne = J(P, "neck"); hd = J(P, "head"); nk = min(hull(cut(P, ne + (hd - ne) * f, UP, trunk)) for f in (.2, .4, .6, .8))
    return np.array([max(map(deep, ch)), deep(wa), max(map(deep, se)), leg(.78, (1,)), leg(.22, (1,)), max(shin), bi, nk, max(map(hull, ch)), hull(wa), max(map(hull, se))]) / h
BASIS = ["torso/measure-bust-circ", "torso/torso-scale-depth", "torso/measure-waist-circ", "stomach/stomach-pregnant", "torso/measure-hips-circ", "buttocks/buttocks-volume", "legs/measure-thigh-circ", "legs/measure-knee-circ", "legs/measure-calf-circ", "arms/measure-upperarm-circ", "arms/measure-lowerarm-circ", "neck/measure-neck-circ"]
if __name__ == "__main__":
    have = []
    for t in BASIS:
        w = t.split("/")[1]; f = sorted(p.parent.name for p in (H / "data/targets").rglob(w + "-incr*")) or sorted(p.parent.name for p in (H / "data/targets").rglob(w + "-*")); print(t, f)
        if f: have.append(f[0] + "/" + w)
    ends = {t: (sliders.move(b, t, 1.), sliders.move(b, t, -1.)) for t in have}; out = {}
    for sex in ("man", "woman"):
        base = {}
        for build in (0, -1, 1):
            who = dict(woman=float(sex == "woman"), age=30, muscle=.5, weight=.5 + build * .5, tall=172, roots=dict(caucasian=1, african=1, asian=1)); B = b.points + body.grown(b, who) + base.get("d", 0); want = np.array(WANT[sex, build]); x = np.zeros(len(have))
            D = lambda x: sum((ends[t][0] if v > 0 else ends[t][1]) * abs(v) for t, v in zip(have, x)); m = lambda x: np.log(measure(body.ours(B + D(x))) / want); w = np.array([1.2, 1.2, 1.2, 1, .8, 1, .8, .7, .7, .8, .8]); first = m(x)
            for _ in range(7):
                r = m(x); A = np.array([(m(x + d) - r) / .06 for d in np.eye(len(have)) * .06]).T; reg = .035; M = np.r_[A * w[:, None], reg * np.eye(len(have))]; y = np.r_[-r * w, -reg * x]; x = np.clip(x + .8 * np.linalg.lstsq(M, y, rcond=None)[0], -1.3, 1.3)
                if "stomach/stomach-pregnant" in have: i = have.index("stomach/stomach-pregnant"); x[i] = np.clip(x[i], 0, .45)
            if build == 0: base["d"] = D(x)
            out[f"{sex} {build}"] = {t: round(float(v), 2) for t, v in zip(have, x) if abs(v) > .03}; print(sex, build, out[f"{sex} {build}"]); print("   was off by %", dict(zip(WHAT, (100 * first).round().astype(int).tolist()))); print("   now off by %", dict(zip(WHAT, (100 * m(x)).round().astype(int).tolist())), flush=True)
    json.dump(out, open(H / "fit.json", "w"), indent=1)
