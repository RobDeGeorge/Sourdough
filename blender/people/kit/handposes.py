"""Shapes of a hand as degrees per finger joint, from the makers' rest: python3 handposes.py <skin.npz> <who> <out.json>   (run in ~/mindtide-work/models/kit)
A finger (2 to 5): [bend at the knuckle, aside (+ towards the thumb), bend at the middle joint, bend at the last]. The thumb: [bend, away from the palm, roll] at its root, bend, bend.
Bends are plus towards the palm. Axes, at rest: finger_axes(). For the right hand; the left is its mirror. The grip is found, not guessed: every joint closes until the skin touches the rod."""
import json, pathlib, sys, types, numpy as np
sys.path[:0] = ["lib", str(pathlib.Path(__file__).resolve().parent)]; sys.dont_write_bytecode = True; sys.modules.setdefault("bpy", types.ModuleType("bpy")); import body, real, where
from joints import GAME; from hands import frame, knuckle
unit = lambda v: v / np.linalg.norm(v); BONES = ["hand"] + [f"{f}-{i}" for f in range(1, 6) for i in (1, 2, 3)]
def about(a, deg): t = np.radians(deg); x, y, z = a; K = np.array([[0, -z, y], [z, 0, -x], [-y, x, 0]]); return np.eye(3) + np.sin(t) * K + (1 - np.cos(t)) * K @ K
class Hand:
    def __init__(h, skin, who):
        b = body.Base(pathlib.Path("data")); P = GAME(real.person(b, json.load(open(f"people/{who}.json")))[0]); d = np.load(skin); on = lambda v: np.einsum("ij,ij...->i...", d["by"], v[d["of"]]); P = P + np.median((d["P"] - on(P))[d["P"][:, 1] < 1.3], axis=0)
        h.J = lambda j: P[b.group("joint-r-" + j)].mean(0); full = lambda j: h.J(j[2:]); h.n = frame(full, "r"); w = h.J("hand"); near = np.linalg.norm(d["P"] - h.J("finger-3-1"), axis=1) < .17; h.k = np.where(near)[0]; new = np.full(len(d["P"]), -1); new[h.k] = np.arange(len(h.k)); h.F = d["F"][near[d["F"]].all(1)]; h.F0 = h.F; h.F = new[h.F]; h.P = d["P"][h.k]; h.wrist = w
        raw = json.load(open(where.weights()))["weights"]; W = np.zeros((len(P), len(BONES)))
        for name, rows in raw.items():
            if not name.endswith(".R"): continue
            i = BONES.index(name[6:-2]) if name.startswith("finger") else 0
            for v, x in rows: W[int(v), i] += x
        W = on(W)[h.k]; W[:, 0] += np.maximum(0, 1 - W.sum(1)); h.W = W / W.sum(1, keepdims=True); h.size = np.linalg.norm(h.J("finger-3-1") - w) / .069
        # The finger bends at its knuckle(), and the skin over that goes along.
        J0 = h.J; root = {f: knuckle(lambda j: J0(j[2:]), f) for f in range(2, 6)}; h.J = lambda j: root[int(j[7])] if j[:7] == "finger-" and j[8:] == "-1" and j[7] != "1" else J0(j)
        across = unit(root[5] - root[2]); share, t = [], []
        for f in range(2, 6): d = h.P - root[f]; a = unit(J0(f"finger-{f}-2") - root[f]); side = d @ across - (d @ a) * (a @ across); share.append(np.exp(-(side / .009) ** 2) + 1e-9); t.append(np.clip((d @ a + .009) / .022, 0, 1))
        share = np.array(share) / np.sum(share, 0); t = np.array(t); t = t * t * (3 - 2 * t); own = h.W[:, 0].copy()
        for k, f in enumerate(range(2, 6)): m = own * share[k] * t[k]; h.W[:, 0] -= m; h.W[:, BONES.index(f"{f}-1")] += m
        h.axes = {}
        for f in range(1, 6):
            p = [h.J(f"finger-{f}-{i}") for i in range(1, 5)]
            for i in (1, 2, 3):
                a = unit(p[i] - p[i - 1])
                if f == 1: c = unit(p[3] - p[1]); u = p[2] - p[1]; u = unit(u - c * (u @ c)); u = unit(u - a * (u @ a))
                else: u = unit(h.n - a * (h.n @ a))
                h.axes[f, i] = (unit(np.cross(a, u)) * -1, u, a)   # bend, aside, along
    def bones(h, pose):
        T = {"hand": (np.eye(3), np.zeros(3))}
        for f in range(1, 6):
            v = pose[str(f)]; up = T["hand"]
            for i in (1, 2, 3):
                bend, aside, along = h.axes[f, i]; q = (v[0], v[1], v[2]) if f == 1 and i == 1 else (v[0], v[1], 0) if i == 1 else (v[i + 1] if f == 1 else v[i], 0, 0); p = h.J(f"finger-{f}-{i}")
                R = up[0] @ about(aside, q[1]) @ about(along, q[2]) @ about(bend, q[0]); o = up[0] @ p + up[1] - R @ p; up = T[f"{f}-{i}"] = (R, o)
        return T
    def skin(h, pose, only=slice(None)): T = h.bones(pose); P, W = h.P[only], h.W[only]; return sum(W[:, i:i + 1] * (P @ T[n][0].T + T[n][1]) for i, n in enumerate(BONES) if W[:, i].any())
