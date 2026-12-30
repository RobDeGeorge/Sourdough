"""Eyelids at rest where people have them: python3 lidrest.py <who> <folder with suit-<who>.npz, less-<who>-*.npz> <face-<who>.npz>
Upper lid 3.5 mm above the middle of the pupil, lower one 5.1 below (docs/people-facts.md, Rana and others 2023). A lid turns about the middle of the eyeball, as in a blink, so it slides over the eye.
Only what is wrong is moved: WANT. The light shapes go along by their `from`. In the face's file the way until shut is set right (`turn`), and `lash_P` says where the lashes are now; its weights stay as they are."""
import pathlib, sys, numpy as np
sys.path[:0] = [str(pathlib.Path(__file__).resolve().parent)]; sys.dont_write_bytecode = True
from lids import bent, turned; from oneskin import glb
WANT = dict(fisher=(.0032, .0054), mara=(None, .0053), sailor=(None, None)); HEADS = pathlib.Path(__file__).resolve().parents[3] / "assets/things/people/page"
def opening(P, F, c, side):
    """The upper and lower rim of the opening straight in front of the pupil, from the middle: found on the skin along a fan of upright cuts."""
    q = P[F]; k = (np.abs(q[:, :, 0] - c[0]).min(1) < .003) & (np.abs(q[:, :, 1] - c[1]).max(1) < .02) & (q[:, :, 2].max(1) < c[2] + .006); up, low = [], []
    for x in np.linspace(-.0015, .0015, 7) + c[0]:
        hit = []
        for t in q[k]:
            e = [t[i] + (t[j] - t[i]) * (x - t[i, 0]) / (t[j, 0] - t[i, 0]) for i, j in ((0, 1), (1, 2), (2, 0)) if (t[i, 0] - x) * (t[j, 0] - x) < 0]
            if len(e) == 2: hit.append([v[1] for v in e])
        y = np.sort(np.array(hit) - c[1], axis=1); s = y[np.argsort(y[:, 0])]; top, gaps = s[0, 1], []
        for a, b in s[1:]:
            if a > top + .0005: gaps.append((a - top, top, a))
            top = max(top, b)
        if gaps: _, a, b = max(gaps); low.append(-a); up.append(b)
    return np.median(up), np.median(low)
def upper_goes(X, w, c, high=30.):
    """How much of the turn each point takes when the upper lid is raised for good: all at its rim, its inner side too, less and less up to under the brow; at the corners nothing."""
    Y = X - c; up = np.degrees(np.arctan2(Y[:, 1], -Y[:, 2])); mine = (np.linalg.norm(Y, axis=1) < .027) & (Y[:, 2] < 0); at = np.linspace(-.020, .020, 41); most, rim = np.zeros(41), np.zeros(41)
    for i, x in enumerate(at):
        k = mine & (np.abs(Y[:, 0] - x) < .0012)
        if k.any() and w[k].max() > .05: most[i] = w[k].max(); rim[i] = up[k & (w > .9 * most[i])].min()
    ok = most > 0; rim = np.interp(at, at[ok], rim[ok]); most[(at < at[ok][0]) | (at > at[ok][-1])] = 0
    for _ in range(3): most, rim = (np.convolve(np.pad(v, 1, mode="edge"), (.25, .5, .25), "valid") for v in (most, rim))
    t = np.clip((up - np.interp(Y[:, 0], at, rim)) / high, -1, 1); return np.where(mine & (t > -.25), np.interp(Y[:, 0], at, most) * (1 - np.maximum(t, 0) ** 2 * (3 - 2 * np.maximum(t, 0))), 0.)
def to_corners(X, c, w):
    """1 in the middle of the eye, 0 at its two corners, which stay where they are: the corners lie where the lid's weight ends."""
    x = X[:, 0] - c[0]; on = x[w > .5]; lo, hi = on.min(), on.max(); u = (x - (lo + hi) / 2) / ((hi - lo) / 2); return np.clip(1 - np.abs(u) ** 2.2, 0, 1)
