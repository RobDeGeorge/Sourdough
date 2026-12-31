"""The skin of a hand as layers, one picture for everybody and both hands: python3 handskin.py <out folder>   (run in ~/mindtide-work/models/kit)
hand-m.png: blood (knuckles, tips), folds, nails, palm. hand-h.png: height, 128 = level, 1 = 0.004 mm. Where: the makers' own map of the right hand, cut to the frame of FRAME.
Worked out in space from the finger joints, so folds sit where the finger bends."""
import json, pathlib, sys, types, numpy as np
sys.path[:0] = ["lib", str(pathlib.Path(__file__).resolve().parent)]; sys.dont_write_bytecode = True; sys.modules.setdefault("bpy", types.ModuleType("bpy")); import body, real, rings
from PIL import Image; from joints import GAME; from hands import step, bell, near, frame, knuckle
SIZE = 1024
def right_hand(b, P, J):
    """Its quads (numbers in b.faces) and their places in the picture, 0 to 1; v down."""
    Q, M = np.array(b.faces["body"]), np.array(b.maps["body"]); tip = J("r-finger-3-4"); start = int(np.linalg.norm(P[Q].mean(1) - tip, axis=1).argmin()); k = np.array(rings.island(b.faces["body"], b.maps["body"], start)); uv = np.array(b.uv)[M[k]]; lo, hi = uv.reshape(-1, 2).min(0), uv.reshape(-1, 2).max(0); wide = (hi - lo).max() * 1.03; mid = (lo + hi) / 2
    u = (uv - mid) / wide + .5; return k, Q[k], np.stack([u[..., 0], 1 - u[..., 1]], -1), dict(middle=mid.tolist(), wide=float(wide))
def wave(p, size, seed):
    r = np.random.default_rng(seed); out = 0
    for _ in range(5): d = r.normal(size=3); d /= np.linalg.norm(d); out = out + np.sin(p @ d * 6.283 / size / r.uniform(.7, 1.4) + r.uniform(0, 6.3))
    return out / 3.2
def line(X, pts):
    """Distance to a bent line through pts, and how far along (0 to 1)."""
    q = np.array(pts); e = np.concatenate([[2 * q[0] - q[1]], q, [2 * q[-1] - q[-2]]]); pts = [.5 * (2 * e[i + 1] + (e[i + 2] - e[i]) * t + (2 * e[i] - 5 * e[i + 1] + 4 * e[i + 2] - e[i + 3]) * t * t + (3 * e[i + 1] - e[i] - 3 * e[i + 2] + e[i + 3]) * t ** 3) for i in range(len(q) - 1) for t in np.arange(0, 1, .125)] + [q[-1]]   # rounded
    best, at = np.full(len(X), 9.), np.zeros(len(X)); n = len(pts) - 1
    for i in range(n): t, d = near(X, pts[i], pts[i + 1]); m = d < best; best[m] = d[m]; at[m] = (i + np.clip(t[m], 0, 1)) / n
    return best, at