def level(): return {"1": [0., 0, 0, 0, 0]} | {str(f): [0., 0, 0, 0] for f in range(2, 6)}
TOGETHER = {2: -2., 3: 0., 4: 6., 5: 11.}   # a closed hand's fingers lie side by side
def grip(h, deep=.038, broad=.038):
    """A fist round a handle, `deep` from the palm outwards the way the knuckles point, `broad` across that. It runs aslant, from the root of the first finger to the heel of the hand under the little one.
    The last joints wrap on until the tips press in; the thumb comes over the other way and lies on the first two fingers."""
    a, z, w = h.J("finger-2-1"), h.J("finger-5-1"), h.wrist; e1 = unit(z - a - h.n * ((z - a) @ h.n)); e2 = unit(np.cross(h.n, e1)); e2 = e2 * np.sign((a - w) @ e2); t0, t1 = h.J("finger-1-1"), h.J("finger-1-2"); far = np.linalg.norm(h.P - t0 - np.outer(np.clip((h.P - t0) @ (t1 - t0) / ((t1 - t0) @ (t1 - t0)), 0, 1), t1 - t0), axis=1); palm = np.where((h.W[:, 0] > .97) & (far > .030) & ((h.P - (a + z) / 2) @ e2 > -.040))[0]; front = -h.n; rng = np.random.default_rng(1)
    seg = {(f, i): np.where(h.W[:, BONES.index(f"{f}-{i}")] > .6)[0] for f in range(1, 6) for i in (1, 2, 3)}
    def off(X, o, way):   # how far outside the handle
        out = unit(e2 - way * (e2 @ way)); side = np.cross(way, out); q = np.stack([(X - o) @ out, (X - o) @ side], 1); A = np.array((deep, broad)) / 2; k = np.linalg.norm(q / A, axis=1); return k * (k - 1) / (np.linalg.norm(q / A ** 2, axis=1) + 1e-9)
    out_ = lambda way: unit(e2 - way * (e2 @ way))
    fit = lambda v, gap, give=.0015: 1000 * (gap * max(v, 0) + 5 * max(0, -v - give))   # skin gives way
    def search(cost, x, lo, hi, wide_, rounds):
        now = cost(x)
        for k in range(rounds):
            y = np.clip(x + rng.normal(size=len(x)) * wide_ * max(.05, .99 ** k), lo, hi); c = cost(y)
            if c < now: x, now = y, c
        return x, now
    def fingers(o, way, pose, rounds):
        total = 0
        for f in range(2, 6):
            def cost(x):
                pose[str(f)] = [x[0], TOGETHER[f], x[1], x[2]]; A = [h.skin(pose, seg[f, i]) for i in (1, 2, 3)]; v = [off(q, o, way).min() for q in A]; c = [q.mean(0) - o for q in A]; r = min(deep, broad) / 2
                round_ = 3000 * (max(0, r * .8 - c[1] @ out_(way)) + max(0, r * .7 - c[2] @ front) + max(0, c[2] @ out_(way) - r * .9))   # round the handle, not under it
                return round_ + fit(v[0], .4) + fit(v[1], 1.) + fit(v[2], 1.5) + .02 * abs(x[0] - x[1]) + .03 * abs(x[2] - .6 * x[1])
            x, c = min((search(cost, np.array(q), np.array((10., 20, 10)), np.array((90., 105, 65)), 14., rounds) for q in ((60., 60, 40), (75., 45, 35))), key=lambda q: q[1]); cost(x); pose[str(f)] = [round(float(x[0]), 1), TOGETHER[f], round(float(x[1]), 1), round(float(x[2]), 1)]; total += c
        return total
    heel = palm[(h.P[palm] - z) @ e1 > -.014]   # the side of the little finger: it has to lie on the handle too
    def place(slant, down, tilt):
        way = unit(e1 - slant * e2 + tilt * h.n); o = (a + z) / 2 - e2 * down; lo, hi = -.02, .08
        for _ in range(30): m = (lo + hi) / 2; hit = off(h.P[palm], o - h.n * m, way).min() < -.0035; lo, hi = (m, hi) if hit else (lo, m)
        return o - h.n * hi, way
    loose = lambda o, way: 1000 * max(0., off(h.P[heel], o, way).min())
    def judged(s, d, t): o, way = place(s, d, t); return fingers(o, way, level(), 45) + 2.5 * loose(o, way)
    tried = sorted((judged(s, d, t), s, d, t) for s in (.08, .20, .32) for d in (-.010, 0., .010) for t in (-.2, -.1, 0., .1, .2)); best = tried[0]; print("best places", [tuple(round(float(v), 3) for v in t) for t in tried[:4]])
    o, way = place(*best[1:]); print("palm by the little finger above the handle: %.1f mm" % loose(o, way)); pose = level(); fingers(o, way, pose, 400); S = h.skin(pose); G = h.F; nor = np.zeros_like(S); f_ = np.cross(S[G[:, 1]] - S[G[:, 0]], S[G[:, 2]] - S[G[:, 0]]); [np.add.at(nor, G[:, i], f_) for i in range(3)]; nor /= np.linalg.norm(nor, axis=1)[:, None] + 1e-12
    rest = np.where((h.W[:, 4:].sum(1) > .5) | (h.W[:, 0] > .97))[0][::2]; O, ON = S[rest], nor[rest]; two = h.W[rest][:, [BONES.index("2-2"), BONES.index("3-2")]].sum(1) > .6; lie = O[two]
    def cost(x):
        pose["1"] = x.tolist(); T = h.bones(pose); t = {i: h.skin(pose, seg[1, i])[::2] for i in (1, 2, 3)}; c = fit(off(t[2], o, way).min(), .5) + fit(off(t[3], o, way).min(), .1) + fit(off(t[1], o, way).min(), .1)
        for i in (2, 3):
            D = ((t[i][:, None] - O[None]) ** 2).sum(2); j = D.argmin(1); d = np.sqrt(D.min(1)); near = d < .012; inside = np.where(near, ((t[i] - O[j]) * ON[j]).sum(1), 1.); c += 4000 * max(0, -inside.min() - .0008)
        c += 3000 * max(0, broad * .3 - (t[3].mean(0) - o) @ front) + 1200 * max(0, np.sqrt(((t[3][:, None] - lie[None]) ** 2).sum(2)).min() - .0005); m = t[3].mean(0) - o; m = unit(m - way * (m @ way)); back = T["1-3"][0] @ h.axes[1, 3][1]; return c + 14 * (1 - back @ m) + .02 * np.abs(x * (1, 1, 1, .6, .6)).sum()
    lo, hi = np.array((0., -20, -25, 0, 0)), np.array((50., 30, 40, 60, 80)); x, c = min((search(cost, np.array(q), lo, hi, 14., 600) for q in ((20., 0, 20, 30, 30), (40., 20, 40, 30, 30), (40., 20, -40, 30, 30), (20., -20, -20, 30, 40), (50., -10, 0, 40, 50))), key=lambda q: q[1]); cost(x); print("thumb misfit %.1f" % c)
    pose["1"] = [round(float(v), 1) for v in x]; S = h.skin(pose); return pose, dict(middle=o, way=way, out=unit(e2 - way * (e2 @ way)), deep=deep, broad=broad, gaps={n: round(float(off(S[h.W[:, i] > .6], o, way).min() * 1e3), 1) for i, n in enumerate(BONES)})
