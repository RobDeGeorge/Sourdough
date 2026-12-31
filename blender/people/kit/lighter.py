"""Lighter shapes of the one skin and its suit, for further away: python3 lighter.py <who> <skin.npz> <out-prefix>   (run in ~/mindtide-work/models/kit)
Writes <prefix>-3.npz, -9 and -25 in the form of the skin itself. Points are only left out, never made: so shares, places in the pictures and normals of those that stay are what they were. They only move out a little, by what the shape would else shrink: hold().
What goes first is what changes the shape least; an edge along which the bones' shares change is dearer, or an elbow would break; so is one along the end of a cloth or a seam of a picture."""
import heapq, json, pathlib, sys, types, numpy as np
sys.path[:0] = ["lib", str(pathlib.Path(__file__).resolve().parent)]; sys.dont_write_bytecode = True; sys.modules.setdefault("bpy", types.ModuleType("bpy")); import where
WANT = {3: dict(head=3600, hand=900, suit=3200), 9: dict(head=750, hand=150, suit=900), 25: dict(head=200, hand=36, suit=300)}
def shares(n):
    raw = json.load(open(where.weights()))["weights"]; W = np.zeros((n, len(raw)))
    for i, rows in enumerate(raw.values()):
        for v, x in rows: W[int(v), i] += x
    return W / np.maximum(W.sum(1, keepdims=True), 1e-9)
def fewer(P, N, F, want, W=None, corner=None, dear=None, bend=.02):
    """Which corners stay: rows of (triangle, corner) of F, three to a triangle. P points, F triangles, corner: what else a corner carries (places in a picture), dear: how much a point matters."""
    _, first, weld = np.unique((P * 1e5).round().astype(int), axis=0, return_index=True, return_inverse=True); weld = weld.reshape(-1); n = len(first); X = P[first]; dear = np.ones(len(P)) if dear is None else dear; dear = dear[first]; W = None if W is None else W[first]
    own = np.stack([F.ravel()] + ([] if corner is None else [np.nan_to_num(corner.reshape(-1, corner.shape[-1])[:, k] * 1e5, nan=-9e5).round().astype(int) for k in range(corner.shape[-1])]), 1); _, some, wedge = np.unique(own, axis=0, return_index=True, return_inverse=True); wedge = wedge.reshape(-1, 3); T = weld[F]
    good = (T[:, 0] != T[:, 1]) & (T[:, 1] != T[:, 2]) & (T[:, 0] != T[:, 2]); T, wedge = T[good], wedge[good]; tri, wed = [list(map(int, t)) for t in T], [list(map(int, w)) for w in wedge]; alive = [True] * len(tri); faces = [set() for _ in range(n)]
    for i, t in enumerate(tri): [faces[v].add(i) for v in t]
    c = np.cross(X[T[:, 1]] - X[T[:, 0]], X[T[:, 2]] - X[T[:, 0]]); area = np.linalg.norm(c, axis=1) / 2; m = c / (2 * area[:, None] + 1e-15); pl = np.c_[m, -(m * X[T[:, 0]]).sum(1)]; Q = np.zeros((n, 4, 4)); K = pl[:, :, None] * pl[:, None] * area[:, None, None]; [np.add.at(Q, T[:, k], K) for k in range(3)]
    seen = {}
    for i, (t, w) in enumerate(zip(tri, wed)):
        for a in range(3): b = (a + 1) % 3; seen.setdefault((min(t[a], t[b]), max(t[a], t[b])), []).append((i, *((w[a], w[b]) if t[a] < t[b] else (w[b], w[a]))))
    for (a, b), use in seen.items():   # ends and seams hold their line
        if len(use) != 2 or use[0][1:] != use[1][1:]:
            for i, *_ in use: e = X[b] - X[a]; q = np.cross(e, m[i]); q /= np.linalg.norm(q) + 1e-15; q = np.append(q, -q @ X[a]); k = np.outer(q, q) * (e @ e) * (3. if len(use) == 1 else .4); Q[a] += k; Q[b] += k
    stamp, gone, heap, left = [0] * n, [False] * n, [], len(tri)
    def cost(u, v): x = np.append(X[v], 1.); d = X[u] - X[v]; far = d @ d; return (max(x @ Q[u] @ x, 0.) + far * far * 2e-3 + (0. if W is None else bend * far * ((W[u] - W[v]) ** 2).sum() * .3)) * dear[u]
    def offer(u, v): heapq.heappush(heap, (cost(u, v), u, v, stamp[u], stamp[v]))
    for a, b in seen: offer(a, b); offer(b, a)
    while left > want and heap:
        _, u, v, su, sv = heapq.heappop(heap)
        if gone[u] or gone[v] or stamp[u] != su or stamp[v] != sv: continue
        both = faces[u] & faces[v]; to = {}
        if not both: continue
        for i in both: to[wed[i][tri[i].index(u)]] = wed[i][tri[i].index(v)]
        rest = faces[u] - both; ok = all(wed[i][tri[i].index(u)] in to for i in rest)
        if ok:
            ring = lambda p: {q for i in faces[p] for q in tri[i]} - {p}
            ok = len(ring(u) & ring(v)) <= len(both)
        if ok:
            for i in rest:   # nothing turns over, no slivers
                p = [X[q] for q in tri[i]]; was = np.cross(p[1] - p[0], p[2] - p[0]); p[tri[i].index(u)] = X[v]; now = np.cross(p[1] - p[0], p[2] - p[0]); l0, l1 = np.sqrt(was @ was), np.sqrt(now @ now); long = max((p[k] - p[k - 1]) @ (p[k] - p[k - 1]) for k in range(3))
                if was @ now < .35 * l0 * l1 or l1 < .06 * long: ok = False; break
        if not ok: continue
        for i in both: alive[i] = False; [faces[q].discard(i) for q in tri[i]]
        for i in rest: k = tri[i].index(u); wed[i][k] = to[wed[i][k]]; tri[i][k] = v; faces[v].add(i)
        faces[u] = set(); gone[u] = True; Q[v] += Q[u]; dear[v] = max(dear[v], dear[u] * .5); stamp[v] += 1; left -= len(both)
        for q in {q for i in faces[v] for q in tri[i]} - {v}: offer(v, q); offer(q, v)
    return some[np.array([w for w, a in zip(wed, alive) if a])]   # as numbers of corners of F, counted through