if __name__ == "__main__":
    who, folder, face = sys.argv[1], pathlib.Path(sys.argv[2]), dict(np.load(sys.argv[3], allow_pickle=True)); f = folder / f"suit-{who}.npz"; d = dict(np.load(f)); names = [str(n) for n in face["names"]]; X = d["P"].astype(float).copy(); old = X.copy(); near = (X[:, 1] > 1.55) & (X[:, 2] < 0); T = d["F"][near[d["F"]].all(1)]
    if len(face["W"]) != len(X): sys.exit("the face's weights are of another skin")
    for s, side in (("l", -1), ("r", 1)):
        c = face["middle"][names.index("lid_" + s)]; first = opening(X, T, c, side)
        for which, name, sign in ((0, "lid_", 1), (1, "low_", 1)):
            want = WANT[who][which]
            if want is None: continue
            w = face["W"][:, names.index(name + s)]; w = (upper_goes(X, w, c) if which == 0 else w) * to_corners(X, c, w); base = X.copy(); a, off = 0., 9.
            for _ in range(12):
                now = opening(X, T, c, side)[which]; off = want - now
                if abs(off) < .00008: break
                a += np.degrees(off / .0125) * (1 if which == 0 else -1); X = turned(base, c, np.array((1., 0, 0)), a * w)
            face["turn"][names.index("lid_" + s)] += -a if which == 0 else a
            print(who, s, ("upper", "lower")[which], "turned %.1f degrees, off by %.2f mm" % (a, off * 1e3))
        print(who, s, "opening before %.1f / %.1f, now %.1f / %.1f mm" % (*(v * 1e3 for v in first), *(v * 1e3 for v in opening(X, T, c, side))))
    moved = np.linalg.norm(X - old, axis=1) > 1e-6
    if moved.any():
        n = np.cross(X[d["F"][:, 1]] - X[d["F"][:, 0]], X[d["F"][:, 2]] - X[d["F"][:, 0]]); N = np.zeros_like(X); [np.add.at(N, d["F"][:, k], n) for k in range(3)]; N /= np.linalg.norm(N, axis=1)[:, None] + 1e-12
        on = np.zeros(len(X), bool); on[np.unique(d["F"][moved[d["F"]].any(1)])] = True; d["N"][on] = N[on]
        for k in (3, 9, 25): g = folder / f"less-{who}-{k}.npz"; l = dict(np.load(g)); i = l["from"]; l["P"] = l["P"] + (X - old)[i]; l["N"][moved[i]] = N[i][moved[i]]; np.savez(g, **l)
        d["P"] = X; np.savez(f, **d)
    lash = glb(HEADS / f"{who}.glb", "Lashes")[0]; lid = np.where(near & (face["W"][:, 3:7].max(1) > .5))[0]; at = lid[((lash[:, None] - old[lid][None]) ** 2).sum(2).argmin(1)]; face["lash_P"] = lash + (X - old)[at];
    for s, side in (("l", -1), ("r", 1)):
        i = names.index("lid_" + s); c = face["middle"][i]; k = np.abs(X[:, 0] - c[0]) < .0015; rim = lambda w: k & (w > .97); up = X[rim(face["W"][:, names.index("low_" + s)]), 1].max() - c[1]
        for _ in range(8):   # until the rims meet
            low = bent(X, c, np.array((1., 0, 0)), face["turn"][i], face["W"][:, i])[rim(face["W"][:, i]), 1].min() - c[1]; face["turn"][i] -= np.degrees((low - up + .0001) / .017)
        print(who, s, "shut: upper rim at %.1f, lower at %.1f mm" % (low * 1e3, up * 1e3), "turn %.1f" % face["turn"][i])
    print(who, "points moved", int(moved.sum()), "most %.1f mm" % (np.linalg.norm(X - old, axis=1).max() * 1e3))
    np.savez(sys.argv[3], **face)
