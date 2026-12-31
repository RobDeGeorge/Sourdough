"""The corners of the mouth without ragged line and dots: python3 corners.py <suit-<who>.npz> <face-<who>.npz> <out suit> <out face>   (after faceposes.py; only outer points near the corners move, by .15 mm at most)
1. Two millimeters off each corner runs a seam of the skin picture. Points are there twice, and each had the light of its own side only: seen as a crack. Now both have the same, wherever both sides look the same way
   (where the two lips merely touch they stay apart).
   Along the same seam a ridge of a tenth of a millimeter stood on the outer lip; it is leveled. The lips' edges stay, or the mouth opens.
2. A point holds three bones besides the head; where the fourth was cut off, neighbours went different ways and "round" had dots by the corners. Those take the mean of what lies round them, and what is cut off is shared out among the rest."""
import sys, numpy as np
def places(P, apart=1e-5):
    """A number for every place; points a hundredth of a millimeter apart count as one, whichever side of a rounding they fall."""
    k = np.arange(len(P)); grids = [np.unique(np.floor(P / (2 * apart) + np.array(o)).astype(np.int64), axis=0, return_inverse=True)[1].ravel() for o in np.ndindex(2, 2, 2) for o in [np.array(o) / 2]]
    while True:
        old = k.copy()
        for g in grids: low = np.full(g.max() + 1, len(P)); np.minimum.at(low, g, k); k = low[g]
        if (k == old).all(): return k
def same(P, F):
    """For every point the first of those that are really one: same place, and looking the same way. And the light for all of them."""
    n = np.cross(P[F[:, 1]] - P[F[:, 0]], P[F[:, 2]] - P[F[:, 0]]); N = np.stack([sum(np.bincount(F[:, i], n[:, k], len(P)) for i in range(3)) for k in range(3)], 1); u = N / (np.linalg.norm(N, axis=1)[:, None] + 1e-15); k = places(P); one = np.arange(len(P)); order = np.argsort(k, kind="stable"); cut = np.r_[0, np.where(np.diff(k[order]))[0] + 1, len(P)]
    for a, b in zip(cut[:-1], cut[1:]):
        if b - a > 1:
            g = order[a:b]
            for i, p in enumerate(g):
                for q in g[:i]:
                    if one[q] == q and u[p] @ u[q] > .2: one[p] = q; break
    S = np.stack([np.bincount(one, N[:, i], len(P)) for i in range(3)], 1)[one]; S /= np.linalg.norm(S, axis=1)[:, None] + 1e-15
    # a point that sits on its neighbour's edge (a triangle without area) has that edge's light, or the light steps there
    flat = F[np.linalg.norm(n, axis=1) < 1e-11]
    if len(flat):
        L = np.stack([np.linalg.norm(P[flat[:, (i + 1) % 3]] - P[flat[:, (i + 2) % 3]], axis=1) for i in range(3)], 1); i = np.argmax(L, 1); r = np.arange(len(flat)); m, a, b = flat[r, i], flat[r, (i + 1) % 3], flat[r, (i + 2) % 3]; go = (L.min(1) > 1e-5) & ((S[a] * S[b]).sum(1) > .2); m, a, b = m[go], a[go], b[go]; t = np.linalg.norm(P[m] - P[a], axis=1) / np.linalg.norm(P[b] - P[a], axis=1)
        for _ in range(8):
            v = S[a] * (1 - t)[:, None] + S[b] * t[:, None]; w = np.zeros_like(S); np.add.at(w, one[m], v); hit = np.linalg.norm(w, axis=1) > 0; S[hit] = w[hit] / np.linalg.norm(w[hit], axis=1)[:, None]; S = S[one]
    return one, S
def shut(P, before, F):
    """What was one before the bending is one again."""
    one, _ = same(before, F); many = np.bincount(one, minlength=len(P)); return np.stack([np.bincount(one, P[:, i], len(P)) for i in range(3)], 1)[one] / many[one][:, None]
def three(W):
    """The three strongest, with the whole of what was there."""
    s = W.sum(1); i = np.argsort(-W, 1)[:, 3:]; V = W.copy(); np.put_along_axis(V, i, 0, 1); return V * (s / np.maximum(V.sum(1), 1e-9))[:, None]
