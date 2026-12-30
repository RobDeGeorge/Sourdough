"""Teeth of our own: 14 rounded crowns to a jaw, and a strip of gum. python3 teeth.py <face-<who>.npz> (writes the same file; again is harmless)
They take the place of the makers' two smooth bands (96 triangles each), which stay in the file as band_P. Kinds: 0 upper teeth, 1 lower, 2 tongue, 3 upper gum, 4 lower gum. Upper hangs on the head, lower on the jaw.
Widths and heights are the usual ones of tooth anatomy, written down from memory: docs/people-facts.md marks them so."""
import sys, numpy as np
WIDE = ((8.5, 6.6, 7.6, 7.0, 6.8, 10.2, 9.2), (5.3, 5.8, 6.8, 7.0, 7.1, 11.0, 10.4)); HIGH = ((10.3, 9.0, 10.0, 8.4, 8.2, 7.4, 7.0), (8.8, 9.2, 10.4, 8.6, 8.0, 7.4, 7.0)); DEEP = (3.6, 3.4, 5.0, 8.2, 8.4, 10.4, 10.0)
def arch(half, long, n=600):
    """Half of the arch from the middle back: how far aside and back at each millimeter of the way."""
    a = np.linspace(0, np.pi / 2, n); x = half * np.sin(a) ** .92; z = long * (1 - np.cos(a) ** 1.0); s = np.r_[0, np.cumsum(np.hypot(np.diff(x), np.diff(z)))]; return s, x, z
def crown(j, k, across=6, round_=9):
    """One crown, a skin of points over front, edge and back: u across (mm), v up from the edge to the gum, d back from the front."""
    w, h, d = WIDE[j][k], HIGH[j][k], DEEP[k]; t = np.linspace(-1, 1, across); cut = k < 3; p = []
    front = ((1.0, .55), (.62, .06), (.30, .02), (.07, .16)); top = ((0, .42), (.0, .72)) if cut else ((.0, .30), (.09, .55), (.0, .80)); back = ((.12, .90), (.45, 1.0), (1.0, .72)); prof = np.array(front + top + back)
    for v, q in prof:
        full = 1 - .30 * max(v - .35, 0) ** 1.3 - .10 * max(.15 - v, 0) / .15; side = np.abs(t) ** 3.5
        low = (.16 * h * np.abs(t) ** 1.2 if k == 2 else .05 * h * np.abs(t) ** 4) * max(0, 1 - v * 3)       # the eye tooth comes to a point, the others have rounded corners
        near = (.5 - q) * 2; thin = d * (.42 if cut and v < .2 else 1.)                                    # a cutting edge is thin
        p.append(np.stack([t * w / 2 * .985 * full, v * h + low, (d * .30 + (q - .3) * thin if cut else q * d) + side * near * (1.1 if cut else 1.6)], 1))
    return np.array(p)
def jaw(j, half, long):
    s, ax, az = arch(half, long); P, F, G = [], [], []; n = 0
    for side in (-1, 1):
        at = 0.
        for k in range(7):
            c = crown(j, k); mid = at + WIDE[j][k] / 2; at += WIDE[j][k]; x, z = np.interp(mid, s, ax), np.interp(mid, s, az); e = .8; tx, tz = np.interp(mid + e, s, ax) - np.interp(max(mid - e, 0), s, ax), np.interp(mid + e, s, az) - np.interp(max(mid - e, 0), s, az); q = np.hypot(tx, tz); tx, tz = tx / q, tz / q
            u, v, d = c[..., 0], c[..., 1], c[..., 2]; X = np.stack([side * (x + u * tx - d * tz), v, z + u * tz + d * tx], -1); a, b = X.shape[:2]; i = (np.arange(a - 1)[:, None] * b + np.arange(b - 1)).ravel() + n; f = np.concatenate([np.c_[i, i + b, i + 1], np.c_[i + 1, i + b, i + b + 1]]); F.append(f if side > 0 else f[:, ::-1]); P.append(X.reshape(-1, 3)); n += a * b
        m = np.linspace(0, at, 22); x, z = np.interp(m, s, ax), np.interp(m, s, az); tx, tz = np.gradient(x), np.gradient(z); q = np.hypot(tx, tz); nx, nz = tz / q, -tx / q; edge = np.cumsum((0,) + WIDE[j]); high = np.interp(m, (edge[1:] + edge[:-1]) / 2, HIGH[j]); wave = np.min(np.abs(m[:, None] - edge), 1); rows = []
        for v, o in ((-1.9, -.3), (.2, .75), (4., 1.3), (9., .9)): rows.append(np.stack([side * (x + nx * (o - 1.2)), high - .6 + v - (np.clip(1.6 - wave, 0, 1.6) * .9 if v < 1 else 0), z + nz * (o - 1.2)], 1))
        G.append((np.array(rows), side))
    return P, F, G