def paint(X, N, J):
    n = frame(J, "r"); w, i1, l1, mid = J("r-hand"), J("r-finger-2-1"), J("r-finger-5-1"), J("r-finger-3-1"); g = np.linalg.norm(mid - w) / .069; palm = step(.05, .55, -N @ n); back = step(.05, .55, N @ n); blood, fold, nail, high = (np.zeros(len(X)) for _ in range(4)); wob = wave(X, .006, 1); rough = np.clip(.78 + .22 * wave(X, .013, 12) + .10 * wave(X, .0031, 5), .30, 1)   # no fold is the same all along
    lines = [(f, J(f"r-finger-{f}-{i}"), J(f"r-finger-{f}-{i + 1}")) for f in range(1, 6) for i in range(1, 4)]; own = np.array([l[0] for l in lines])[np.stack([near(X, a, b)[1] for _, a, b in lines]).argmin(0)]
    def crease(d, wide, deep, k): nonlocal fold, high; c = (.55 * bell(d, wide * g) + .45 * bell(d, wide * 2.6 * g)) * k * rough; fold = np.maximum(fold, c * deep); high = high - c * deep * .00026
    for f in range(1, 6):
        p = [J(f"r-finger-{f}-{i}") for i in range(1, 5)]; mine = own == f; chord = (p[3] - p[1]) / np.linalg.norm(p[3] - p[1]); bulge = p[2] - p[1] - chord * ((p[2] - p[1]) @ chord); up = n if f > 1 else bulge / (np.linalg.norm(bulge) + 1e-9)
        for i in (1, 2):   # the two joints that bend
            a = p[i + 1] - p[i - 1]; a /= np.linalg.norm(a); o = up - a * (up @ a); o /= np.linalg.norm(o); on = N @ o; r = X - p[i]; t = r @ a; side = r @ np.cross(a, o); close = mine * (np.abs(t) < .012 * g); top, low = step(.25, .75, on), step(.15, .60, -on)
            blood = np.maximum(blood, mine * bell(t + .0010 * wob, .0050 * g) * bell(side, .0050 * g) * top * (.42, .26)[i - 1] * np.clip(.70 + .55 * wave(X, .0045, 20 + f), .1, 1.1))
            for k, at in enumerate((-.0042, -.0024, -.0008, .0010, .0028) if i == 1 else (-.0014, .0002, .0018)): crease(t - (at * 1.25 * np.sqrt(np.clip(1 - (side / (.0074 * g)) ** 2, .02, 1)) + .0005 * (side / (.006 * g)) * np.sin(k * 2.1 + f)) * g + .00034 * wob, .00026, (.30, .42, .50, .42, .28)[k] * (1, .75)[i - 1] * (f > 1 or i == 2), close * top * step(.0066 * g, .0025 * g, np.abs(side)))
            for at in ((-.0011, .0013) if i == 1 else (0,)): crease(t - at * g + .0002 * wob, .00030, .50 * (f > 1 or i == 2), close * low)
        if f > 1:   # where the finger meets the palm
            a = p[1] - p[0]; long = np.linalg.norm(a); a /= long; t = (X - p[0]) @ a; [crease(t - long * at + .0003 * wob, .00032, .42, mine * palm * step(.95, .75, t / long)) for at in (.50, .56)]
            r = X - knuckle(J, f); flat = r - np.outer(r @ n, n); blood = np.maximum(blood, .42 * (1.1, .8, 1., .7)[f - 2] * back * bell(np.linalg.norm(flat, axis=1) * (1 + .22 * wave(X, .007, 40 + f)), .0066 * g) * np.clip(.62 + .6 * wave(X, .0048, 50 + f), .1, 1.1))
        a = p[3] - p[2]; long = np.linalg.norm(a); a /= long; o = up - a * (up @ a); o /= np.linalg.norm(o); r = X - p[2]; t = r @ a / long; side = r @ np.cross(a, o); blood = np.maximum(blood, mine * step(.35, 1.0, t) * .55 * step(-.2, .5, -(N @ o)))
        q = np.sqrt((side / ((.0036 if f > 1 else .0048) * (.84 if f == 5 else 1) * g)) ** 4 + ((t - .80) / (.245 if f != 5 else .28)) ** 4) ** .5; k = mine * step(.10, .40, N @ o); mask = step(1.06, .94, q) * k; nail = np.maximum(nail, mask); rim = bell(q - 1.04, .055) * k; fold = np.maximum(fold, rim * .34); high += mask * (.00016 - .00030 * np.clip(side / (.0040 * g), -1, 1) ** 2) - rim * .00020   # it curves over to both sides
    e1 = l1 - i1; e1 = e1 - n * (e1 @ n); across = np.linalg.norm(e1); e1 /= across; e2 = np.cross(n, e1); e2 *= np.sign((mid - w) @ e2); far = (i1 - w) @ e2; at = lambda u, v: w + e1 * ((i1 - w) @ e1 + u * across) + e2 * v * far; Y = X - np.outer((X - w) @ n, n)   # in the plane of the palm: u from the first finger to the little one, v from the wrist to the knuckles
    for pts, deep in (([(1.20, .74), (.92, .80), (.62, .87), (.36, .95), (.18, 1.06)], .9), ([(-.22, .75), (.10, .72), (.40, .64), (.66, .52), (.86, .40)], .85), ([(-.22, .73), (.06, .67), (.27, .52), (.37, .32), (.36, .13), (.28, .0)], 1.)):
        d, t = line(Y + e1[None] * (.0004 * wob)[:, None], [at(*q) for q in pts]); crease(d, .00042, deep * .55, palm * step(0, .10, t) * step(1., .80, t))
    for k in range(3): d = (Y - w) @ e2 - (-.0005 - .0035 * k) * g + .0006 * wob; crease(d, .0004, (.45, .32, .2)[k], palm * step(.36, .30, np.abs((Y - w) @ e1) / .1))   # the wrist
    for pts in ([(.18, .95), (.30, .70), (.42, .45), (.40, .15)], [(.62, .95), (.55, .72), (.42, .45)], [(1.0, .92), (.88, .62), (.80, .30), (.70, .0)]):   # veins, faintly
        d, t = line(Y + e1[None] * (.0012 * wave(X, .02, 7))[:, None], [at(*q) for q in pts]); high += bell(d, .0011 * g) * back * .00022 * step(0, .15, t) * step(1, .8, t)
    fine = wave(X, .0011, 3) * wave(X, .0016, 4); high += fine * .000016 * (1 - nail); fold = np.maximum(fold, .10 * np.clip(fine, 0, 1) * (1 - nail)); return np.stack([np.clip(blood * (.85 + .25 * wave(X, .005, 9)), 0, 1), np.clip(fold, 0, 1) * (1 - .6 * nail), nail, palm * (1 - nail)], 1), high
