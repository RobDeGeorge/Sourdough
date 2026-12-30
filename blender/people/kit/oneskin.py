"""Head and body as one skin, from the base body by number: python3 oneskin.py <who> <out.npz>   (run in ~/mindtide-work/models/kit)
From the neck up every quad is split in four, below it stays whole; all points lie on the same smooth surface, and the light is worked out on
all of it at once, so there is no seam where the two meet. The face is that of today's heads (head.py made them of the same quads); the neck is the body's own, no tube.
In the file: P, N, U points, light and place in the head's picture; F triangles; skin 0 body, 1 head; of, by: which base points each came from, for the weights; bare which triangles are
needed in the suit (the rest lies more than 2 cm inside it); suit_* the suit, its own points."""
import json, pathlib, struct, sys, types, numpy as np
sys.path[:0] = ["lib", str(pathlib.Path(__file__).resolve().parent)]; sys.dont_write_bytecode = True; sys.modules.setdefault("bpy", types.ModuleType("bpy")); import body, real, where
import hands
from joints import GAME
FINE, FRONT = 1.470, 1.345   # metres: finer above it, in front also the collarbones; eyes at 1.604
step = lambda a, b, x: (lambda t: t * t * (3 - 2 * t))(np.clip((x - a) / (b - a), 0, 1))
def split(n, Q):
    """Catmull and Clark once, as a table: which base points make up each new point, and how much of each; and the new quads."""
    E = np.sort(np.stack([Q, np.roll(Q, -1, 1)], -1).reshape(-1, 2), 1); U, inv, cnt = np.unique(E, axis=0, return_inverse=True, return_counts=True); inv = inv.reshape(-1); m = n + len(U) + len(Q); rows = [{} for _ in range(m)]
    def add(i, js, k):
        for j in js: rows[i][int(j)] = rows[i].get(int(j), 0) + k
    faces = [[] for _ in range(len(U))]; [faces[e].append(k // 4) for k, e in enumerate(inv)]; at = [[] for _ in range(n)]; [at[i].append(k) for k, q in enumerate(Q) for i in q]; edges = [[] for _ in range(n)]; [edges[i].append(e) for e, (a, b) in enumerate(U) for i in (a, b)]
    for k, q in enumerate(Q): add(n + len(U) + k, q, .25)
    for e, (a, b) in enumerate(U):
        if cnt[e] == 2: add(n + e, (a, b), .25); [add(n + e, Q[f], .0625) for f in faces[e]]
        else: add(n + e, (a, b), .5)
    for i in range(n):
        k = len(at[i]); rim = [e for e in edges[i] if cnt[e] == 1]
        if not k: add(i, (i,), 1.)
        elif rim: add(i, (i,), .75); [add(i, [j for j in U[e] if j != i], .125) for e in rim]
        else: add(i, (i,), (k - 3) / k); [add(i, Q[f], .25 / k / k) for f in at[i]]; [add(i, U[e], 1 / k / len(edges[i])) for e in edges[i]]
    e = n + inv.reshape(-1, 4); c = n + len(U) + np.arange(len(Q)); return rows, np.concatenate([np.stack([Q[:, k], e[:, k], c, e[:, k - 1]], 1) for k in range(4)]), e, c
def normals(P, Q): f = np.cross(P[Q[:, 2]] - P[Q[:, 0]], P[Q[:, 3]] - P[Q[:, 1]]); s = np.zeros_like(P); [np.add.at(s, Q[:, k], f) for k in range(4)]; return s / (np.linalg.norm(s, axis=1)[:, None] + 1e-12)
def bones(X, N, S, J):
    """What shows of bones and muscles under the skin of neck and chest, and a chin that rises to the throat: how far each point moves. Only in front;
    sides and back are left alone. Measured from the joints, so it goes with every body. J: joints by name, right side."""
    x, y, a = np.abs(X[:, 0]), X[:, 1], -X[:, 2]; bell = lambda d, w: np.exp(-.5 * (d / w) ** 2); cl, sh, nk = J["r-clavicle"], J["r-shoulder"], J["neck"]
    front = step(-sh[2], -sh[2] + .016, a); top = cl[1] + .019   # the hollow between the collarbones
    bone = np.interp(x, (.0, cl[0], .060, .100, sh[0] * .90), (top - .006, top - .004, top + .008, top + .014, sh[1] + .050)); d = y - bone; along = step(.010, .022, x) * step(sh[0] * .97, sh[0] * .75, x)
    out = along * (.0036 * bell(d, .0065) * (1 + .35 * bell(x - cl[0], .012)) - .0034 * bell(d - .020, .010) * step(.030, .050, x) * step(.125, .095, x) - .0014 * bell(d + .019, .010))
    out -= .0040 * bell(x, .010) * bell(y - top - .003, .010)
    up = np.clip((y - top) / (J["head"][1] - .030 - top), 0, 1); mid = nk[2] * .85; turn = np.arctan2(x, a + mid); r = np.hypot(x, a + mid); way = np.interp(up, (0, .25, .6, 1), (.20, .42, .98, 1.62)); g = (turn - way) * r   # from the breastbone to behind the ear
    live = step(-.02, .10, (y - top) / .12) * step(1.0, .80, up) * (r < .11); out += live * (.0028 * bell(g, .0075) - .0016 * bell(g + .017, .008))
    move = N * (out * front)[:, None]
    under = step(-.15, -.80, N[:, 1]) * step(.050, .012, x) * step(.020, .046, a) * step(.086, .058, a) * (np.abs(y - J["jaw"][1] + .014) < .030)   # and softly: what moves is spread over its neighbours
    for _ in range(6): t = np.zeros(len(X)); k = np.zeros(len(X)); [(np.add.at(t, S[:, i], under[S].mean(1)), np.add.at(k, S[:, i], 1)) for i in range(4)]; under = t / np.maximum(k, 1)
    move[:, 1] += .0080 * under
    return move
def under(b, P, X):
    """How many metres within the suit a point lies: from the collar, lower in front than behind, and from the wrist."""
    J = lambda j: P[b.group("joint-" + j)].mean(0); w, e, nk = J("r-hand"), J("r-elbow"), J("neck"); ax = (w - e) / np.linalg.norm(w - e); arm = np.c_[np.abs(X[:, 0]), X[:, 1:]]
    down = nk[1] + .006 - .26 * np.clip(nk[2] - X[:, 2], 0, .10) - X[:, 1]; return np.where(arm[:, 0] > .75 * w[0], np.minimum(down, -((arm - w) @ ax + .006)), down)
def close(b, P, X, src, base, skin, high=.0040, fine=.011, deep=(.035, .100)):
    """The suit's upper edge lies on the skin: down to `deep` below its line it is cut finer, laid `high` above the skin and takes the skin's own shares; further down it stays the loose hull."""
    SX, SN, SF, of, by = skin; T, src = list(map(tuple, base)), list(src); X = list(X); J = P[b.group("joint-r-shoulder")].mean(0)
    def zone(A): d = under(b, P, A); return np.where(d > -.03, (1 - step(*deep, d)) * (1 - step(.62, 1.02, np.abs(A[:, 0]) / abs(J[0]))), 0.)
    for _ in range(5):   # halve what is too long; whoever shares that edge halves it too
        A = np.array(X); m = zone(A) > .02; long = {}
        for t in T:
            for i, j in zip(t, t[1:] + t[:1]):
                if (m[i] or m[j]) and np.linalg.norm(A[i] - A[j]) > fine * 1.25: long[min(i, j), max(i, j)] = 0
        if not long: break
        for i, j in long: long[i, j] = len(X); X.append((A[i] + A[j]) / 2); r = dict(src[i]); r = {k: v / 2 for k, v in r.items()}; [r.__setitem__(k, r.get(k, 0) + v / 2) for k, v in src[j].items()]; src.append(r)
        new = []
        for t in T:
            e = [long.get((min(i, j), max(i, j))) for i, j in zip(t, t[1:] + t[:1])]; n = sum(x is not None for x in e)
            if n == 0: new.append(t)
            elif n == 3: new += [(t[0], e[0], e[2]), (e[0], t[1], e[1]), (e[2], e[1], t[2]), tuple(e)]
            elif n == 1: k = next(k for k in range(3) if e[k] is not None); a, b_, c = t[k], t[(k + 1) % 3], t[(k + 2) % 3]; new += [(a, e[k], c), (e[k], b_, c)]
            else: k = next(k for k in range(3) if e[k] is None); a, b_, c = t[k], t[(k + 1) % 3], t[(k + 2) % 3]; x, y = e[(k + 1) % 3], e[(k + 2) % 3]; new += [(x, c, y), (a, b_, x), (a, x, y)]
        T = new
    X = np.array(X); much = zone(X); S = np.where((SX[:, 1] > X[much > 0][:, 1].min() - .05) & (np.abs(SX[:, 0]) < abs(J[0]) + .05))[0]
    for i in np.where(much > 0)[0]:
        x = X[i]
        for _ in range(3): near = S[np.argsort(((SX[S] - x) ** 2).sum(1))[:6]]; w = 1 / (((SX[near] - x) ** 2).sum(1) + 1e-6); w /= w.sum(); n = w @ SN[near]; n /= np.linalg.norm(n); d = (x - w @ SX[near]) @ n; x = x - n * d   # its foot on the skin
        goal = x + n * high; X[i] = X[i] + (goal - X[i]) * much[i]; r = {k: v * (1 - much[i]) for k, v in src[i].items()}
        D = ((SX[S] - x) ** 2).sum(1); wide = S[D < .030 ** 2]; g = np.exp(-D[D < .030 ** 2] / .014 ** 2); g /= g.sum()   # cloth evens out how the skin beneath it moves
        for q, v in zip(wide, g * much[i]):
            for k, z in zip(of[q], by[q]):
                if z > 0: r[int(k)] = r.get(int(k), 0) + v * z
        top = sorted(r.items(), key=lambda kv: -kv[1])[:32]; all_ = sum(v for _, v in top); src[i] = {k: v / all_ for k, v in top}
    return X, src, np.array(T), much
def suit(b, P, off=.003, rounds=6, skin=None):
    """The plain suit: the makers' own hull for close clothes, already spanning the hollows, evened out a little. P all base points, game's axes.
    Its corners are base points (`of`), so it takes their weights as they are; round the neck it lies on the skin: close()."""
    Q = np.array(b.faces["helper-tights"])
    use = np.unique(Q); new = np.full(len(P), -1); new[use] = np.arange(len(use)); Q = new[Q]; X = P[use]
    E, n = np.unique(np.sort(np.stack([Q, np.roll(Q, -1, 1)], -1).reshape(-1, 2), 1), axis=0, return_counts=True); rim = np.unique(E[n == 1]); k = np.bincount(E.ravel(), minlength=len(X))[:, None]
    for _ in range(rounds):
        for much in (.5, -.52): S = np.zeros_like(X); np.add.at(S, E[:, 0], X[E[:, 1]]); np.add.at(S, E[:, 1], X[E[:, 0]]); S = X + (S / np.maximum(k, 1) - X) * much; S[rim] = X[rim]; X = S   # evens without shrinking
    X = X + normals(X, Q) * off; X, src, T, much = close(b, P, X, [{int(i): 1.} for i in use], np.concatenate([Q[:, [0, 1, 2]], Q[:, [0, 2, 3]]]), skin)
    N = np.zeros_like(X); f = np.cross(X[T[:, 1]] - X[T[:, 0]], X[T[:, 2]] - X[T[:, 0]]); [np.add.at(N, T[:, k], f) for k in range(3)]; N /= np.linalg.norm(N, axis=1)[:, None] + 1e-12; inside = under(b, P, X)
    # Cut along that line, right through the faces: a new corner lies between two old ones, and so do its weights.
    F, cut = [], {}; X, N, much = list(X), list(N), list(much)
    def between(i, j):
        i, j = min(i, j), max(i, j)
        if (i, j) not in cut: t = inside[i] / (inside[i] - inside[j]); cut[i, j] = len(X); X.append(X[i] + (X[j] - X[i]) * t); m = N[i] + (N[j] - N[i]) * t; N.append(m / np.linalg.norm(m)); much.append(much[i] * (1 - t) + much[j] * t); r = {k: v * (1 - t) for k, v in src[i].items()}; [r.__setitem__(k, r.get(k, 0) + v * t) for k, v in src[j].items()]; src.append(r)
        return cut[i, j]
    for t in T:
        ring = []
        for i, j in zip(t, np.roll(t, -1)):
            if inside[i] > 0: ring.append(int(i))
            if (inside[i] > 0) != (inside[j] > 0): ring.append(between(int(i), int(j)))
        F += [(ring[0], ring[i], ring[i + 1]) for i in range(1, len(ring) - 1)]
    F, X, N, much = map(np.array, (F, X, N, much)); used = np.unique(F); new = np.full(len(X), -1); new[used] = np.arange(len(used)); n = max(len(src[i]) for i in used); of, by = np.zeros((len(used), n), int), np.zeros((len(used), n))
    for k, i in enumerate(used): of[k, :len(src[i])], by[k, :len(src[i])] = list(src[i]), list(src[i].values())
    return dict(P=X[used], N=N[used], F=new[F], of=of, by=by, close=much[used])   # close: 1 where it lies on the skin and moves as the skin does
def glb(f, want):
    d = open(f, "rb").read(); n = struct.unpack("<I", d[12:16])[0]; g = json.loads(d[20:20 + n]); o = 28 + n; nd = next(x for x in g["nodes"] if x["name"] == want); a = g["meshes"][nd["mesh"]]["primitives"][0]["attributes"]
    def acc(i, w): a = g["accessors"][i]; v = g["bufferViews"][a["bufferView"]]; return np.ndarray((a["count"], w), "<f4", d, o + v.get("byteOffset", 0) + a.get("byteOffset", 0), (v.get("byteStride", w * 4), 4)).astype(float)
    return acc(a["POSITION"], 3), acc(a["NORMAL"], 3), acc(a["TEXCOORD_0"], 2) if "TEXCOORD_0" in a else None
def make(who):
    b = body.Base(pathlib.Path("data")); Q = np.array(b.faces["body"]); w = json.load(open(f"people/{who}.json")); P = real.person(b, w)[0]; eyes = np.concatenate([b.group(f"helper-{s}-eye") for s in "lr"])
    P = GAME(P + (0, .0776 - P[eyes][:, 1].max(), 1.604 - P[eyes][:, 2].mean())); rows, S, e, c = split(len(P), Q); X = np.array([sum(P[j] * k for j, k in r.items()) for r in rows]); N = normals(X, S)
    H, HN, HU = glb(where.page(f"{who}.glb"), "Head"); order = np.where((X[:, 1] > 1.50) & (np.hypot(X[:, 0], X[:, 2]) < .2))[0]; far = 0.
    for i in order:   # the face as it is today, lips closed
        d = ((H - X[i]) ** 2).sum(1); d[(HN @ N[i]) < .4] = 9; k = int(d.argmin())
        if d[k] < .003 ** 2: much = step(1.515, 1.535, X[i, 1]); far = max(far, np.sqrt(d[k]) * much); X[i] += (H[k] - X[i]) * much
    N = normals(X, S); J = {j: P[b.group("joint-" + j)].mean(0) for j in ("r-clavicle", "r-shoulder", "neck", "head", "jaw")}; X += bones(X, N, S, J); N = normals(X, S); X += hands.shape(X, N, lambda j: P[b.group("joint-" + j)].mean(0)); N = normals(X, S); head = (X[c][:, 1] > FINE) | (X[c][:, 1] > FRONT) & (X[c][:, 2] < J["r-shoulder"][2]); head &= np.hypot(X[c][:, 0], X[c][:, 2]) < .2; fine = np.zeros(len(X), bool); fine[S.reshape(4, -1, 4)[:, head].ravel()] = True; F, part = [], []
    for k, q in enumerate(Q):
        if head[k]:
            for j in range(4): s = S[j * len(Q) + k]; F += [[s[0], s[1], s[2]], [s[0], s[2], s[3]]]; part += [1, 1]
            continue
        ring = [i for j in range(4) for i in ((q[j], e[k, j]) if fine[e[k, j]] else (q[j],))]   # where a finer one touches, its point is taken in
        if len(ring) == 4: F += [[ring[0], ring[1], ring[2]], [ring[0], ring[2], ring[3]]]; part += [0, 0]
        else: F += [[c[k], ring[j], ring[(j + 1) % len(ring)]] for j in range(len(ring))]; part += [0] * len(ring)
    F, part = np.array(F), np.array(part); front = -H[:, 2]; axis = (front.max() + front.min()) / 2 - .012; low, high = H[:, 1].min() - .002, H[:, 1].max() + .002
    def round_(p): t = np.arctan2(p[:, 0], -p[:, 2] - axis) / np.pi; return np.stack([.5 + .5 * (1.45 * t - .45 * t * np.abs(t)), 1 - (p[:, 1] - low) / (high - low)], 1)
    off = np.abs(round_(H) - HU); off = np.minimum(off, np.abs(1 - off)); U = round_(X); used = np.unique(F); new = np.full(len(X), -1); new[used] = np.arange(len(used)); F = new[F]; X, N, U = X[used], N[used], U[used]; src = [rows[i] for i in used]
    wide = np.ptp(U[F][:, :, 0], axis=1) > .5; more = {}   # behind, where the picture's two ends meet, a face goes on beyond the edge
    XU = [X, N, U]; add = []
    for t in np.where(wide)[0]:
        for j in range(3):
            i = F[t, j]
            if U[i, 0] < .5:
                if i not in more: more[i] = len(X) + len(add); add.append(i)
                F[t, j] = more[i]
    X, N, U = (np.concatenate([a, a[add] + (np.array((1., 0)) if a.shape[1] == 2 else 0)]) if add else a for a in XU); src += [src[i] for i in add]
    print(who, "points", len(X), "triangles", len(F), "of them head", (part == 1).sum(), "| face moved by at most %.2f mm to be today's" % (far * 1e3), "| places in the picture off by %.4f middle, %.4f most" % (np.median(off), np.percentile(off, 99)))
    n = max(map(len, src)); of, by = np.zeros((len(src), n), int), np.zeros((len(src), n)); 
    for i, r in enumerate(src): of[i, :len(r)], by[i, :len(r)] = list(r), list(r.values())
    return dict(P=X, N=N, U=U, F=F, skin=part, of=of, by=by, C=np.ones((len(X), 4)), bare=(under(b, P, X)[F] < .007).any(1), **{"suit_" + k: v for k, v in suit(b, P, skin=(X, N, F, of, by)).items()})
if __name__ == "__main__": np.savez(sys.argv[2], **make(sys.argv[1]))