def put(f):
    if "band_P" not in f: f.update(band_P=f["more_P"], band_F=f["more_F"], band_W=f["more_W"], band_inside=f["more_inside"], band_kind=f["more_kind"])
    P0, F0, K0, W0 = f["band_P"], f["band_F"], f["band_kind"], f["band_W"]; box = lambda q: (P0[np.unique(F0[K0 == q])].min(0), P0[np.unique(F0[K0 == q])].max(0)); up, low = box(0), box(1); t = np.unique(F0[K0 == 2]); back = np.full(len(P0), -1); back[t] = np.arange(len(t)); names = [str(n) for n in f["names"]]; nb = len(names)
    P, F, K, W = [P0[t]], [back[F0[K0 == 2]]], [np.full((K0 == 2).sum(), 2)], [W0[t]]; n = len(t); front, edge = up[0][2], up[0][1]
    for j in (0, 1):
        half, long = (28.5, 44.) if j == 0 else (26.5, 42.); p, tri, gum = jaw(j, half, long); hang = np.zeros(nb); hang[0] = j; sign = 1 if j == 0 else -1; z0 = front + (0 if j == 0 else .0027); y0 = edge if j == 0 else edge + .0016   # lower teeth stand behind the upper ones, a little covered by them
        def add(X, T, kind):
            nonlocal n
            Y = np.c_[X[:, 0] * .001, y0 + sign * X[:, 1] * .001, z0 + X[:, 2] * .001]; T = np.asarray(T); T = T[:, ::-1] if sign > 0 else T; P.append(Y); F.append(T + n); K.append(np.full(len(T), kind)); W.append(np.tile(hang, (len(Y), 1))); n += len(Y)
        add(np.concatenate(p), np.concatenate(tri), j)
        for g, side in gum: a, b = g.shape[:2]; i = (np.arange(a - 1)[:, None] * b + np.arange(b - 1)).ravel(); T = np.concatenate([np.c_[i, i + 1, i + b], np.c_[i + 1, i + b + 1, i + b]]); add(g.reshape(-1, 3), T if side > 0 else T[:, ::-1], 3 + j)
    P, F, K, W = np.concatenate(P), np.concatenate(F), np.concatenate(K), np.concatenate(W); f.update(more_P=P, more_F=F, more_kind=K, more_W=W, more_inside=np.clip((P[:, 2] - front + .001) / .034, 0, 1)); return f
def outward(f, q):
    """Share of the triangles that look away from the middle of the jaw's tooth row: a check, not a rule."""
    T = f["more_F"][f["more_kind"] == q]; X = f["more_P"][T]; n = np.cross(X[:, 1] - X[:, 0], X[:, 2] - X[:, 0]); return n, X.mean(1)
if __name__ == "__main__":
    f = put(dict(np.load(sys.argv[1], allow_pickle=True))); np.savez(sys.argv[1], **f); k = f["more_kind"]; n, c = outward(f, 0); ahead = c[:, 2] < c[:, 2].min() + .001; print(sys.argv[1].split("/")[-1], "triangles", {q: int((k == q).sum()) for q in range(5)}, "front teeth look ahead %.2f" % (n[ahead, 2] < 0).mean())
