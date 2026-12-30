"""Where a face shines how strongly, and where it is thin: written into the blue of <who>-s.png, which skin.wesl reads.
python3 shine.py <suit-<who>.npz> <who>-s.png <who>-a.png <out.png>
Strength by region from Weyrich and others 2006, figure 15 (docs/people-facts.md): blue 0 to 0.6 stands for 0.20 to 0.32; above 0.66 to 1: the rim and shell of the ear, thinner and thinner."""
import sys, numpy as np; from PIL import Image, ImageFilter
STRONG = dict(cheek=.234, forehead=.272, nose=.304, lid=.291, lips=.286, chin=.228, jaw=.205, else_=.235)
step = lambda a, b, x: (lambda t: t * t * (3 - 2 * t))(np.clip((x - a) / (b - a), 0, 1))
def spread(d, what, n):
    """What the points know, over the picture's dots."""
    U, F = d["U"] * n - .5, d["F"]; out = np.full((n, n, what.shape[1]), np.nan); best = np.full((n, n), -1.); F = F[(d["P"][F][:, :, 1].min(1) > 1.42) & (np.ptp(d["U"][F][:, :, 0], axis=1) < .2)]
    for t in F:
        q = U[t]; lo, hi = np.floor(q.min(0)).astype(int), np.ceil(q.max(0)).astype(int) + 1; x, y = np.meshgrid(np.arange(lo[0], hi[0]), np.arange(lo[1], hi[1]), indexing="ij"); a = (q[1, 0] - q[0, 0]) * (q[2, 1] - q[0, 1]) - (q[2, 0] - q[0, 0]) * (q[1, 1] - q[0, 1])
        if abs(a) < 1e-9: continue
        u = ((x - q[0, 0]) * (q[2, 1] - q[0, 1]) - (q[2, 0] - q[0, 0]) * (y - q[0, 1])) / a; v = ((q[1, 0] - q[0, 0]) * (y - q[0, 1]) - (x - q[0, 0]) * (q[1, 1] - q[0, 1])) / a; m = (u > -.02) & (v > -.02) & (u + v < 1.02) & (x >= 0) & (x < n) & (y >= 0) & (y < n)
        w = what[t[0]] + u[m][:, None] * (what[t[1]] - what[t[0]]) + v[m][:, None] * (what[t[2]] - what[t[0]]); r = np.hypot(w[:, 0], w[:, 2]); k = r > best[y[m], x[m]]; out[y[m][k], x[m][k]] = w[k]; best[y[m][k], x[m][k]] = r[k]   # the inside of nose and mouth lies under the outside
    for _ in range(12):   # beyond the edges, the nearest
        gap = np.isnan(out[..., 0])
        if not gap.any(): break
        for ax, by in ((0, 1), (0, -1), (1, 1), (1, -1)): r = np.roll(out, by, ax); take = gap & ~np.isnan(r[..., 0]); out[take] = r[take]; gap &= ~take
    return out
def thick(P, N, k):
    """How deep the head is behind each point k, straight in: the nearest skin that faces the other way."""
    near = P[k]; Q = P; out = np.full(len(k), .05)
    for part in np.array_split(np.arange(len(k)), max(1, len(k) // 400)):
        r = Q[None] - near[part][:, None]; deep = -(r * N[k][part][:, None]).sum(-1); aside = np.sqrt(np.maximum((r ** 2).sum(-1) - deep ** 2, 0)); ok = (deep > .0008) & (deep < .05) & (aside < .003) & (N @ N[k][part].T < -.2).T; out[part] = np.where(ok, deep, .05).min(1)
    return out
if __name__ == "__main__":
    d = {k: v for k, v in np.load(sys.argv[1]).items()}; s = Image.open(sys.argv[2]).convert("RGB"); n = s.size[0]; lips = np.asarray(Image.open(sys.argv[3]).convert("RGBA").resize((n, n)))[..., 3] / 255.; P, N = d["P"].astype(float), d["N"].astype(float); head = P[:, 1] > 1.42
    ear = np.where(head & (np.abs(P[:, 0]) > .066) & (P[:, 2] > -.045) & (P[:, 2] < .06) & (P[:, 1] > 1.53))[0]; T = np.full(len(P), .05); T[ear] = thick(P, N, ear); thin = 1 - step(.003, .010, T); print("ear points", len(ear), "thinner than 5 mm:", (T < .005).sum())
    M = np.nan_to_num(spread(d, np.concatenate([P, thin[:, None]], 1), n), nan=-9.); x, y, z, thin = np.abs(M[..., 0]), M[..., 1], M[..., 2], np.clip(M[..., 3], 0, 1)
    mid = P[head & (np.abs(P[:, 0]) < .004) & (P[:, 2] < 0)]; nose = mid[mid[:, 2].argmin()]; eye = 1.604   # the eyes of all heads are at this height
    if nose[1] > eye - .01 or nose[1] < eye - .07: sys.exit("the nose was not found")
    S = np.full((n, n), STRONG["else_"]); lay = lambda name, much: S.__iadd__((STRONG[name] - S) * np.clip(much, 0, 1)); front = 1 - step(-.045, -.015, z)
    lay("jaw", front * (1 - step(nose[1] - .035, nose[1] - .015, y))); lay("chin", front * (1 - step(.018, .028, x)) * (1 - step(nose[1] - .052, nose[1] - .042, y))); lay("cheek", front * step(nose[1] - .030, nose[1] - .012, y) * step(.014, .024, x)); lay("forehead", front * step(eye + .018, eye + .032, y))
    lay("lid", front * np.exp(-(((x - .031) / .017) ** 2 + ((y - eye - .003) / .011) ** 2) ** 2)); bridge = np.interp(y, (nose[1] - .012, nose[1], eye + .012), (.017, .018, .008)); lay("nose", (1 - step(bridge - .003, bridge + .004, x)) * step(nose[1] - .018, nose[1] - .010, y) * (1 - step(eye + .012, eye + .026, y)) * front); lay("lips", lips * 1.0 * (y < nose[1] - .008))
    B = np.clip((S - .20) / .12, .03 / .6, 1) * .6; soft = lambda a, by: np.asarray(Image.fromarray((a * 255).round().astype(np.uint8)).filter(ImageFilter.GaussianBlur(by))) / 255.; B = np.maximum(soft(B, 7), np.where(thin > .02, .66 + .34 * thin, 0)); a = np.asarray(s).copy(); a[..., 2] = np.asarray(Image.fromarray((B * 255).round().astype(np.uint8)).resize(s.size, Image.BOX)); Image.fromarray(a).save(sys.argv[4], optimize=True); print("written", sys.argv[4], n, "blue", a[..., 2].min(), a[..., 2].max())
