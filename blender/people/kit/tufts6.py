"""Hair and beard as many narrow tufts: each a thin strip with a picture of ten to thirty single hairs, cut out hard, rooted where <who>-c.png
says that hair (second number) or beard (third) grows. Thinner toward every edge, because fewer take root there. A budget per head: 12,000 triangles.
python3 tufts5.py <suit-<who>.npz> <who>-c.png <out.npz> <out.png> [short | full: short hair with a full, hanging beard | tied: back into a knot, with a tail | curls: close curls and a short beard]     looked at beside reference/beard/03.jpg; lengths are by eye from there
crop: hers, short and in layers | long: parted, down to the shoulder. Every corner also carries which way its hairs run (G), for hair.wesl.
ONLY=brows keeps some of the pieces that the count names; COARSE=2.5 is the form for some four metres off, 12 that for twelve."""
import os, sys, pathlib, numpy as np; from PIL import Image, ImageFilter
import joints
N_ = 1024; rng = np.random.default_rng(5)
unit = lambda v: v / np.maximum(np.linalg.norm(v, axis=-1, keepdims=True), 1e-9)
smooth = lambda a, b, x: (lambda t: t * t * (3 - 2 * t))(np.clip((x - a) / (b - a), 0, 1))
def picture(curly=False):
    """Above, eight locks of the head, long and lying together; below, eight tufts of a beard, short and spread. Root at the top of each. Gray only: the game dyes it."""
    big = 2; n = N_ * big; col = np.full((n, n), .62, np.float32); al = np.zeros((n, n), np.float32); w = n // 8
    for row, (many, high, thick, spread, wave) in enumerate(((52, .98, 1.55, .46, .05), (36, .95, 1.35, .52, .09))):
        if curly: spread, wave, thick = (.42, .30, 1.5) if row == 0 else (.40, .22, 1.2)
        for k in range(8):
            x0, y0 = (k + .5) * w, row * n // 2 + 6
            few = row == 1 and k > 4   # three of them only a few loose hairs, for every edge
            if curly and row == 0:
                # Close curls: every hair a coil of its own, from the root to the tip, loose at the end.
                for i in range(17):
                    m = 1400; t = np.linspace(0, 1, m); c0 = rng.uniform(-.24, .24) * w; long = high * (1 - .34 * (c0 / w / .24) ** 2 - rng.uniform(0, .10)) * (n // 2 - 40); turns = rng.uniform(4.5, 7.5); r_ = w * rng.uniform(.11, .20) * smooth(0, .12, t); f = turns * 2 * np.pi * t + rng.uniform(0, 6.3)
                    x = x0 + c0 * (1 - .25 * t) + r_ * np.cos(f) * rng.choice((-1, 1)); y = y0 + 8 + t * long + r_ * 1.15 * np.sin(f) * smooth(0, .15, t); shade = np.clip(rng.normal(.86, .10), .55, 1.); half = 2.4 * (1 - .15 * t ** 3); front = .80 + .20 * np.sin(f)
                    for o in range(-3, 4):
                        for o2 in (-1, 0, 1):
                            ok = o * o + 2 * o2 * o2 <= half * half; xi = np.round(x + o).astype(int); yi = np.round(y + o2).astype(int); ok = ok & (xi >= k * w + 2) & (xi < (k + 1) * w - 2) & (yi >= 0) & (yi < n // 2 - 4); al[yi[ok], xi[ok]] = 1; col[yi[ok], xi[ok]] = (shade * front)[ok]
                continue
            if row == 1 and k == 7:
                # The last is for brows: single hairs side by side, hardly bent, thin at the end.
                for i in range(8):
                    m = 1000; t = np.linspace(0, 1, m); long = (.96 - .30 * rng.random()) * (n // 2 - 30); late = rng.uniform(0, .12) * (n // 2); x = x0 + (i - 4) * w * .098 + rng.normal(0, w * .012) + w * rng.normal(0, .07) * t ** 2; y = y0 + late + t * (long - late); half = 5.4 * (1 - .72 * t ** 2.2); shade = np.clip(rng.normal(.84, .08), .6, 1.)
                    for o in range(-6, 7): ok = np.abs(o) <= half; xi = np.round(x + o).astype(int)[ok].clip(0, n - 1); yi = y.astype(int)[ok]; al[yi, xi] = 1; col[yi, xi] = shade
                continue
            # Single hairs are finer than a point on the screen from half a metre on, and a lock of them alone looks like cut paper. So they gather
            # in wisps, each with a length and a shade of its own, and between those one sees through from the middle down.
            wisps = 1 if few or curly else 6 + int(rng.integers(0, 3)); mid = (np.arange(wisps) + .5) / wisps * 2 - 1 + rng.normal(0, .06, wisps); own_l = rng.uniform(.74, 1., wisps); own_s = np.where(np.arange(wisps) % 2, .70, .98) + rng.normal(0, .07, wisps); own_b = rng.uniform(-1, 1, wisps)
            for i in range(7 if few else many + rng.integers(-3, 4)):
                g = i % wisps; a = rng.uniform(-1, 1) if wisps == 1 else np.clip(mid[g] + rng.normal(0, .55 / wisps), -1, 1); long = high * (own_l[g] if wisps > 1 else 1.) * (1 - .30 * abs(a) ** 1.5 - rng.uniform(0, .14 if wisps > 1 else .22)) * (n // 2 - 14); m = int(long); t = np.linspace(0, 1, m)
                root = a * w * (.30 if row == 0 else .42 if few else .22); tip = a * w * spread * (.60 if row == 0 else 1.) + rng.normal(0, w * .05) if wisps == 1 else w * (mid[g] * spread * .92 + own_b[g] * .035) + rng.normal(0, w * .010); x = x0 + root + (tip - root) * t ** 1.4 + np.sin(t * (rng.uniform(14, 24) if curly else rng.uniform(2, 5)) + rng.uniform(0, 6)) * w * wave * t * rng.uniform(.2, 1)
                late = rng.uniform(0, .10) if row == 0 else 0.; y = y0 + t * long; shade = np.clip(rng.normal(.86, .13), .45, 1.) if wisps == 1 else np.clip(own_s[g] * rng.normal(.98, .08), .40, 1.); half = thick * big * (.42 + .58 * (1 - t ** 1.6)) * rng.uniform(.7, 1.15)
                for o in range(-5, 6):
                    xi = np.round(x + o).astype(int); ok = (t >= late) & (np.abs(xi + .0 - x) <= half) & (xi >= k * w + 2) & (xi < (k + 1) * w - 2); yi = y.astype(int)[ok]; xi = xi[ok]; al[yi, xi] = 1; col[yi, xi] = shade * (.78 + .22 * smooth(0, .35, t[ok])) * (1 - .18 * abs(o) / 5)
    shrink = lambda a: a.reshape(N_, big, N_, big).mean((1, 3)); a = shrink(al); c = shrink(col * al) / np.maximum(a, 1e-3); full = lambda v, r_: np.asarray(Image.fromarray((np.clip(v, 0, 1) * 255).astype("u1")).filter(ImageFilter.GaussianBlur(r_))).astype(float) / 255
    c = np.where(a > .02, c, np.where(full(a, 6) > .01, full(c * a, 6) / np.maximum(full(a, 6), .01), .62).clip(0, 1)); return np.dstack([c, c, c, a])
def finer():
    """The same eight cells above, twice as sharp: each a lock of a hundred hairs as fine as life, closed at the root, of uneven length toward the tip, every one of its own shade."""
    old = Image.fromarray((picture() * 255 + .5).astype("u1"), "RGBA"); n = 4096; w = n // 8; h = n // 2; col = np.zeros((h, n), np.float32); al = np.zeros((h, n), np.float32)
    for k in range(8):
        x0 = (k + .5) * w; many = 130; wisps = 7; mid = np.linspace(-1, 1, wisps) + rng.normal(0, .08, wisps); own_s = rng.normal(0, .07, wisps); own_l = rng.uniform(.72, 1., wisps)
        for i in rng.permutation(many):
            a = (i + .5) / many * 2 - 1; g = np.argmin(abs(mid - a)); long = own_l[g] * (1 - .30 * rng.random() ** 1.6) * (1 - .12 * a * a) * (h - 40); m = int(long * 1.1); t = np.linspace(0, 1, m)
            tip = mid[g] * .86 + (a - mid[g]) * .55; x = x0 + w * (.43 * a + (.40 * tip - .43 * a) * t ** 1.5 + rng.normal(0, .020) * np.sin(t * rng.uniform(2, 7) + rng.uniform(0, 6)) * t); y = 8 + t * long; half = rng.uniform(2.6, 3.9) * (1 - .55 * t ** 2.5); shade = np.clip(.80 + own_s[g] + rng.normal(0, .13), .42, 1.)
            for o in range(-4, 5):
                xi = np.round(x + o).astype(int); ok = (abs(xi - x) <= half) & (xi >= k * w + 4) & (xi < (k + 1) * w - 4); al[y[ok].astype(int), xi[ok]] = 1; col[y[ok].astype(int), xi[ok]] = shade * (1 - .05 * abs(o))
    shrink = lambda a: a.reshape(h // 2, 2, n // 2, 2).mean((1, 3)); a = shrink(al); c = shrink(col * al) / np.maximum(a, 1e-3); blur = lambda v: np.asarray(Image.fromarray((np.clip(v, 0, 1) * 255).astype("u1")).filter(ImageFilter.GaussianBlur(8))).astype(float) / 255
    c = np.where(a > .02, c, np.where(blur(a) > .01, blur(c * a) / np.maximum(blur(a), .01), .7).clip(0, 1)); big = np.asarray(old.resize((n // 2, n // 2), Image.BICUBIC)).astype(float) / 255; big[:h // 2] = np.dstack([c, c, c, a]); return big
def rounded(a, k):
    """More points on the same way, through all of the old ones: Catmull and Rom's curve."""
    q = a.shape[1] - 1; e = np.concatenate([2 * a[:, :1] - a[:, 1:2], a, 2 * a[:, -1:] - a[:, -2:-1]], 1); u = np.linspace(0, q, k + 1); i = np.minimum(u.astype(int), q - 1); f = (u - i)[None, :, None]; p0, p1, p2, p3 = (e[:, i + j] for j in range(4))
    return .5 * (2 * p1 + (p2 - p0) * f + (2 * p0 - 5 * p1 + 4 * p2 - p3) * f * f + (3 * p1 - p0 - 3 * p2 + p3) * f ** 3)
# SMOOTH=1: round curves, more and narrower locks, the finer picture. HAIRS=24000: no locks at all but so many single hairs along their ways, for the shader to draw toward the eye
# STRIPS=1 with that: along the same ways strips as wide as a lock, with the finer picture, for the world: so both are one cut
SMOOTH, HAIRS, STRIPS = bool(os.environ.get("SMOOTH")), int(os.environ.get("HAIRS", 0)), bool(os.environ.get("STRIPS")); ways = []
def main(suit, marks, out, png, style="short"):
    d = np.load(suit); P, Nn, U, F = d["P"].astype(float), unit(d["N"].astype(float)), d["U"].astype(float), d["F"]; M = np.asarray(Image.open(marks)).astype(float) / 255; H, W = M.shape[:2]
    F = F[(P[F][:, :, 1].min(1) > 1.45) & (np.ptp(U[F][:, :, 0], axis=1) < .3)]; near = np.unique(F); Q, QN = P[near], Nn[near]; head = np.array((0, 1.60, .02))
    tri = P[F]; big = np.linalg.norm(np.cross(tri[:, 1] - tri[:, 0], tri[:, 2] - tri[:, 0]), axis=1) / 2
    def mark(uv, c): return M[np.clip((uv[:, 1] % 1 * H).astype(int), 0, H - 1), np.clip((uv[:, 0] % 1 * W).astype(int), 0, W - 1), c]
    def roots(c, many, apart, keep=lambda p, n: 1.):
        """So many places, spread evenly, more of them where the mark is stronger."""
        share = big if c else big * (np.maximum(mark(U[F].mean(1), 0), mark(U[F].reshape(-1, 2), 0).reshape(-1, 3).max(1)) > .02) + 1e-15   # brows are small: all throws go there
        k = rng.choice(len(F), 40000, p=share / share.sum()); a = rng.random((40000, 2)); a = np.where(a.sum(1, keepdims=True) > 1, 1 - a, a); b = np.c_[1 - a.sum(1), a]; at = lambda X: (X[F[k]] * b[..., None]).sum(1)
        if SMOOTH and c == 1 and not HAIRS: many, apart = int(many * 1.7), apart / 1.3
        p, n, uv = at(P), unit(at(Nn)), at(U); q = mark(uv, c) * keep(p, n) * (p[:, 2] > -.2); ok = (n * unit(p - head)).sum(1) > .05; p, n, q = p[ok], n[ok], q[ok]; got = []
        for i in range(len(p)):
            if q[i] < .06 or rng.random() > q[i] ** .6: continue
            if got and (np.linalg.norm(p[got] - p[i], axis=1) < apart / max(q[i], .35) ** .7).any(): continue
            got.append(i)
            if len(got) == many: break
        return p[got], n[got], q[got]
    def surface(x):
        """The nearest skin, its normal, and how far above it."""
        i = np.concatenate([np.argmin(((c[:, None] - Q[None]) ** 2).sum(-1), 1) for c in np.array_split(x, max(1, len(x) // 200))]); n = QN[i]; return n, ((x - Q[i]) * n).sum(1), i
    def ends(X, which, bad=None):
        """These hairs are short: they end before they come to the ear (or where it is bad), and keep their way until there."""
        if bad is None: bad = (X[:, :, 1] < 1.624) & (X[:, :, 2] < .040) & (X[:, :, 2] > -.004) & (np.abs(X[:, :, 0]) > .066)
        k = X.shape[1] - 1; first_ = np.where(bad.any(1), bad.argmax(1), k); part = np.maximum(first_ - 1, 0)[:, None] * np.linspace(0, 1, k + 1)[None]; j = np.minimum(part.astype(int), k - 1); f = (part - j)[..., None]; r = np.arange(len(X))[:, None]
        return np.where(which[:, None, None], X[r, j] * (1 - f) + X[r, j + 1] * f, X)
    def lies(X, most):
        """No hair stands off: what is higher over the skin than most (a number for every hair) comes down to it, the whole way alike."""
        flat = X.reshape(-1, 3); cell = np.floor(flat / .02).astype(int); key = (cell + 200) @ np.array((1, 1000, 1000000)); order = np.argsort(key); high, norm = np.zeros(len(flat)), np.zeros((len(flat), 3))
        for part in np.split(order, np.flatnonzero(np.diff(key[order])) + 1):
            mid_ = (cell[part[0]] + .5) * .02; far = ((Q - mid_) ** 2).sum(1); some = np.flatnonzero(far < (far.min() ** .5 + .036) ** 2)
            for c in np.array_split(part, max(1, len(part) // 2000)): on_ = some[((flat[c][:, None] - Q[some][None]) ** 2).sum(-1).argmin(1)]; norm[c] = QN[on_]; high[c] = ((flat[c] - Q[on_]) * QN[on_]).sum(1)
        high, norm = high.reshape(X.shape[:2]), norm.reshape(X.shape); much_ = (high - most).clip(0) * .92
        for _ in range(2): much_ = .5 * much_ + .25 * (np.pad(much_, ((0, 0), (1, 0)))[:, :-1] + np.pad(much_, ((0, 0), (0, 1)), mode="edge")[:, 1:])
        return X - norm * much_[..., None]
    strips, hung = [], []; k = joints.Kit(pathlib.Path(__file__).resolve().parents[3] / "assets/things/people/kit.folk"); g = k.info["groups"]["ears"]; ear = np.isin(d["of"][near, d["by"][near].argmax(1)], np.frombuffer(k.blob, "<u2", g["many"], g["at"])) & (np.abs(Q[:, 0]) > .0765) & (Q[:, 1] < 1.617) & (Q[:, 2] > .006)   # the makers' "ears" reach far up the skull: only what sticks out
    soft = np.asarray(Image.open(marks).split()[1].filter(ImageFilter.GaussianBlur(W * .012))).astype(float) / 255; cu = [P[F].mean(1), U[F].mean(1)]
    tree = {}   # cells of 8 mm: only what is near is asked
    for i, c in enumerate(np.floor(cu[0] / .008).astype(int)): tree.setdefault(tuple(c), []).append(i)
    def near_edge(p, soft=soft):
        """How far inside the hair a place is: about a half right at its edge."""
        out = np.zeros(len(p))
        for i, x in enumerate(p):
            a, b, c = np.floor(x / .008).astype(int); near_ = [j for u in (-1, 0, 1) for v in (-1, 0, 1) for w in (-1, 0, 1) for j in tree.get((a + u, b + v, c + w), ())]
            if near_: uv = cu[1][near_[np.argmin(((cu[0][near_] - x) ** 2).sum(1))]]; out[i] = soft[int(np.clip(uv[1] % 1 * H, 0, H - 1)), int(np.clip(uv[0] % 1 * W, 0, W - 1))]
        return out
    bearded = np.asarray(Image.open(marks).split()[2].filter(ImageFilter.GaussianBlur(W * .012))).astype(float) / 255
    def grow(p, n, way, long, wide, parts, height, row, dark, lies=1., few=None, early=1., only=None, hang=False, tip=.35, ears=False, root=.70, tint=(1., 1., 1.), free=False):
        """Lay strips from their roots along way(x, n, t), at height(t) over the skin. early > 1: shorter steps at the root, or a long straight one cuts through the round of the skull."""
        # from further off: COARSE times fewer locks, wider for it and with fewer bends, from the same roots and ways
        few_ = float(os.environ.get("COARSE", 1)); some = np.ones(len(p), bool)
        if few_ > 1: some = np.random.default_rng(len(p)).random(len(p)) < 1 / few_; wide = wide * few_ ** .80; parts = max(1 if parts == 1 else 2, round(parts * ((.8 if style == "long" else .6) if few_ < 3 else .4)))
        m = len(p); x = p - n * .0008; line = [x]; ns = [n]; clear = some.copy(); bent = np.zeros(m); on = near[surface(p)[2]]; roll = rng.normal(0, .30, m)
        for s in range(1, parts + 1):
            t = (s / parts) ** early; step = t - ((s - 1) / parts) ** early; w = way(x, n, t); into = (w * n).sum(1, keepdims=True); w = unit(w - n * (np.minimum(into, 0) if hang else into)); y = x + w * (long * step)[:, None]; n2, over, at = surface(y); clear &= ears | ~ear[at]; want = height(t); push = want - over; clear &= (not ears) | (push < .0055) | (y[:, 1] > 1.655) | free; y = y + n2 * ((np.maximum(push, 0) if hang else push) * lies)[:, None]; clear &= (not ears) | (np.abs(y[:, 0]) < (.108 if free else .099)); line.append(y); x, n = y, n2; ns.append(n2)
        L = np.stack(line, 1); O = np.stack(ns, 1); tt = np.linspace(0, 1, parts + 1) ** early
        if SMOOTH:
            k_ = int(np.clip(np.ceil(np.percentile(long, 80) / .0075), 4, 14)) if parts > 1 else 1
            if k_ > parts:
                if parts > 2: L[:, 1:-1] = .5 * L[:, 1:-1] + .25 * (L[:, 2:] + L[:, :-2])   # a bend is spread before it is rounded
                L, O, tt = rounded(L, k_), unit(rounded(O, k_)), np.interp(np.linspace(0, parts, k_ + 1), np.arange(parts + 1), tt); parts = k_
            if not HAIRS and row == 0 and few is None: wide = wide * .66
            root = max(root, .58)
        G = unit(np.gradient(L, axis=1)); S = unit(np.cross(G, O)); S = S * np.cos(roll)[:, None, None] + unit(np.cross(S, G)) * np.sin(roll)[:, None, None]; taper = (.75 + .25 * smooth(0, .3, tt)) * (1 - tip * tt ** 2)
        ways.append((len(strips), L, O, S, wide, dark, root, tt, clear, np.array(tint), row, few is not None or only is not None, on))
        cell = rng.integers(0, 8 if row == 0 else 5, m)
        if few is not None: cell = np.where(few, rng.integers(5, 7, m), cell)
        if only is not None: cell = np.full(m, only)
        flip = rng.random(m) < .5; V = np.stack([L - S * (wide[:, None] * taper / 2)[..., None], L + S * (wide[:, None] * taper / 2)[..., None]], 2); u = np.stack([cell + np.where(flip, .98, .02), cell + np.where(flip, .02, .98)], 1) / 8
        uv = np.zeros((m, parts + 1, 2, 2)); uv[..., 0] = u[:, None]; uv[..., 1] = ((row + .008 + .984 * tt) / 2)[None, :, None]; nn = unit((unit(O * (1., .15, 1.) + (0, .22, 0)) if hang == 2 else O) + .35 * unit(L - head))[:, :, None].repeat(2, 2); c = np.broadcast_to((dark[:, None] * (root + (1 - root) * smooth(0, .75, tt)))[:, :, None], V.shape[:3])
        base = np.arange(m * (parts + 1) * 2).reshape(m, parts + 1, 2); q = np.stack([base[:, :-1, 0], base[:, :-1, 1], base[:, 1:, 1], base[:, 1:, 0]], -1)[clear].reshape(-1, 4); hung.append(np.repeat(on, (parts + 1) * 2)); strips.append((V.reshape(-1, 3), nn.reshape(-1, 3), uv.reshape(-1, 2), c.reshape(-1)[:, None] * np.array(tint), np.concatenate([q[:, [0, 1, 2]], q[:, [0, 2, 3]]]), G[:, :, None].repeat(2, 2).reshape(-1, 3)))
        return int(clear.sum())
    class Count(dict):
        """How many triangles each piece has. A name goes to all that was laid since the last one, or ONLY= would keep half a beard."""
        def __setitem__(self, name, many): super().__setitem__(name, many); laid.extend([name] * (len(strips) - len(laid)))
    laid = []; count = Count()
    lipped = lambda p, n: ((np.abs(p[:, 0]) < .030) & (p[:, 1] > 1.545) & (p[:, 2] < -.07)) * 1.   # the upper lip
    if style == "full":
        lipped = lambda p, n: ((np.abs(p[:, 0]) < .032) & (p[:, 1] > 1.534) & (p[:, 2] < -.068)) * 1.
        # a full beard, after reference/beard/03.jpg but a few centimeters longer: long fine locks that lie on the cheek, leave the skin at the edge of the jaw and hang
        def shape(p): lip = (np.abs(p[:, 0]) < .032) & (p[:, 1] > 1.534) & (p[:, 2] < -.068); return lip, smooth(.040, .012, np.abs(p[:, 0])) * smooth(1.535, 1.515, p[:, 1]), smooth(1.528, 1.565, p[:, 1]) * smooth(.030, .045, np.abs(p[:, 0]))
        def fall(p, chin, wild): s_ = np.sign(p[:, 0]); mess = unit(rng.normal(0, 1, (len(p), 3))) * wild; clump = np.sin(p[:, 0] * 210 + 2 * np.sin(p[:, 2] * 90)) * .12; return lambda x, nn, t: np.c_[-s_ * .16 * t + clump, -np.ones(len(p)), -.10 - .30 * chin * (1 - 1.5 * t)] + mess * (.5 + .7 * t)
        # beard hair is wavy and runs together into locks that end in points: every root belongs to one, and its hairs wave as one
        def hang(p, chin, cheek, wild, long, layer):
            m = len(p); seeds = p[rng.choice(m, min(m, 74), replace=False)]; own = np.argmin(((p[:, None] - seeds[None]) ** 2).sum(-1), 1); c = seeds[own]; turn = rng.uniform(0, 6.3, len(seeds))[own] + rng.normal(0, .35, m); quick = rng.uniform(5.5, 8.5, len(seeds))[own]; lean = rng.normal(0, .13, (len(seeds), 3))[own]; mess = unit(rng.normal(0, 1, (m, 3))) * wild
            def way(x, nn, t):
                s_ = np.sign(p[:, 0]); down = np.c_[-s_ * .20 * t * (1 - .5 * chin), -np.ones(m), -.10 - .26 * chin * (1 - 1.5 * t)]
                wave = np.c_[np.sin(turn + quick * t), np.zeros(m), np.cos(turn * 1.7 + quick * t)] * (.40 * smooth(.05, .35, t) * (1 - .5 * cheek))[:, None]
                close = (c - p) * (1., 0, 1.) / np.maximum(long, .01)[:, None] * .75 * smooth(.35, .85, t)
                return down + wave + lean + close + mess * (.45 + .5 * t)
            return way
        many = 0; fine_ = bool(os.environ.get("FINE"))   # FINE=1: for the page, dark hair close to the eye: locks half as wide, and hair by hair where the beard begins
        low_lip = lambda p: 1.5155 + .014 * (np.abs(p[:, 0]) / .030) ** 2 + .006 * np.exp(-(p[:, 0] / .0065) ** 2)   # round below, and a little tuft in the middle
        under = lambda p: 1 - smooth(0, .0060, p[:, 1] - low_lip(p)) * smooth(.034, .029, np.abs(p[:, 0])) * (p[:, 1] < 1.538) * (p[:, 2] < -.066) if fine_ else 1.   # the lower lip stays free: roots upon it looked like teeth
        for number, gap, wide, row, wild, few, stand_, pale, parts in ((520, .0032, (.0052, .0078), 0, .18, None, .45, .55, 3), (1020, .0023, (.0034, .0060), 0, .20, None, 1.0, .98, 4), (420, .0030, (.0030, .0052), 1, .40, 1, 1.25, 1.06, 3)) if fine_ else ((430, .0040, (.0085, .0125), 0, .16, None, .50, .42, 3), (640, .0031, (.0065, .0105), 0, .16, None, 1.0, 1.12, 4), (170, .0046, (.0055, .0085), 1, .38, 1, 1.25, 1.25, 3)):
            p, n, q = roots(2, number, gap, lambda p, n: under(p) * (1. - lipped(p, n)) * (1 - .97 * smooth(1.506 if fine_ else 1.524, 1.536 if fine_ else 1.558, p[:, 1] + .006 * np.sin(p[:, 2] * 420) + .004 * np.sin(p[:, 2] * 910 + 1)) * smooth(.030, .045, np.abs(p[:, 0])))); lip, chin, cheek = shape(p); m = len(p); below = smooth(-.35, -.75, n[:, 1]); long = (.014 + .013 * q + .046 * chin * (1 - .30 * below)) * (1 - .45 * cheek) * (1 - .05 * below) * rng.uniform(.72, 1.22, m) * (1.12 if few else 1.); stand = (.0025 + .0045 * q + .0035 * chin * (1 - below)) * rng.uniform(.5, 1.5, m) * (1 - .6 * cheek) * stand_
            many += grow(p, n, hang(p, chin, cheek, wild, long, stand_), long, rng.uniform(*wide, m) * (1 - .3 * cheek), parts, lambda t: stand * np.sin(min(t * 1.6, 1.) * np.pi / 2), row, pale * rng.uniform(.74, 1.08, m), few=None if few is None else np.ones(m, bool), hang=2, tip=.80, root=.30) * parts * 2
        # on the cheek it begins sparse and short, but fine and many: no single dashes
        p, n, q = roots(2, 1300, .0009, lambda p, n: smooth(1.518, 1.534, p[:, 1]) * smooth(.026, .040, np.abs(p[:, 0]))); m = len(p); mess = unit(rng.normal(0, 1, (m, 3))) * .35
        many += grow(p, n, lambda x, nn, t: np.c_[-np.sign(p[:, 0]) * .1, -np.ones(m), -.25 * np.ones(m)] + mess, rng.uniform(.006, .012, m), rng.uniform(.0016, .0027, m), 1, lambda t: .0010 * t, 1, rng.uniform(.80, 1.10, m), only=7, root=.9) * 2
        if fine_:
            for number, wide, where in ((2600, (.0020, .0034), lambda p, n: under(p) * smooth(1.490, 1.512, p[:, 1]) * (1 - .93 * smooth(1.522, 1.574, p[:, 1])) * smooth(.018, .030, np.abs(p[:, 0]))), (900, (.0024, .0038), lambda p, n: under(p) * smooth(.036, .026, np.abs(p[:, 0])) * smooth(1.480, 1.492, p[:, 1]) * (1. - lipped(p, n)) * (p[:, 2] < -.06))):
                p, n, q = roots(2, number, .0007, where); m = len(p); mess = unit(rng.normal(0, 1, (m, 3))) * .40; print("hair by hair", m)
                many += grow(p, n, lambda x, nn, t: np.c_[-np.sign(p[:, 0]) * .1, -np.ones(m), -.25 * np.ones(m)] + mess, rng.uniform(.0055, .0105, m), rng.uniform(*wide, m), 1, lambda t: .0003 + .0012 * t, 1, rng.uniform(.45, .80, m), only=7, root=.9) * 2
        # the mustache: from under the nose to both sides and over the lip's edge
        p, n, q = roots(2, 900 if fine_ else 520, .0006 if fine_ else .0008, lipped); m = len(p); mess = unit(rng.normal(0, 1, (m, 3))) * .16; thick = rng.uniform(.0028, .0058, m)
        def aside(x, nn, t): s_ = np.sign(p[:, 0]); return np.c_[s_ * (.22 + 26 * np.abs(p[:, 0])).clip(0, 1.05), -(.62 + .5 * t) * np.ones(m), .10 * np.ones(m)] + mess
        count["mustache"] = grow(p, n, aside, rng.uniform(.014, .023, m) * (.72 if fine_ else 1.), rng.uniform(.0056, .0084, m) * (.55 if fine_ else 1.), 3, lambda t: thick * np.sin(min(t * 1.5, 1.) * np.pi / 2), 0, rng.uniform(.62, .92, m), hang=True, tip=.70, root=.55, tint=(1.0, .95, .85)) * 6; count["beard"] = many
    elif M[..., 2].max() > .3 and style != "tied":
        # the beard: down and a little outward, forward at the chin; the mustache to both sides
        close = style == "curls"; A = roots(2, 2350 if close else 1500, .0014 if close else .0025, lambda p, n: 1. - lipped(p, n)); B = roots(2, 420 if close else 290, .0009 if close else .0015, lipped); p, n, q = (np.concatenate(z) for z in zip(A, B)); m = len(p); lip = (np.abs(p[:, 0]) < .030) & (p[:, 1] > 1.545) & (p[:, 2] < -.07); chin = smooth(.035, .010, np.abs(p[:, 0])) * smooth(1.535, 1.515, p[:, 1])
        mess = unit(rng.normal(0, 1, (m, 3))) * .38; cheek = smooth(1.535, 1.565, p[:, 1]) * smooth(.030, .045, np.abs(p[:, 0]))   # up there single hairs, close to the skin
        def way(x, nn, t): s = np.sign(x[:, :1] + 1e-6); down = np.c_[s[:, 0] * .10, -np.ones(len(x)), .10 - .25 * chin]; side = np.c_[s[:, 0] * (.25 + 18 * np.abs(x[:, 0])).clip(0, 1.), -.75 * np.ones(len(x)), np.zeros(len(x))]; return np.where(lip[:, None], side, down) + mess
        long = (.0085 + .0055 * q + .006 * chin) * rng.uniform(.75, 1.25, m); long[lip] = rng.uniform(.012, .0165, lip.sum()); stand = (.0030 + .0035 * q + .0035 * chin) * rng.uniform(.6, 1.5, m) * (1 - .55 * cheek)
        if style == "curls": long, stand = long * .40, stand * .42
        count["beard"] = grow(p, n, way, long, rng.uniform(.0070, .0110, m) * (.42 if close else 1.), 1 if close else 2, lambda t: stand * t, 1, rng.uniform(.82, 1.04, m), few=~lip & (rng.random(m) > smooth(.45, .95, q) * (1 - .8 * cheek))) * (2 if close else 4)
    if style == "curls":
        # a close cap of curls: short locks that stand off and roll every way, a little back and down
        p, n, q = roots(1, 1850, .0034); m = len(p); face = smooth(1.60, 1.63, p[:, 1]) * smooth(.02, -.01, p[:, 2]); hem = np.maximum(smooth(.95, .5, q), smooth(.98, .62, near_edge(p)) * face); mess = unit(rng.normal(0, 1, (m, 3))); high = (.009 + .009 * rng.random(m)) * (1 - .65 * hem); high *= 1 - .45 * smooth(1.62, 1.56, p[:, 1]); high *= 1 - .45 * hem * face
        def way(x, nn, t): return np.c_[np.zeros(m), .1 - .5 * smooth(.3, .8, np.abs(nn[:, 0])), np.full(m, .35)] + mess * (1.1 if t < .7 else -.6)
        count["head"] = grow(p, n, way, (.015 + .008 * rng.random(m)) * (1 - .45 * hem) * (1 - .30 * hem * face), rng.uniform(.0080, .0110, m) * (1 - .35 * hem), 2, lambda t: high * np.sin(min(t, 1.) * np.pi * .70), 0, rng.uniform(.74, 1.02, m)) * 4
    elif style == "tied":
        # every lock lies on the skull and runs to one knot low at the back; the tail hangs from there, clear of the neck
        high_ = float(os.environ.get('KNOT', '1.595')); hind = Q[(np.abs(Q[:, 0]) < .012) & (np.abs(Q[:, 1] - high_) < .010)]; knot = np.array((0, high_, hind[:, 2].max() + .006))
        brow = lambda p, n: smooth(.012, -.012, p[:, 2]) * smooth(1.640, 1.655, p[:, 1]); side_ = lambda p, n: smooth(1.575, 1.590, p[:, 1]) * smooth(1.675, 1.655, p[:, 1]) * smooth(.050, .030, p[:, 2]) * (np.abs(p[:, 0]) > .040); A, B, B2 = roots(1, 360, .0082), roots(1, 270, .0034, brow), roots(1, 230, .0026, side_); mid_ = lambda p, n: smooth(.024, .012, np.abs(p[:, 0])) * smooth(.0, -.02, p[:, 2]) * smooth(1.640, 1.655, p[:, 1]); B3 = roots(1, 46, .0026, mid_); p, n, q = (np.concatenate(z) for z in zip(A, B, B2, B3)); m = len(p); ahead = np.arange(m) >= len(A[0]); fine_ = np.arange(m) >= len(A[0]) + len(B[0]); edge = smooth(.85, .35, near_edge(p)); hem = smooth(.95, .55, q); to = unit(p - head); turn = np.arccos(np.clip((to * unit(knot - head)).sum(1), -1, 1)); long = np.linalg.norm(p - head, axis=1) * turn * 1.04 + .004; high = .0016 + .0050 * rng.random(m) * (1 - .6 * hem); mess = unit(rng.normal(0, 1, (m, 3))) * .07
        # what grows before and above the ear goes over its top first, then to the knot
        line_ = p[:, 1] + (knot[1] - p[:, 1]) * ((.024 - p[:, 2]) / np.maximum(knot[2] - p[:, 2], .01)).clip(0, 1); over = np.c_[np.sign(p[:, 0]) * .079, 1.621 + .006 * np.log1p(np.exp((line_ - 1.621) / .006)) + .002 * rng.random(m), np.full(m, .024)]; first = (p[:, 1] < 1.648) & (p[:, 2] < .012) & (np.abs(p[:, 0]) > .045); back_ = lambda a: np.linalg.norm(a - head, axis=1) * np.arccos(np.clip((unit(a - head) * unit(knot - head)).sum(1), -1, 1))
        long = np.where(first, np.linalg.norm(p - over, axis=1) * 1.03 + back_(over) * 1.05, long)
        def way(x, nn, t): return np.where((first & (x[:, 2] < .016))[:, None], unit(over - x), unit(knot - x) * np.c_[1 - .9 * (1 - t) * smooth(.030, .015, np.abs(x[:, 0])), np.ones((len(x), 2))]) + mess * (1 - t)
        count["head"] = grow(p, n, way, long, rng.uniform(.0125, .0190, m) * (1 - .35 * hem) * np.where(fine_, .42, np.where(ahead, .50, 1.)) * (1 - .45 * edge) * 1.08, 6, lambda t: .0016 + high * np.sin(min(t * 3., 1.) * np.pi / 2) + .004 * smooth(.6, 1., t), 0, rng.uniform(.74, 1.04, m), early=1.7) * 12
        p, n, q = roots(1, 90, .010, lambda p, n: smooth(1.66, 1.69, p[:, 1])); m = len(p); mess = unit(rng.normal(0, 1, (m, 3))) * .28; off = rng.uniform(.004, .0095, m)
        count["loose"] = grow(p, n, lambda x, nn, t: unit(knot - x) + mess * (1 - .4 * t), rng.uniform(.05, .10, m), rng.uniform(.0045, .0070, m), 4, lambda t: .001 + off * np.sin(min(t * 1.2, 1.) * np.pi * .8), 1, rng.uniform(.8, 1.02, m), few=np.ones(m, bool)) * 8
        parts, m = 8, 100; tt = np.linspace(0, 1, parts + 1); a = rng.uniform(0, 2 * np.pi, m); f = np.sqrt(rng.uniform(.10, 1., m)); long = rng.uniform(.72, 1.06, m); T_ = tt[None] * long[:, None]
        line = lambda t: knot + np.stack([.006 * np.sin(4 * t), .006 * np.sin(np.minimum(t * 5, np.pi)) - .165 * np.maximum(t - .06, 0) ** 1.15, .006 + .026 * np.sin(np.minimum(t * 4.2, np.pi / 2)) - .016 * smooth(.35, 1., t)], -1)
        C_ = line(T_); G_ = unit(line(T_ + .01) - line(T_ - .01 * (T_ > .01))); X_ = np.broadcast_to(np.array((1., 0, 0)), G_.shape); Y_ = unit(np.cross(G_, X_)); X_ = unit(np.cross(Y_, G_))
        R_ = (.0085 + .0075 * smooth(0, .20, T_)) * (1 - .72 * smooth(.40, 1.05, T_)); turn_ = a[:, None] + rng.normal(0, .35, m)[:, None] * T_; O = X_ * np.cos(turn_)[..., None] + Y_ * np.sin(turn_)[..., None]
        L = C_ + O * (R_ * f[:, None])[..., None]; S = unit(np.cross(G_, O)); wide = rng.uniform(.0085, .0130, m)[:, None] * (1 - .45 * T_); cell = rng.integers(0, 8, m); flip = rng.random(m) < .5
        ways.append((len(strips), L, O, S, wide[:, 0], rng.uniform(.80, 1.08, m) * (.72 + .28 * f), .8, tt, np.ones(m, bool), np.ones(3), 0, False, np.full(m, near[surface(knot[None])[2]][0])))
        V = np.stack([L - S * (wide / 2)[..., None], L + S * (wide / 2)[..., None]], 2); u = np.stack([cell + np.where(flip, .98, .02), cell + np.where(flip, .02, .98)], 1) / 8; uv = np.zeros((m, parts + 1, 2, 2)); uv[..., 0] = u[:, None]; uv[..., 1] = ((.008 + .984 * tt) / 2)[None, :, None]
        c = np.broadcast_to((rng.uniform(.80, 1.08, m)[:, None] * (.72 + .28 * f[:, None]) * (.80 + .20 * smooth(0, .2, T_)))[..., None], V.shape[:3]); base = np.arange(m * (parts + 1) * 2).reshape(m, parts + 1, 2); q4 = np.stack([base[:, :-1, 0], base[:, :-1, 1], base[:, 1:, 1], base[:, 1:, 0]], -1).reshape(-1, 4)
        hung.append(np.full(m * (parts + 1) * 2, near[surface(knot[None])[2]][0])); strips.append((V.reshape(-1, 3), O[:, :, None].repeat(2, 2).reshape(-1, 3), uv.reshape(-1, 2), c.reshape(-1), np.concatenate([q4[:, [0, 1, 2]], q4[:, [0, 2, 3]]]))); count["tail"] = m * parts * 2
        # a lock of her own wound round it, for single strands
        k_ = 26; t_ = np.linspace(0, 1, 13)[None]; a_ = rng.uniform(0, 6.3, k_)[:, None] + 2 * np.pi * .85 * t_; o_ = (np.arange(k_) / k_ * 2 * np.pi)[:, None] + .5 * t_; r_ = .0095 + .0040 * np.cos(o_)
        ring__ = np.stack([np.cos(a_) * r_, np.sin(a_) * r_, .0060 * np.sin(o_) + .006], -1) + knot; WO = np.stack([np.cos(a_) * np.cos(o_), np.sin(a_) * np.cos(o_), np.sin(o_)], -1); WG = unit(np.gradient(ring__, axis=1)); wound_ = (ring__, WO, unit(np.cross(WG, WO)))
        A, O = np.meshgrid(np.arange(17) / 16 * 2 * np.pi, np.arange(7) / 6 * 2 * np.pi, indexing="ij"); ring = np.stack([np.cos(A) * (.0095 + .0040 * np.cos(O)), np.sin(A) * (.0095 + .0040 * np.cos(O)), .0060 * np.sin(O) + .006], -1) + knot; nn = np.stack([np.cos(A) * np.cos(O), np.sin(A) * np.cos(O), np.sin(O)], -1)
        i = np.arange(17 * 7).reshape(17, 7); q4 = np.stack([i[:-1, :-1], i[1:, :-1], i[1:, 1:], i[:-1, 1:]], -1).reshape(-1, 4); ways.append((len(strips), *wound_, np.full(k_, .0036), rng.uniform(.70, 1.0, k_), .9, t_[0], np.ones(k_, bool), np.ones(3), 0, False, np.full(k_, near[surface(knot[None])[2]][0]))); hung.append(np.full(17 * 7, near[surface(knot[None])[2]][0])); strips.append((ring.reshape(-1, 3), nn.reshape(-1, 3), np.stack([.0625 + .012 * np.cos(O), .06 + .03 * np.sin(A)], -1).reshape(-1, 2), np.full(17 * 7, .62), np.concatenate([q4[:, [0, 1, 2]], q4[:, [0, 2, 3]]])))   # the knot is wound with her own hair
    else:
        # the head: back from the forehead, down at the sides and behind
        p, n, q = roots(1, *((950, .0054) if style == "full" else (1350, .0047) if style == "crop" else (600, .0074))); hem = smooth(.95, .55, q) * smooth(1.63, 1.66, p[:, 1]); m = len(p); mess = unit(rng.normal(0, 1, (m, 3))) * .20; lock = np.sin(p[:, 0] * 160 + 3 * np.sin(p[:, 1] * 60)) * .22
        def back(x, nn, t): side = smooth(.35, .85, np.abs(nn[:, 0])); hind = smooth(.0, .5, nn[:, 2]); return np.c_[np.sign(x[:, 0]) * .12 + lock * smooth(1.69, 1.63, x[:, 1]), .10 - .55 * side - 1.0 * hind, 1. - .55 * side - .4 * hind] + mess
        front = smooth(.0, -.06, p[:, 2]) * smooth(1.63, 1.67, p[:, 1]); low = smooth(1.60, 1.55, p[:, 1]); long = (.048 + .022 * front - .024 * low) * rng.uniform(.8, 1.2, m) * (1 - .35 * hem); high = (.0045 + .0065 * front + .002 * rng.random(m)) * (1 - .5 * low) * rng.uniform(.5, 1.4, m)
        if style == "long":
            # parted a little to one side, over the skull and behind or over the ear's rim, then straight down to the shoulder
            PART = .014; EAR = 1.612; swept = bool(os.environ.get("SWEPT"))   # SWEPT=1: no parting; high off the forehead and back, behind the ears, to the nape
            def lay(name, p, n, parts, wide, end, high, wild, few=None, tip=.55):
                m = len(p); side = np.where(p[:, 0] > PART, 1., -1.) * np.where(p[:, 2] > .050, np.clip(np.abs(p[:, 0] - PART) / .030, 0, 1), 1.); back = smooth(-.050, .060, p[:, 2]); mess = unit(rng.normal(0, 1, (m, 3))) * wild; clump = np.stack([np.sin(p @ np.array(w) + f) for w, f in (((210, 90, 150), 0), ((-120, 200, 190), 2), ((150, -160, 210), 4))], 1) * .07
                turn = np.arccos(np.clip(unit(p - head)[:, 1], -1, 1)); long = np.maximum((np.pi / 2 - turn), 0) * .105 + np.maximum(np.minimum(p[:, 1], EAR + .02) - end, .02)
                ang = np.arctan2(p[:, 0] - PART * .5, p[:, 2] + .01); many_ = 15; k_ = np.round((ang / (2 * np.pi) + .5) * many_ + rng.normal(0, .16, m)); at_ = (k_ / many_ - .5) * 2 * np.pi; step_ = np.sin(k_ * 2.4 + 1) * .5 + .5; long = long - .034 * step_ * (few is None) - .010 * rng.random(m) + .006
                if swept: long = long - .045 + .085 * smooth(.060, -.070, p[:, 2]) * smooth(1.61, 1.66, p[:, 1]); temple = smooth(.030, .005, p[:, 2]) * smooth(1.672, 1.650, p[:, 1]); long = long * (1 - temple) + temple * np.minimum(long, .028 + .9 * np.maximum(.045 - p[:, 2], 0) * .6)
                goal = np.c_[np.sin(at_) * .088, np.zeros(m), np.cos(at_) * .092 + .012]
                lift = .0042 * smooth(.0, -.06, p[:, 2]) * smooth(1.655, 1.680, p[:, 1]) * rng.uniform(.5, 1.3, m) if swept and few is None else np.zeros(m)
                def way(x, nn, t):
                    to_ = (goal - x) * (1., 0, 1.) * 16; to_ = np.clip(to_, -.42, .42) * smooth(.45, .80, t)
                    swing = np.c_[np.sin(at_), np.zeros(m), np.cos(at_)] * (.10 + .30 * (1 - step_[:, None])) * smooth(.80, 1., t)
                    return way0(x, nn, t) + (to_ + swing) * smooth(1.60, 1.56, x[:, 1])[:, None]
                def way0(x, nn, t):
                    over = smooth(EAR - .010, EAR + .060, x[:, 1])[:, None]   # on the skull: aside from the parting, and back past the temple
                    a = np.c_[side * (1.0 - .45 * back), -.35 * np.ones(m), .28 + .75 * back * np.ones(m) + .55 * smooth(-.01, -.06, x[:, 2])]; 
                    if swept: a = np.c_[np.clip(x[:, 0] * 7, -.55, .55) + .10 * np.sin(p[:, 0] * 130), -.15 * np.ones(m), 1.1 * np.ones(m)]; over = np.maximum(over, smooth(.030, .010, x[:, 2])[:, None])
                    a = unit(a - nn * (a * nn).sum(1, keepdims=True))
                    clearly = smooth(-.030, .004, x[:, 2])[:, None]; down = np.c_[-.06 * side, -np.ones(m), .0 * side] * clearly + np.c_[.02 * side, -np.ones(m), .95 * np.ones(m)] * (1 - clearly)   # before the ear it still goes back
                    return unit(a * over + down * (1 - over)) + clump * (.4 + .6 * t) + mess * (.35 + .25 * t) 
                count[name] = grow(p, n, way, long, wide, parts, lambda t: .0008 + (high + .0050 * smooth(1.655, 1.695, p[:, 1]) * np.sin(np.pi * np.clip(t * 1.7 + .12, 0, 1)) + lift * np.sin(np.pi * np.clip(t * 2.6 + .1, 0, 1))) * smooth(0, .12, t), 0 if few is None else 1, rng.uniform(.72, 1.06, m), few=few, hang=True, tip=tip, early=1.40, ears=True, root=.30, free=name == "rim") * parts * 2
            for name, many, gap, wide, high in (("head", 400, .0070, (.0100, .0170), (.0030, .0065)), ("over", 200, .0076, (.0070, .0120), (.0028, .0046))):
                p, n, q = roots(1, many, gap, lambda p, n: smooth(.45, .75, near_edge(p)) * (1. if name == "head" else smooth(1.63, 1.67, p[:, 1]))); m = len(p); lay(name, p, n, 6, rng.uniform(*wide, m), 1.482 + .022 * rng.random(m) ** 2 + .010 * np.abs(p[:, 0]) / .08, rng.uniform(*high, m), .10)
            p, n, q = roots(1, 70, .0052, lambda p, n: smooth(.022, .010, np.abs(p[:, 0] - PART * .5)) * smooth(.045, .060, p[:, 2]) * smooth(1.60, 1.62, p[:, 1])); m = len(p); lay("behind", p, n, 5, rng.uniform(.0100, .0160, m), 1.485 + .02 * rng.random(m), rng.uniform(.0030, .0060, m), .10)
            # by the parting nothing falls from further up, so roots stand closer there, both sides of it
            # close to the scalp along the parting, or by day the sky shines on a bare stripe
            p, n, q = roots(1, 190, .0026, lambda p, n: smooth(.020, .014, np.abs(p[:, 0] - PART)) * smooth(1.655, 1.668, p[:, 1]) * smooth(.45, .75, near_edge(p))); m = len(p); lay("seam", p, n, 3, rng.uniform(.0060, .0100, m), 1.640 + .02 * rng.random(m), rng.uniform(.0006, .0014, m), .10)
            p, n, q = roots(1, 230, .0042, lambda p, n: smooth(.042, .030, np.abs(p[:, 0] - PART)) * smooth(1.655, 1.672, p[:, 1]) * smooth(.35, .65, near_edge(p))); m = len(p); lay("crown", p, n, 4, rng.uniform(.0100, .0165, m), 1.590 + .02 * rng.random(m), rng.uniform(.0014, .0034, m), .07)
            line_ = lambda p, n: smooth(.0050, .0020, np.abs(p[:, 0] - PART)) * smooth(1.655, 1.68, p[:, 1]) * (p[:, 2] < .06)
            p, n, q = roots(1, 150, .0014, line_); m = len(p); p[:, 0] -= np.where(p[:, 0] > PART, 1., -1.) * .0012; lay("parting", p, n, 4, rng.uniform(.0045, .0080, m), 1.56 + .03 * rng.random(m), rng.uniform(.0020, .0050, m), .08)
            # below the ear it has to hold together: broad locks from the lower skull that swing outward at the end
            p, n, q = roots(1, 120, .0068, lambda p, n: smooth(1.640, 1.625, p[:, 1]) * smooth(1.575, 1.590, p[:, 1]) * (p[:, 2] > .012) * smooth(.3, .6, near_edge(p))); m = len(p); lay("full", p, n, 4, rng.uniform(.0150, .0250, m), 1.478 + .026 * rng.random(m), rng.uniform(.0030, .0075, m), .08, tip=.45)
            # some over the ear, lifted before they come to its rim
            p, n, q = roots(1, 34, .0030, lambda p, n: (p[:, 2] > -.016) * (p[:, 2] < .026) * smooth(1.632, 1.638, p[:, 1]) * smooth(1.662, 1.655, p[:, 1])); m = len(p); lay("rim", p, n, 7, rng.uniform(.0070, .0125, m), 1.500 + .020 * rng.random(m), rng.uniform(.0090, .0140, m), .05)
            for name, z0, z1 in (("before", -.030, .000), ("after", .022, .050)):
                p, n, q = roots(1, 60, .0036, lambda p, n: (p[:, 2] > z0) * (p[:, 2] < z1) * smooth(1.612, 1.622, p[:, 1]) * smooth(1.660, 1.645, p[:, 1]) * smooth(.3, .6, near_edge(p))); m = len(p); lay(name, p, n, 6, rng.uniform(.0070, .0120, m), 1.490 + .025 * rng.random(m), rng.uniform(.0030, .0070, m), .07)
            p, n, q = roots(1, 420, .0022, lambda p, n: smooth(.12, .45, near_edge(p)) * smooth(.95, .70, near_edge(p)) * smooth(1.58, 1.60, p[:, 1]) * (p[:, 2] < .03)); m = len(p); lay("edge", p, n, 2, rng.uniform(.0026, .0050, m), p[:, 1] - rng.uniform(.010, .028, m), rng.uniform(.0006, .0022, m), .22, few=rng.random(m) < 2)
        elif style == "crop":
            swirl = np.array((.012, 1.72, .070)); face = lambda p: smooth(.02, -.03, p[:, 2])
            def lay(name, p, n, q, parts, wide, long, high, wild, few=None, root=.18, pale=1.):
                """Round the whorl on top, down at the sides; in loose clumps that share a way, so that no rows show."""
                m = len(p); top = smooth(1.650, 1.70, p[:, 1]); clump = np.stack([np.sin(p @ np.array(w) + f) for w, f in (((310, 120, 170), 0), ((-140, 260, 230), 2), ((190, -210, 280), 4))], 1); mess = unit(rng.normal(0, 1, (m, 3))) * wild + clump * .20
                a = p - swirl; a = unit(a - n * (a * n).sum(1, keepdims=True)); u = top[:, None]
                w0 = unit(a + .45 * np.cross(n, a)) * u + np.c_[np.zeros(m), -np.ones(m), .30 * np.ones(m)] * (1 - u)
                count[name] = grow(p, n, lambda x, nn, t: w0 + mess * (.6 + .6 * t), long, wide, parts, lambda t: .0006 + high * np.sin(min(t * 1.25, 1.) * np.pi * .60), 0 if few is None else 1, pale * rng.uniform(.72, 1.06, m) * np.where(rng.random(m) < .12, .82, 1.), few=few, tip=.90, root=root) * parts * 2
            mixed = lambda m: np.exp(rng.normal(np.log(.0082), .34, m)).clip(.0042, .0165)
            inner = lambda p, n: smooth(.55, .85, near_edge(p)); up = lambda p: smooth(1.655, 1.675, p[:, 1])
            # a calm dark layer below; over it longer locks, bent, that run out to points
            for name, many, gap, parts, where in (("head", 260, .0062, 3, up), ("sides", 640, .0052, 2, lambda p: 1 - up(p))):
                p, n, q = roots(1, many, gap, lambda p, n, where=where: where(p) * inner(p, n)); m = len(p); top = smooth(1.650, 1.70, p[:, 1])
                lay(name, p, n, q, parts, mixed(m) * 1.25, (.018 + .012 * top) * rng.uniform(.75, 1.25, m), (.0014 + .0020 * top) * rng.uniform(.6, 1.3, m), .16, pale=.62, root=.35)
            for name, many, gap, parts, where in (("locks", 330, .0052, 5, lambda p: smooth(1.640, 1.670, p[:, 1])), ("low", 210, .0066, 4, lambda p: 1 - smooth(1.640, 1.670, p[:, 1]))):
                p, n, q = roots(1, many, gap, lambda p, n, where=where: where(p) * inner(p, n)); m = len(p); top = smooth(1.640, 1.690, p[:, 1]); front = smooth(-.01, -.06, p[:, 2]) * top; low = smooth(1.60, 1.56, p[:, 1])
                lay(name, p, n, q, parts, mixed(m) * 1.15, (.027 + .020 * top + .004 * front - .008 * low) * rng.uniform(.70, 1.30, m), (.0036 + .0058 * top) * rng.uniform(.5, 1.4, m) * (1 - .4 * low), .26)
            # toward every edge ever finer, shorter and flatter, at last single hairs
            p, n, q = roots(1, 950, .0017, lambda p, n: smooth(.10, .40, near_edge(p)) * smooth(.97, .72, near_edge(p))); m = len(p); deep = smooth(.30, .85, near_edge(p)); top = smooth(1.650, 1.70, p[:, 1])
            lay("edge", p, n, q, 1, (.0026 + .0036 * deep) * rng.uniform(.7, 1.3, m), (.0050 + .0080 * deep + .006 * top * deep) * rng.uniform(.6, 1.4, m), (.0006 + .0016 * deep) * rng.uniform(.5, 1.5, m), .34, few=rng.random(m) < 2)
            # and a few that go their own way
            p, n, q = roots(1, 120, .010, inner); m = len(p); top = smooth(1.650, 1.70, p[:, 1]); lay("strays", p, n, q, 3, rng.uniform(.0035, .0060, m), (.020 + .022 * top) * rng.uniform(.8, 1.3, m), (.0050 + .0085 * top) * rng.uniform(.6, 1.4, m), .75, few=np.ones(m, bool))
        else:
            count["head"] = grow(p, n, back, long, rng.uniform(.0120, .0185, m) * (1 - .35 * hem) * (.62 if style == "full" else 1.), 4, lambda t: high * np.sin(min(t * 1.25, 1.) * np.pi * .62) + .0012, 0, rng.uniform(.66 if style == "full" else .80, 1.04 if style == "full" else 1.02, m) * ((.50 + .50 * smooth(1.535, 1.600, p[:, 1])) if style == "full" else 1.)) * 8
    if style == "curls":
        # along the forehead and the temples tiny ones, denser than the cap and flat on the skin, fewer the further out
        def out_(p, n):
            w = smooth(1.575, 1.60, p[:, 1]) * (p[:, 2] < .03); e = np.zeros(len(p)); i = np.where(w > 0)[0]; e[i] = near_edge(p[i]); return w * smooth(.06, .60, e) * smooth(.98, .70, e)
        p, n, q = roots(1, 700, .0014, out_); m = len(p); inside = smooth(.25, .75, near_edge(p)); mess = unit(rng.normal(0, 1, (m, 3)))
        count["hem"] = grow(p, n, lambda x, nn, t: np.c_[np.sign(x[:, 0]) * .1, np.full(m, .15), np.full(m, .55)] + mess * (.9 if t < .7 else -.6), (.0035 + .0045 * inside) * rng.uniform(.8, 1.2, m), rng.uniform(.0030, .0042, m) * (1 + .5 * inside), 1, lambda t: (.0008 + .0022 * inside) * t, 0, rng.uniform(.78, 1.0, m)) * 2
    # and along the hairline short fine ones, a few at a time, that soften it
    temple = lambda p: (smooth(1.590, 1.600, p[:, 1]) * smooth(1.655, 1.640, p[:, 1]) * smooth(.012, .0, p[:, 2]) * (np.abs(p[:, 0]) > .045)) * .5 if style == "tied" and not HAIRS else np.zeros(len(p))
    p, n, q = roots(1, dict(tied=620, curls=1, crop=1, long=1).get(style, 330), .0030, lambda p, n: np.maximum(smooth(.90, .55, near_edge(p)) * smooth(1.60, 1.64, p[:, 1]) * (p[:, 2] < .03), temple(p))); m = len(p); mess = unit(rng.normal(0, 1, (m, 3))) * .35
    count["fine"] = 0 if style in ("crop", "long") or style == "tied" and HAIRS else grow(p, n, lambda x, nn, t: np.c_[np.sign(x[:, 0]) * .15, .10 - .5 * smooth(.35, .85, np.abs(nn[:, 0])), 1. - .5 * smooth(.35, .85, np.abs(nn[:, 0]))] + mess, rng.uniform(.012, .024, m) * (1. if style != "tied" else rng.uniform(.6, 1.7, m)), rng.uniform(.006, .010, m), 2, lambda t: rng.uniform(.8, 1.2) * .0040 * t * np.ones(m), 1, rng.uniform(.85, 1.02, m), few=np.ones(m, bool)) * 4
    if style in ("crop", "long"):
        # hers: dense and dark, lying outward and up, at the end down; the few by the nose upright
        p, n, q = roots(0, 520, .00082, lambda p, n: (p[:, 2] < -.05) * 1.); m = len(p); mess = unit(rng.normal(0, 1, (m, 3))) * .12; inner = smooth(.024, .012, np.abs(p[:, 0]))
        count["brows"] = grow(p, n, lambda x, nn, t: np.c_[np.sign(x[:, 0]) * (1 - .6 * inner), .34 + .8 * inner - 20 * (np.abs(x[:, 0]) - .026).clip(0), np.zeros(len(x))] + mess, rng.uniform(.0060, .0092, m), rng.uniform(.0022, .0038, m), 2, lambda t: .0009 * t + .0003, 1, rng.uniform(.34, .58, m), only=7, root=.8) * 4
    else:
        # brows: outward and a little up, then down at their ends
        p, n, q = roots(0, dict(short=190, full=620, curls=150).get(style, 260), (.0008 if style == "full" else .0019) if style != "tied" else .00135, lambda p, n: (p[:, 2] < -.05) * (.40 + .60 * smooth(.012, .028, np.abs(p[:, 0])))); m = len(p); mess = unit(rng.normal(0, 1, (m, 3))) * (.22 if style in ("short", "full") else .12); inner = smooth(.026, .013, np.abs(p[:, 0]))   # by the nose they stand up
        count["brows"] = grow(p, n, lambda x, nn, t: np.c_[np.sign(x[:, 0]) * (1 - .55 * inner), .40 + .7 * inner - 16 * (np.abs(x[:, 0]) - .018).clip(0), np.zeros(len(x))] + mess, rng.uniform(.0065, .0100, m) * (1.25 if style in ("short", "full") else 1.), rng.uniform(.0036, .0050, m) * (.80 if style == "full" else 1. if style != "tied" else .34 + .16 * smooth(.2, .8, q)), 2, lambda t: (.0008 if style not in ("short", "full") else .0020) * t + .0002, 1, rng.uniform(.8, 1., m) * (.55 if style == "full" else 1. if style != "tied" else .85), only=7) * 4
    if HAIRS:
        wanted = set(i for i, name in enumerate(laid) if name in os.environ["ONLY"].split(",")) if os.environ.get("ONLY") else set(range(len(strips))); ways_ = [w for w in ways if w[0] in wanted]; much = [(w[4] * np.linalg.norm(np.diff(w[1], axis=1), axis=2).sum(1) ** .5 * w[8] * (.8 if w[11] else 1.) * (dict(over=2.4, before=1., crown=1.7, parting=2.2, seam=1.5).get(laid[w[0]], 1.) if style == "long" else 1.)) for w in ways_]
        if style == "long":
            E_ = Q[ear]; much = [x * (1 + 2.2 * (((w[1][:, :, 1] < E_[:, 1].max()) & (w[1][:, :, 1] > E_[:, 1].min()) & (w[1][:, :, 2] > E_[:, 2].min() - .004) & (w[1][:, :, 2] < E_[:, 2].max() + .004)).any(1))) for x, w in zip(much, ways_)]
        whole = sum(x.sum() for x in much); strips, hung, count = [], [], {}; K = (12 if STRIPS else 15) if style == "long" else (8 if STRIPS else 14) if style == "tied" else 10; K = int(os.environ.get("BENDS", K)); wider_ = float(os.environ.get("WIDER", 1))   # for further off: fewer strips, wider, with fewer bends
        for (_, L, O, S, wide, dark, root, tt, clear, tint, row, few, on), x in zip(ways_, much):
            many = rng.poisson(x / whole * HAIRS); i = np.repeat(np.arange(len(L)), many); m = len(i)
            if not m: continue
            if style == "crop":   # cut shorter, thinner and sparser toward temples, sideburns and nape; not over the forehead
                foot = L[i, 0]; rim = (1 - smooth(1.620, 1.645, foot[:, 1]) * (foot[:, 2] < .02)) * (1 - smooth(.50, .97, near_edge(foot))); stays = rng.random(m) > .55 * rim; i, rim = i[stays], rim[stays]; m = len(i)
            elif style in ("full", "short"):   # a beard too: at its edge locks stood like the teeth of a comb
                stays = rng.random(m) < np.maximum(smooth(.42, .86, np.maximum(near_edge(L[i, 0]), near_edge(L[i, 0], bearded))), smooth(-.045, -.062, L[i, 0, 2])); i = i[stays]; m = len(i); rim = np.zeros(m)
            elif style in ("long", "tied") and not STRIPS:   # toward its edge hair grows thinner, or the line at the temple is a shape cut out of paper
                stays = rng.random(m) < (.10 + .90 * smooth(.30, .82, near_edge(L[i, 0])) if style == 'long' else smooth(.42, .84, near_edge(L[i, 0])) * ~((L[i, 0, 1] < 1.608) & (L[i, 0, 2] < .038))); i = i[stays]; m = len(i); rim = np.zeros(m)
            else: rim = np.zeros(m)
            a = rng.uniform(-1, 1, m); b = rng.uniform(-.2, 1, m); goes = (1 - (.42 if style != "long" else .14) * rng.random(m) ** 1.5) * (1 - .62 * rim); u = np.linspace(0, 1, K + 1)[None] * goes[:, None]; q = L.shape[1] - 1; at_ = u * q; j = np.minimum(at_.astype(int), q - 1); f = (at_ - j)[..., None]; pick = lambda A: A[i[:, None], j] * (1 - f) + A[i[:, None], j + 1] * f
            c, o, s_ = pick(rounded(L, q) if q < 2 else L), unit(pick(O)), unit(pick(S)); w_ = wide[i, None] * .62; loose = rng.random(m) < .05; wild = np.where(loose, 2.6, 1.)[:, None] * .00055 * np.minimum(u * 2.5, 1)
            wisp = np.round(a * 1.6) / 1.6 * .8; spread = (a[:, None] + (wisp - a)[:, None] * .84 * smooth(.05, .8, u)) * (1 - (.35 if style != "crop" else .35 + .50 * smooth(-.02, -.05, L[i, 0, 2]) * smooth(1.60, 1.63, L[i, 0, 1])) [:, None] * u ** 2 if style == "crop" else 1 - .35 * u ** 2)   # over the forehead a lock runs to a point
            wave = lambda: np.sin(u * rng.uniform(3, 11, (m, 1)) + rng.uniform(0, 6.3, (m, 1))) * rng.normal(0, 1, (m, 1))
            X = c + s_ * (w_ * spread + wild * wave())[..., None] + o * (.0016 * b[:, None] * np.minimum(u * 5, 1) + np.abs(wild * wave()) * .8)[..., None]
            if style == "long":
                foot = X[:, 0]; side = np.where(foot[:, 0] > .014, 1., -1.); wide_ = np.where(rng.random(m) < .5, .012, .036); by = smooth(wide_ + .004, wide_, np.abs(foot[:, 0] - .014)) * smooth(1.650, 1.662, foot[:, 1]) * (rng.random(m) < .8) * (not os.environ.get("SWEPT"))
                was_ = X[:, :, 0].copy(); X[:, :, 0] += (.014 + side * rng.uniform(.0002, .0012, m) - foot[:, 0])[:, None] * by[:, None] * smooth(.34, 0., u); X[:, :, 1] += (was_ ** 2 - X[:, :, 0] ** 2) / (2 * .085)   # up to the line of the parting itself, over the round of the skull
                swept_ = bool(os.environ.get("SWEPT")); down__ = 1.466; oval_ = (.085, 1., .095)
                if swept_:   # combed back it ends where it will, but what flies highest and widest goes: a wild head is another cut
                    f_ = X - (0., 1.625, .012); r_ = np.linalg.norm(f_ / (.090, .108, .135), axis=2).max(1); wild_ = r_ > np.quantile(r_, .93) if m > 40 else r_ > 9; X[wild_] = X[wild_][:, :1]; X = lies(X, .008 + .008 * rng.random((m, 1)) + .028 * smooth(1.600, 1.535, X[:, :, 1])); loop_ = ((X[:, :, 1] < 1.612) & (X[:, :, 2] < .034) & (np.abs(X[:, :, 0]) > .070)).any(1) & (rng.random(m) > .04); X = ends(X, loop_)   # behind the ear, not round it
                else:   # nobody's hair ends in the air: it falls on, close to the others, to the line it is cut at
                    most_ = 1.10 + .06 * rng.random((m, 1))
                    def close_(X): f_ = X * (1., 0., 1.) - (0., 0., .012); r_ = np.maximum(np.linalg.norm(f_ / oval_, axis=2), 1e-6); return X + f_ * (np.where(r_ > most_, (most_ + (r_ - most_) * .15) / r_, 1.) - 1)[..., None]   # none flies out in a wide bow
                    X = close_(X)
                    X = lies(X, (.006 + .0055 * rng.random((m, 1))) * (.22 + .78 * smooth(0, .42, u)) + .05 * smooth(1.612, 1.570, X[:, :, 1]))
                    way__ = unit(X[:, -1] - X[:, -2]); at__ = X[:, -1].copy(); more_ = [X]; step__ = ((at__[:, 1] - down__).clip(0) * np.where(rng.random(m) < .9, 1., rng.uniform(.3, .9, m)) * 1.12 / 16)[:, None]; size_ = 1.02 + .07 * np.maximum(b, 0) + .03 * rng.random(m)
                    for _ in range(16):
                        flat_ = at__ * (1., 0., 1.) - (0., 0., .012); r__ = np.linalg.norm(flat_ / oval_, axis=1); low__ = smooth(1.66, 1.60, at__[:, 1])[:, None]
                        want_ = np.array((0., -1., 0.)) + unit(flat_) * ((size_ * (1 - .11 * smooth(1.590, 1.485, at__[:, 1])) - r__) * 3.5).clip(-.8, .35)[:, None] * low__ + unit(flat_) * (1 - low__) * .45 + np.array((0., 0., .9)) * smooth(.010, -.025, at__[:, 2])[:, None]
                        way__ = unit(way__ * .72 + unit(want_) * .28); at__ = at__ + way__ * step__; more_.append(at__[:, None])
                    long__ = np.concatenate(more_, 1); d__ = np.concatenate([np.zeros((m, 1)), np.linalg.norm(np.diff(long__, axis=1), axis=2).cumsum(1)], 1); want__ = np.linspace(0, 1, K + 1)[None] ** (1.45 if STRIPS else 1.) * d__[:, -1:]; j__ = np.stack([np.searchsorted(d__[r], want__[r], side="right") - 1 for r in range(m)]).clip(0, d__.shape[1] - 2); r__ = np.arange(m)[:, None]; f__ = ((want__ - d__[r__, j__]) / np.maximum(d__[r__, j__ + 1] - d__[r__, j__], 1e-9)).clip(0, 1)[..., None]; X = close_(long__[r__, j__] * (1 - f__) + long__[r__, j__ + 1] * f__)
                # whoever has an ear under the hair: no strand goes through it
                E_ = Q[ear]; flat = X.reshape(-1, 3); ask = np.where((flat[:, 1] > E_[:, 1].min() - .01) & (flat[:, 1] < E_[:, 1].max() + .012) & (flat[:, 2] > E_[:, 2].min() - .008) & (flat[:, 2] < E_[:, 2].max() + .008) & (np.abs(flat[:, 0]) > .055))[0]; out_ = np.zeros(len(flat))
                for part_ in np.array_split(ask, max(1, len(ask) // 4000)):
                    q_ = flat[part_]; d2 = ((q_[:, None, 1:] - E_[None, :, 1:]) ** 2).sum(-1); same = np.sign(q_[:, None, 0]) == np.sign(E_[None, :, 0]); far_ = np.where(same & (d2 < .010 ** 2), np.abs(E_[None, :, 0]), 0.).max(1); out_[part_] = np.where(far_ > 0, (far_ + .0030 + .0035 * np.maximum(b[part_ // (K + 1)], 0) - np.abs(q_[:, 0])).clip(0, .03), 0.)
                out_ = out_.reshape(m, K + 1)
                for _ in range(2): out_ = np.maximum(out_, .5 * out_ + .25 * (np.pad(out_, ((0, 0), (1, 0)))[:, :-1] + np.pad(out_, ((0, 0), (0, 1)), mode="edge")[:, 1:]))
                X[:, :, 0] += np.sign(X[:, :, 0]) * out_ * np.minimum(u * 6, 1)
                if swept_: X = ends(X, out_.max(1) > .006, out_ > .003)   # combed behind the ear, not laid round it
                lone = ((X[:, :, 1] < 1.605) & (X[:, :, 2] < -.020)).any(1) & (rng.random(m) > .12); X[lone] = X[lone][:, :1]   # a few before the temple, no bundle: the rest have no length
            if style == "long" and not os.environ.get("SWEPT"):   # cut in one line, a little soft
                line__ = 1.474 + .0014 * np.sin(np.arctan2(X[:, -1, 0], X[:, -1, 2]) * 23 + 1.3 * np.sin(X[:, -1, 0] * 90)) + .006 * np.abs(rng.normal(0, 1, m)).clip(0, 3) + .012 * (rng.random(m) < .12) * rng.random(m); over_ = X[:, -1, 1] < line__; cut_ = np.where(over_, ((X[:, 0, 1] - line__) / np.maximum(X[:, 0, 1] - X[:, -1, 1], 1e-4)).clip(.1, 1), 1.); q_ = np.linspace(0, 1, K + 1)[None] * cut_[:, None] * K; j_ = np.minimum(q_.astype(int), K - 1); f_ = (q_ - j_)[..., None]; r_ = np.arange(m)[:, None]; X = X[r_, j_] * (1 - f_) + X[r_, j_ + 1] * f_
            if style in ("full", "short"):   # none within the mouth, none in the nostrils, and over the lip they end where the lips meet
                gone_ = ((np.abs(X[:, :, 0]) < .050) & (X[:, :, 2] > -.045) & (X[:, :, 1] > 1.510)).any(1) | ((np.abs(X[:, :, 0]) < .020) & (X[:, :, 1] > 1.5625) & (X[:, :, 2] < -.070)).any(1)
                gone_ |= ((X[:, 0, 0] / .0265) ** 2 + ((X[:, 0, 1] - 1.5335) / .0125) ** 2 < rng.uniform(.72, 1.05, m)) & (X[:, 0, 2] < -.062)   # nor on the lips
                X[gone_] = X[gone_][:, :1]; over_lip = (np.abs(X[:, :, 0]) < .025) & (X[:, :, 1] < 1.5455 - .0045 * rng.random((m, 1)) - .004 * (X[:, :, 0] / .025) ** 2) & (X[:, :, 2] < -.066); X = ends(X, over_lip.any(1) & (X[:, 0, 1] > 1.543), over_lip)
                print("gone", int(gone_.sum()), "at the lip", int((over_lip.any(1) & (X[:, 0, 1] > 1.543)).sum()))
            if style in ("full", "short"): stub_ = np.linalg.norm(np.diff(X, axis=1), axis=2).sum(1) < .0048; X[stub_] = X[stub_][:, :1]   # short thick dashes are no hair
            if style in ("long", "tied"):   # a hair bends, it has no corner: what was pushed round an ear or over an edge in one step has no length
                leg_ = np.diff(X, axis=1); far_ = np.linalg.norm(leg_, axis=2); leg_ = leg_ / np.maximum(far_, 1e-9)[..., None]; turn_ = np.where((far_[:, 1:] > 4e-4) & (far_[:, :-1] > 4e-4), (leg_[:, 1:] * leg_[:, :-1]).sum(2), 1.)
                sharp_ = turn_.min(1) < (.60 if STRIPS else .86); 
                if style == "tied" and not STRIPS: sharp_ |= (np.minimum(turn_.min(1), ((leg_[:, :1] * leg_).sum(2))[:, :K // 2].min(1)) < .93) & (near_edge(L[i, 0]) < .62)   # at the hairline the crooked ones go altogether
                print("corners", int(sharp_.sum()), "of", m); X[sharp_] = X[sharp_][:, :1]
            T_ = unit(np.gradient(X, axis=1)); N2 = unit(o - T_ * (o * T_).sum(2, keepdims=True)); thin = (36000 / max(HAIRS, 1)) ** .5 * (rng.uniform(.000066, .000108, m) * (1 - .35 * rim))[:, None] * (1 - (.75 if style != "long" else .55) * u ** 3) if not few else rng.uniform(.000045, .00007, m)[:, None] * (1 - .8 * u ** 2)
            even_ = STRIPS and style in ("long", "tied"); tone = np.clip(rng.normal(.80, .065 if even_ else .14, m), .45, 1.1)[:, None] * (dark[i, None] ** .5 * np.mean(dark) ** .5 if even_ else dark[i, None]) * (root + (1 - root) * smooth(0, .6, u)) * ((.68 + .32 * smooth(-.2, .9, b)[:, None]) if even_ else (.42 + .58 * smooth(-.2, .9, b)[:, None])); cast = np.cross(N2, T_) * .0003
            if STRIPS:
                S_ = unit(np.cross(T_, N2)); roll_ = rng.normal(0, .22, m)[:, None, None]; S_ = S_ * np.cos(roll_) + N2 * np.sin(roll_); half_ = ((wide[i] * .46).clip(.0014, .0056) * wider_ * rng.uniform(.75, 1.2, m))[:, None] * (.75 + .25 * smooth(0, .3, u)) * (1 - .25 * u ** 2); half_ = half_ * ((.34 + .66 * smooth(.10, .60, near_edge(L[i, 0])))[:, None] if style in ("long", "tied") else 1.); cast = S_ * half_[..., None]   # narrow where the hair begins, or the line over the forehead has steps
                cell_ = rng.integers(5, 7, m) if few else rng.integers(0, 8, m); flip_ = rng.random(m) < .5; u_ = np.stack([cell_ + np.where(flip_, .98, .02), cell_ + np.where(flip_, .02, .98)], 1) / 8; v_ = ((1 if few else 0) + .008 + (.92 if few else .80) * np.linspace(0, 1, K + 1)) / 2   # longest hairs of the picture are cut off at the line
            V = np.stack([X - cast, X + cast], 2); G_ = np.concatenate([np.repeat(T_[:, :, None], 2, 2), np.broadcast_to(np.array((-1., 1.))[None, None, :, None], V.shape[:3] + (1,))], 3); uv = np.stack([np.repeat(thin[:, :, None], 2, 2) * 1000, np.broadcast_to(rng.random(m)[:, None, None], V.shape[:3])], 3)
            if STRIPS: uv = np.stack([np.broadcast_to(u_[:, None], V.shape[:3]), np.broadcast_to(v_[None, :, None], V.shape[:3])], 3)
            base = np.arange(m * (K + 1) * 2).reshape(m, K + 1, 2); q4 = np.stack([base[:, :-1, 0], base[:, :-1, 1], base[:, 1:, 1], base[:, 1:, 0]], -1).reshape(-1, 4)
            strips.append((V.reshape(-1, 3), np.repeat(N2[:, :, None], 2, 2).reshape(-1, 3), uv.reshape(-1, 2), np.repeat(tone[:, :, None], 2, 2).reshape(-1)[:, None] * tint, np.concatenate([q4[:, [0, 1, 2]], q4[:, [0, 2, 3]]]), G_.reshape(-1, 4))); hung.append(np.repeat(on[i], (K + 1) * 2)); count["hairs"] = count.get("hairs", 0) + m
        if style == "curls" and not STRIPS:
            # Close curls: bundles of hairs that wind together round one bent axis standing off the head, each a little its own way; smaller, shorter and flatter toward the edge.
            cap_ = [z[:2] for z in (roots(1, 4300, .0019, lambda p, n: smooth(.35, .70, near_edge(p))), roots(1, 1300, .0014, lambda p, n: smooth(.06, .40, near_edge(p)) * smooth(.95, .60, near_edge(p))))]
            strips, hung, count, K = [], [], {}, 21; share_ = (.70, .16, .14); under_ = False
            for (p, n), part_, hem_ in zip(cap_ + cap_[:1], share_, (False, True, False)):
                m = len(p); edge_ = smooth(.35, 1., near_edge(p)) if not hem_ else .30 * smooth(.1, .7, near_edge(p)); low_ = smooth(1.60, 1.55, p[:, 1]); tall_ = (.0135 + .0085 * rng.random(m)) * (.30 + .70 * edge_) * (1 - .40 * low_); mess = unit(rng.normal(0, 1, (m, 3)))
                lean_ = unit(n + mess * .95 + np.array((0., .10, .10))); bow_ = unit(np.cross(lean_, unit(rng.normal(0, 1, (m, 3))))) * (tall_ * rng.uniform(.10, .34, m))[:, None]; side_ = unit(np.cross(lean_, mess + .01)); over_ = np.cross(lean_, side_)
                if under_:   # flat on the head and dark, or one looks between them at the skin
                    lean_ = unit(mess - n * (mess * n).sum(1, keepdims=True) * .88); side_ = unit(np.cross(lean_, mess[::-1] + .01)); over_ = np.cross(lean_, side_); bow_ = bow_ * .3
                big_ = rng.uniform(.0014, .0029, m) * (.55 + .45 * edge_); turns_ = rng.uniform(2.0, 3.6, m) * (.55 + .45 * edge_); hand_ = np.where(rng.random(m) < .5, 1., -1.); at0_ = rng.uniform(0, 6.3, m); shade_ = rng.uniform(.68, 1.08, m)
                i = rng.integers(0, m, int(HAIRS * part_)); k_ = len(i); u = np.linspace(0, 1, K + 1)[None]; goes = rng.uniform(.70, 1.04, k_)[:, None]; t_ = u * goes
                turn_ = at0_[i, None] + rng.normal(0, .55, k_)[:, None] + hand_[i, None] * 2 * np.pi * (turns_[i, None] + rng.normal(0, .12, k_)[:, None]) * t_; r_ = (big_[i] * np.exp(rng.normal(0, .20, k_)))[:, None] * smooth(0., .22, t_) * (1 - .25 * t_)
                axis_ = p[i, None] - n[i, None] * .0006 + lean_[i, None] * (tall_[i, None] * t_)[..., None] + bow_[i, None] * (np.sin(t_ * np.pi * .8))[..., None] + (rng.normal(0, 1, (k_, 3)) * .00035)[:, None] * np.minimum(t_ * 4, 1)[..., None]
                ring_ = side_[i, None] * np.cos(turn_)[..., None] + over_[i, None] * np.sin(turn_)[..., None]; X = axis_ + ring_ * r_[..., None]; T_ = unit(np.gradient(X, axis=1)); o = unit(n[i, None] * .8 + ring_ * .6); N2 = unit(o - T_ * (o * T_).sum(2, keepdims=True))
                thin = rng.uniform(.000062, .000100, k_)[:, None] * (1 - .5 * u ** 4); tone = (shade_[i] * (.5 if under_ else 1.) * rng.uniform(.85, 1.12, k_))[:, None] * (.34 + .66 * smooth(.05, .75, t_)) * (.80 + .20 * (ring_ * n[i, None]).sum(2)); cast = np.cross(N2, T_) * .0003
                V = np.stack([X - cast, X + cast], 2); G_ = np.concatenate([np.repeat(T_[:, :, None], 2, 2), np.broadcast_to(np.array((-1., 1.))[None, None, :, None], V.shape[:3] + (1,))], 3); uv = np.stack([np.repeat(thin[:, :, None], 2, 2) * 1000, np.broadcast_to(rng.random(k_)[:, None, None], V.shape[:3])], 3)
                base = np.arange(k_ * (K + 1) * 2).reshape(k_, K + 1, 2); q4 = np.stack([base[:, :-1, 0], base[:, :-1, 1], base[:, 1:, 1], base[:, 1:, 0]], -1).reshape(-1, 4); on_ = near[surface(p)[2]]
                strips.append((V.reshape(-1, 3), np.repeat(N2[:, :, None], 2, 2).reshape(-1, 3), uv.reshape(-1, 2), np.repeat(tone[:, :, None], 2, 2).reshape(-1)[:, None] * np.ones(3), np.concatenate([q4[:, [0, 1, 2]], q4[:, [0, 2, 3]]]), G_.reshape(-1, 4))); hung.append(np.repeat(on_[i], (K + 1) * 2)); count["under" if under_ else "coils" if not hem_ else "hem coils"] = k_; under_ = hem_; print("bundles", m)
    elif os.environ.get("ONLY"):   # the pieces of the count, in the order they were laid
        want = [i for i, name in enumerate(laid) if name in os.environ["ONLY"].split(",")]; print("pieces", list(count), "kept", want); strips, hung = [strips[i] for i in want], [hung[i] for i in want]
    V, NN, UV, C, T, W_, at = [], [], [], [], [], [], 0
    for v, nn, uv, c, t, *way_ in strips: W_.append(way_[0] if way_ else np.tile((0., -1., 0.), (len(v), 1))); V.append(v); NN.append(nn); UV.append(uv); C.append(c); T.append(t + at); at += len(v)
    # what throws the shadow: the skin under all of it, lifted to the middle of the hair, in few large triangles
    G = P[F].mean(1); g = mark(U[F].mean(1), 1), mark(U[F].mean(1), 2); keep = (np.maximum(*g) > .3) & ((unit(np.cross(tri[:, 1] - tri[:, 0], tri[:, 2] - tri[:, 0])) * unit(G - head)).sum(1) > .1); T0 = F[keep]; up = np.zeros(len(P)); np.maximum.at(up, T0.ravel(), np.repeat(np.where(g[0] > g[1], .0065, .0040)[keep], 3)); X = P + Nn * up[:, None]
    for size in np.arange(.006, .02, .0005):
        ids, inv = np.unique(np.floor(X[T0.ravel()] / size).astype(int), axis=0, return_inverse=True); inv = inv.ravel(); t = inv.reshape(-1, 3); t = t[(t[:, 0] != t[:, 1]) & (t[:, 1] != t[:, 2]) & (t[:, 0] != t[:, 2])]; t = t[np.unique(np.sort(t, 1), axis=0, return_index=True)[1]]
        if len(t) <= 1500: break
    many = np.bincount(inv); Y = np.stack([np.bincount(inv, X[T0.ravel()][:, i]) / many for i in range(3)], 1); print("shadow", len(t))
    print(count, "triangles", sum(map(len, T))); C = [c if c.ndim == 2 else c[:, None].repeat(3, 1) for c in C]; V, NN, UV, C, T, on, W_ = map(np.concatenate, (V, NN, UV, C, T, hung, W_)); use, T = np.unique(T, return_inverse=True); T = T.reshape(-1, 3); shade = near[surface(Y)[2]]
    # on, shadow_on: the point of the one skin each hangs on, whose weights (body and face) it takes: a whole strip those of its root
    np.savez(out, P=V[use], N=NN[use], U=UV[use], C=C[use], G=W_[use], F=T, on=on[use], shadow_P=Y, shadow_F=t, shadow_on=shade); a = finer() if SMOOTH and style != "curls" else picture(style == "curls"); Image.fromarray((a * 255 + .5).astype("u1"), "RGBA").save(png)
if __name__ == "__main__": main(*sys.argv[1:6])
