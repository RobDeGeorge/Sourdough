"""Hands that have bones in them: knuckles, the cords on the back, the ball of the thumb and of the little finger, the hollow of the palm, pads on the fingers.
How far each point moves along its light; measured from the finger joints, so it goes with every body, and no point changes its number."""
import numpy as np
step = lambda a, b, x: (lambda t: t * t * (3 - 2 * t))(np.clip((x - a) / (b - a), 0, 1)); bell = lambda d, w: np.exp(-.5 * (d / w) ** 2)
def frame(J, s):
    """Which way the back of the hand looks, and the size of the hand against a grown one (wrist to the middle knuckle 9.0 cm... as the joints lie, 6.9)."""
    w, a, b = J(f"{s}-hand"), J(f"{s}-finger-2-1"), J(f"{s}-finger-5-1"); n = np.cross(a - w, b - w); n /= np.linalg.norm(n); one, end = J(f"{s}-finger-3-1"), J(f"{s}-finger-3-4"); mid = J(f"{s}-finger-3-2")
    along = (end - one) / np.linalg.norm(end - one); bulge = mid - one - along * ((mid - one) @ along); return n if bulge @ n > 0 else -n
def near(X, a, b):
    """For each point: how far along from a to b (0 to 1, may be beyond), and its distance from that line."""
    d = b - a; t = (X - a) @ d / (d @ d); return t, np.linalg.norm(X - a - np.clip(t, 0, 1)[:, None] * d, axis=1)
BACK = .014
def knuckle(J, f, s="r"):
    """The makers' first joint of a finger lies almost at the web; in people the knuckle is some 14 mm further back. There the finger bends."""
    unit = lambda v: v / np.linalg.norm(v); a = J(f"{s}-finger-{f}-1"); return a - BACK * unit(.6 * unit(J(f"{s}-finger-{f}-2") - a) + .4 * unit(a - J(f"{s}-hand")))
def shape(X, N, J, much=1.):
    out = np.zeros(len(X))
    for s in "lr":
        w, n = J(f"{s}-hand"), frame(J, s); mid = J(f"{s}-finger-3-1"); reach = mid - w; long = np.linalg.norm(reach); g = long / .069; k = np.where(np.linalg.norm(X - mid, axis=1) < .16 * g)[0]; P, M = X[k], N[k]; back = step(.10, .65, M @ n); palm = step(.10, .65, -M @ n); o = np.zeros(len(k))
        # Which finger a point belongs to: the nearest line.
        lines = [(f, i, J(f"{s}-finger-{f}-{i}"), J(f"{s}-finger-{f}-{i + 1}")) for f in range(1, 6) for i in range(1, 4)]; D = np.stack([near(P, a, b)[1] for _, _, a, b in lines]); own = D.argmin(0); who = np.array([l[0] for l in lines])[own]
        for f in range(1, 6):
            mine = who == f; p = [J(f"{s}-finger-{f}-{i}") for i in range(1, 5)]
            for i, (a, b) in enumerate(zip(p[:-1], p[1:])):
                t, d = near(P, a, b); size = np.linalg.norm(b - a); on = mine * step(-.12, .05, t) * step(1.12, .95, t); o -= .00028 * g * on * bell(t - .5, .20) * (1 - palm) * (f > 1 or i > 0); o += .00035 * g * on * bell(t - .52, .22) * palm * (i > 0 or f > 1) * (.6 if i == 0 else 1)   # a waist between the joints, a pad below
            for i, up, wide in ((1, .0011, .0045), (2, .0005, .0035)): o += up * g * mine * bell(np.linalg.norm(P - p[i] - n * .004 * g, axis=1), 2.0 * wide * g) * (.35 + .65 * back) * (1 - palm)
            if f > 1:
                p[0] = knuckle(J, f, s); r = P - p[0]; flat = r - np.outer(r @ n, n); o += .0021 * g * bell(np.linalg.norm(flat, axis=1), .0060 * g) * back   # the knuckle
                t, d = near(P - np.outer((P - w) @ n, n), w + (p[0] - w) * .12 - n * ((p[0] - w) @ n) * .12, p[0] - n * ((p[0] - w) @ n)); o += .0009 * g * bell(d, .0030 * g) * step(.10, .45, t) * step(1.02, .85, t) * back   # and its cord
            if 1 < f < 5:
                q = (p[0] + knuckle(J, f + 1, s)) / 2; r = P - q; flat = r - np.outer(r @ n, n); o -= .0013 * g * bell(np.linalg.norm(flat, axis=1), .0052 * g) * back   # a dip between two knuckles
        ball = lambda c, up, wide: up * g * bell(np.linalg.norm((P - c) - np.outer((P - c) @ n, n), axis=1), wide * g) * palm
        thumb = J(f"{s}-finger-1-1") * .55 + J(f"{s}-finger-1-2") * .45; little = w * .45 + J(f"{s}-finger-5-1") * .55; o += ball(thumb, .0036, .0150) + ball(little, .0026, .0130) - ball(w * .35 + mid * .65, .0026, .0110); o += sum(ball(J(f"{s}-finger-{f}-1"), .0010, .0060) for f in range(2, 6))
        out[k] += o * step(-.10, .22, (P - w) @ reach / long ** 2)
    return N * (out * much)[:, None]