def make(out):
    b = body.Base(pathlib.Path("data")); P = GAME(real.person(b, json.load(open("people/mara.json")))[0]); J = lambda j: P[b.group("joint-" + j)].mean(0); k, Q, uv, where = right_hand(b, P, J); f = np.cross(P[Q[:, 2]] - P[Q[:, 0]], P[Q[:, 3]] - P[Q[:, 1]]); N = np.zeros_like(P); [np.add.at(N, Q[:, i], f) for i in range(4)]; N /= np.linalg.norm(N, axis=1)[:, None] + 1e-12
    pos, nor, full = np.zeros((SIZE, SIZE, 3)), np.zeros((SIZE, SIZE, 3)), np.zeros((SIZE, SIZE), bool)
    for q, u in zip(Q, uv):
        m = int(np.ceil(np.ptp(u, 0).max() * SIZE * 1.6)) + 2; s, t = (v.ravel()[:, None] for v in np.meshgrid(np.linspace(0, 1, m), np.linspace(0, 1, m))); B = np.c_[(1 - s) * (1 - t), s * (1 - t), s * t, (1 - s) * t]; at = np.clip((B @ u * SIZE).astype(int), 0, SIZE - 1); pos[at[:, 1], at[:, 0]] = B @ P[q]; nor[at[:, 1], at[:, 0]] = B @ N[q]; full[at[:, 1], at[:, 0]] = True
    L, H = np.zeros((SIZE, SIZE, 4)), np.zeros((SIZE, SIZE)); n = nor[full]; L[full], H[full] = paint(pos[full], n / (np.linalg.norm(n, axis=1)[:, None] + 1e-12), J); done = full.copy()
    for _ in range(12):   # a rim of colour beyond the edge, so that no seam shows
        for dy, dx in ((0, 1), (0, -1), (1, 0), (-1, 0)): m = ~done & np.roll(done, (dy, dx), (0, 1)); L[m] = np.roll(L, (dy, dx), (0, 1))[m]; H[m] = np.roll(H, (dy, dx), (0, 1))[m]; done |= m
    out = pathlib.Path(out); Image.fromarray((L * 255 + .5).astype("u1"), "RGBA").save(out / "hand-m.png"); Image.fromarray(np.clip(H / .000004 + 128, 0, 255).astype("u1")).save(out / "hand-h.png"); json.dump(where, open(out / "hand.json", "w")); print("dots used %.0f %%" % (full.mean() * 100), "quads", len(Q), "height mm", (H.min() * 1e3).round(2), (H.max() * 1e3).round(2))
def places(skin, who):
    """Where every corner of the skin's triangles lies in that picture, in the order of F; NaN where it is no hand. The left hand is the right one's mirror."""
    b = body.Base(pathlib.Path("data")); P = GAME(real.person(b, json.load(open(f"people/{who}.json")))[0]); J = lambda j: P[b.group("joint-" + j)].mean(0); _, Q, uv, _ = right_hand(b, P, J); at = {}
    for q, u in zip(Q, uv):
        for t in ((0, 1, 2), (0, 2, 3), (1, 2, 3), (0, 1, 3)): at[frozenset(int(q[i]) for i in t)] = {int(q[i]): u[i] for i in t}
    main = skin["of"][np.arange(len(skin["of"])), skin["by"].argmax(1)]; F = main[skin["F"]]; U = np.full(F.shape + (2,), np.nan); low = np.where((P[:, 1] < 1.25) & (np.abs(P[:, 0]) > .2))[0]; right = low[P[low, 0] * P[Q[0, 0], 0] > 0]; left = low[P[low, 0] * P[Q[0, 0], 0] < 0]; mirror = {}; off = 0.
    for i in left: d = ((P[right] - P[i] * (-1, 1, 1)) ** 2).sum(1); mirror[int(i)] = int(right[d.argmin()]); off = max(off, d.min())
    for k, t in enumerate(F):
        for turn in (lambda i: i, mirror.get):
            mine = [turn(int(i)) for i in t]; found = at.get(frozenset(mine))
            if found: U[k] = [found[i] for i in mine]
    n = ~np.isnan(U[:, 0, 0]); side = skin["P"][skin["F"][:, 0], 0] > 0; print(who, "triangles of the hands: right", (n & side).sum(), "left", (n & ~side).sum(), "of", 2 * len(Q), "each; mirror off by %.2f mm" % (off ** .5 * 1e3)); return U
if __name__ == "__main__":
    if len(sys.argv) == 2: make(sys.argv[1])
    else: d = dict(np.load(sys.argv[1])); d["hand_U"] = places(d, sys.argv[2]); np.savez(sys.argv[1], **d)