def hold(P, N, F, G, far, rounds=4, most=.6):
    """All of P, moved for the lighter F, G, so that it is neither thinner nor thicker than before; and which way each point looks: from 9 m on the mean of all that it stands for, else its light is blotched."""
    X = P.copy(); mine = np.unique(F); _, weld = np.unique((P * 1e5).round().astype(int), axis=0, return_inverse=True); weld = weld.reshape(-1); B = np.array([(i, j, 5 - i - j) for i in range(6) for j in range(6 - i)]) / 5
    for _ in range(rounds):
        S = np.einsum("sk,tkc->tsc", B, X[G]).reshape(-1, 3); up, down = np.zeros(weld.max() + 1), np.full(weld.max() + 1, 1e-9); s2 = (S ** 2).sum(1)
        for part in np.array_split(mine, max(1, len(mine) * len(S) // 40000000)):
            j = ((P[part] ** 2).sum(1)[:, None] + s2[None] - 2 * P[part] @ S.T).argmin(1); t, b = G[j // len(B)], B[j % len(B)]; n = np.einsum("ij,ijk->ik", b, N[t]); n /= np.linalg.norm(n, axis=1)[:, None] + 1e-12; d = ((P[part] - S[j]) * n).sum(1)
            for k in range(3): np.add.at(up, weld[t[:, k]], b[:, k] * d); np.add.at(down, weld[t[:, k]], b[:, k])
        X += N * (most * up / down)[weld][:, None]
    if far < 9: return X, N
    M = np.zeros((weld.max() + 1, 3)); S = np.einsum("sk,tkc->tsc", B, X[G]).reshape(-1, 3); s2 = (S ** 2).sum(1); f = np.cross(P[F[:, 1]] - P[F[:, 0]], P[F[:, 2]] - P[F[:, 0]]); A = np.zeros((len(P), 3)); [np.add.at(A, F[:, k], f) for k in range(3)]
    for part in np.array_split(mine, max(1, len(mine) * len(S) // 40000000)):
        j = ((P[part] ** 2).sum(1)[:, None] + s2[None] - 2 * P[part] @ S.T).argmin(1); t, b = G[j // len(B)], B[j % len(B)]
        for k in range(3): np.add.at(M, weld[t[:, k]], b[:, k:k + 1] * N[part] * np.linalg.norm(A[part], axis=1)[:, None])
    M = M[weld]; long = np.linalg.norm(M, axis=1)[:, None]; M = np.where(long > 1e-12, M / np.maximum(long, 1e-12), N); return X, np.where((M * N).sum(1)[:, None] > .3, M, N)
def off(P, F, X, G):
    """How far the shape of before (P, F) lies from the lighter one (X, G): middle, 99 of 100, most, in mm."""
    q = X[G]; B = np.array([(i, j, 6 - i - j) for i in range(7) for j in range(7 - i)]) / 6; S = np.einsum("sk,tkc->tsc", B, q).reshape(-1, 3); far = []
    for part in np.array_split(P[np.unique(F)], max(1, len(P) * len(S) // 40000000)): far.append(np.sqrt(((part ** 2).sum(1)[:, None] + (S ** 2).sum(1)[None] - 2 * part @ S.T).min(1).clip(0)))
    far = np.concatenate(far) * 1e3; return tuple(round(float(v), 2) for v in (np.median(far), np.percentile(far, 99), far.max()))
def make(who, d, W0, which=("suit", "skin")):
    out = {k: {} for k in WANT}; give = lambda of, by: np.einsum("ij,ijk->ik", by, W0[of])
    if "suit" in which:
        P, F = d["suit_P"], d["suit_F"]; W = give(d["suit_of"], d["suit_by"]); G = F
        for far, want in WANT.items():
            c = fewer(P, d["suit_N"], F, want["suit"], W); G = F.ravel()[c]; used, new = np.unique(G, return_inverse=True); X, M = hold(P, d["suit_N"], F, G, far); out[far] |= {"suit_" + k: d["suit_" + k][used] for k in ("of", "by", "close")} | {"suit_P": X[used], "suit_N": M[used], "suit_F": new.reshape(-1, 3)}; print(who, far, "m suit", len(G), "off mm", off(P, F, X, G), flush=True)
    if "skin" in which:
        P, N = d["P"], d["N"]; W = give(d["of"], d["by"]); low = P[d["F"]][:, :, 1].max(1) < 1.25; side = P[d["F"]][:, 0, 0] > 0; eye = np.exp(-((P[:, 1] - 1.604) / .022) ** 2) * (P[:, 2] < -.045); lip = np.exp(-((P[:, 1] - 1.535) / .018) ** 2) * (np.abs(P[:, 0]) < .035) * (P[:, 2] < -.045); dear = 1 + 3 * eye + 2 * lip
        for far, want in WANT.items():
            Fs, Us, Y, V = [], [], P.copy(), N.copy()
            for on, much in ((~low, want["head"]), (low & side, want["hand"]), (low & ~side, want["hand"])):
                on = np.where(on & d["bare"])[0]; F, U = d["F"][on], d["hand_U"][on]; c = fewer(P, N, F, much, W, U, dear); G = F.ravel()[c]; Fs.append(G); Us.append(U.reshape(-1, 2)[c]); X, M = hold(P, N, F, G, far); g = np.unique(G); Y[g], V[g] = X[g], M[g]; print(who, far, "m", "hand" if low[on[0]] else "head", len(G), "off mm", off(P, F, X, G), flush=True)
            G = np.concatenate(Fs); used, new = np.unique(G, return_inverse=True); out[far] |= {k: d[k][used] for k in ("U", "of", "by", "C")} | {"P": Y[used], "N": V[used], "F": new.reshape(-1, 3), "hand_U": np.concatenate(Us), "bare": np.ones(len(G), bool), "from": used}
    return out
if __name__ == "__main__":
    d = dict(np.load(sys.argv[2])); W0 = shares(int(d["of"].max()) + 20000); all_ = {k: {} for k in WANT}
    for part in ("suit", "skin"):
        for k, v in make(sys.argv[1], d, W0, (part,)).items(): all_[k] |= v; np.savez(f"{sys.argv[3]}-{k}.npz", **all_[k])