def even(P, F, f, say=print, off=.00035):
    """The weights, evened where neighbours part in any of the feelings and sounds."""
    from faceposes import play, table
    P = P.astype(float); one, _ = same(P, F); W = f["W"][one].copy(); names = [str(n) for n in f["names"]]; c = P[np.argsort(-W[:, names.index("corner_r")])[:12]].mean(0); half, y0 = abs(c[0]), c[1]; near = (np.abs(P[:, 0]) < half + .03) & (np.abs(P[:, 1] - y0) < .040) & (P[:, 2] < c[2] + .012); T = one[F]
    e = np.unique(np.sort(np.r_[T[:, :2], T[:, 1:], T[:, [2, 0]]], 1), axis=0); e = e[e[:, 0] != e[:, 1]]; many = np.maximum(np.bincount(e.ravel(), minlength=len(P)), 1); mean = lambda v: np.stack([np.bincount(e[:, 0], v[e[:, 1], a], len(P)) + np.bincount(e[:, 1], v[e[:, 0], a], len(P)) for a in range(v.shape[1])], 1) / many[:, None]
    t = table(); poses = [*t["expressions"].values(), *t["sounds"].values()]
    def uneven(w): return np.max([np.linalg.norm((lambda m: m - mean(m))(play(P, w, f, p) - P), axis=1) for p in poses], 0) * near * (one == np.arange(len(P)))
    first = uneven(W)
    for _ in range(40):
        u = uneven(W); m = (u > off) & ((np.abs(P[:, 0]) > half * .55) | (P[:, 1] - y0 > .011))      # the middle of the lips is meant to part
        if not m.any(): break
        W = np.where(m[:, None], three(.35 * W + .65 * mean(W)), W)
    last = uneven(W); side = np.abs(P[:, 0]) > half * .55; say("uneven by more than %.2f mm off the middle: %d points before, %d now; most %.2f, now %.2f mm" % (off * 1e3, (first[side] > off).sum(), (last[side] > off).sum(), first[side].max() * 1e3, last[side].max() * 1e3)); return W[one]
def level(P, F, f, most=.00015, say=print):
    P = P.astype(float); one, N = same(P, F); T = one[F]; names = [str(n) for n in f["names"]]; c = P[np.argsort(-f["W"][:, names.index("corner_r")])[:12]].mean(0); half, y0 = abs(c[0]), c[1]
    e = np.unique(np.sort(np.r_[T[:, :2], T[:, 1:], T[:, [2, 0]]], 1), axis=0); long = np.linalg.norm(P[e[:, 0]] - P[e[:, 1]], axis=1); e = e[long > 1e-6]; w = 1 / long[long > 1e-6]; total = np.maximum(np.bincount(e.ravel(), np.repeat(w, 2), len(P)), 1e-9); V = P.copy()
    mine = (one == np.arange(len(P))) & (total > 1e-6) & (np.abs(np.abs(P[:, 0]) - half + .004) < .010) & (np.abs(P[:, 1] - y0) < .010) & (np.abs(P[:, 1] - y0) > .0010) & (N[:, 2] < -.5) & (P[:, 2] < c[2] + .006)
    def out(V): m = np.stack([np.bincount(e[:, 0], w * V[e[:, 1], a], len(P)) + np.bincount(e[:, 1], w * V[e[:, 0], a], len(P)) for a in range(3)], 1) / total[:, None]; return ((V - m) * N).sum(1)
    first = out(V)
    for _ in range(12): h = out(V); h -= np.stack([np.bincount(e[:, 0], w * h[e[:, 1]], len(P)) + np.bincount(e[:, 1], w * h[e[:, 0]], len(P))], 1)[:, 0] / total; go = ((V - P) * N).sum(1) - .6 * h; V = np.where(mine[:, None], P + N * np.clip(go, -most, most)[:, None], V)
    rough = lambda h: np.abs(h - (np.bincount(e[:, 0], w * h[e[:, 1]], len(P)) + np.bincount(e[:, 1], w * h[e[:, 0]], len(P))) / total)[mine]
    a, b = rough(first), rough(out(V)); say("outer lip by the corners: %d points, uneven %.0f um before, %.0f now (95 of 100 under)" % (mine.sum(), np.percentile(a, 95) * 1e6, np.percentile(b, 95) * 1e6)); return V[one]
if __name__ == "__main__":
    import pathlib; sys.path[:0] = [str(pathlib.Path(__file__).resolve().parent)]; sys.dont_write_bytecode = True; z, f = dict(np.load(sys.argv[1])), dict(np.load(sys.argv[2], allow_pickle=True)); z["P"] = level(z["P"], z["F"], f); one, N = same(z["P"], z["F"]); two = np.bincount(one)[one] > 1
    f["W"] = even(z["P"], z["F"], f); z["N"] = np.where(two[:, None], N, z["N"]); np.savez(sys.argv[3], **z); np.savez(sys.argv[4], **f); print("points with one light now:", int(two.sum()))