FIXED = {   # hanging, laid flat, pointing: from photographs of hands at rest, less than a hand can
    "hanging": {"1": [8, -4, 6, 8, 12], "2": [14, -3, 16, 8], "3": [18, 0, 20, 10], "4": [22, 2, 24, 12], "5": [24, 5, 26, 12]},
    "flat": {"1": [-4, 0, 0, -4, -6], "2": [-14, -2, -14, -8], "3": [-16, 0, -16, -8], "4": [-16, 1, -16, -8], "5": [-14, 2, -14, -8]},
    "pointing": {"1": [22, 6, 20, 30, 38], "2": [-4, 0, -6, -4], "3": [66, 0, 82, 42], "4": [70, 0, 84, 44], "5": [70, 2, 80, 44]}}
if __name__ == "__main__":
    h = Hand(sys.argv[1], sys.argv[2]); poses, rods = dict(FIXED), {}
    for name, size in dict(grip=(.038, .038), sword=(.035, .028)).items(): poses[name], r = grip(h, *size); rods[name] = {k: v.tolist() if hasattr(v, "tolist") else v for k, v in r.items() if k != "gaps"}; print(name, poses[name]); print("  skin above the handle, mm:", r["gaps"])
    json.dump(dict(poses=poses, rods=rods), open(sys.argv[3], "w"), indent=1)
