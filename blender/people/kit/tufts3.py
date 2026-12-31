"""Hair and beard as many narrow tufts: each a thin strip with a picture of ten to thirty single hairs, cut out hard, rooted where <who>-c.png
says that hair (second number) or beard (third) grows. Thinner toward every edge, because fewer take root there. A budget per head: 12,000 triangles.
python3 tufts.py <suit-<who>.npz> <who>-c.png <out.npz> <out.png> [short | full: short hair with a full, hanging beard | tied: back into a knot, with a tail | curls: close curls and a short beard]     looked at beside reference/beard/03.jpg; lengths are by eye from there"""
import os, sys, pathlib, numpy as np; from PIL import Image, ImageFilter
import joints
N_ = 1024; rng = np.random.default_rng(5)
unit = lambda v: v / np.maximum(np.linalg.norm(v, axis=-1, keepdims=True), 1e-9)
smooth = lambda a, b, x: (lambda t: t * t * (3 - 2 * t))(np.clip((x - a) / (b - a), 0, 1))
def picture(curly=False):
    """Above, eight locks of the head, long and lying together; below, eight tufts of a beard, short and spread. Root at the top of each. Gray only: the game dyes it."""
    big = 2; n = N_ * big; col = np.full((n, n), .62, np.float32); al = np.zeros((n, n), np.float32); w = n // 8
    for row, (many, high, thick, spread, wave) in enumerate(((44, .98, 1.35, .36, .05), (30, .95, 1.15, .46, .10))):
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
                for i in range(9):
                    m = 1000; t = np.linspace(0, 1, m); long = (.96 - .30 * rng.random()) * (n // 2 - 30); late = rng.uniform(0, .12) * (n // 2); x = x0 + (i - 4) * w * .098 + rng.normal(0, w * .012) + w * rng.normal(0, .07) * t ** 2; y = y0 + late + t * (long - late); half = 2.6 * (1 - .75 * t ** 2.5); shade = np.clip(rng.normal(.84, .08), .6, 1.)
                    for o in range(-3, 4): ok = np.abs(o) <= half; xi = np.round(x + o).astype(int)[ok].clip(0, n - 1); yi = y.astype(int)[ok]; al[yi, xi] = 1; col[yi, xi] = shade
                continue
            for i in range(7 if few else many + rng.integers(-3, 4)):
                a = rng.uniform(-1, 1); long = high * (1 - .42 * abs(a) ** 1.5 - rng.uniform(0, .22)) * (n // 2 - 14); m = int(long); t = np.linspace(0, 1, m)
                root = a * w * (.30 if row == 0 else .42 if few else .22); tip = a * w * spread * (.60 if row == 0 else 1.) + rng.normal(0, w * .05); x = x0 + root + (tip - root) * t ** 1.4 + np.sin(t * (rng.uniform(14, 24) if curly else rng.uniform(2, 5)) + rng.uniform(0, 6)) * w * wave * t * rng.uniform(.2, 1)
                late = rng.uniform(0, .10) if row == 0 else 0.; y = y0 + t * long; shade = np.clip(rng.normal(.86, .13), .45, 1.); half = thick * big * (.55 + .45 * (1 - t ** 3)) * rng.uniform(.7, 1.15)
                for o in range(-5, 6):
                    xi = np.round(x + o).astype(int); ok = (t >= late) & (np.abs(xi + .0 - x) <= half) & (xi >= k * w + 2) & (xi < (k + 1) * w - 2); yi = y.astype(int)[ok]; xi = xi[ok]; al[yi, xi] = 1; col[yi, xi] = shade * (.78 + .22 * smooth(0, .35, t[ok])) * (1 - .18 * abs(o) / 5)
    shrink = lambda a: a.reshape(N_, big, N_, big).mean((1, 3)); a = shrink(al); c = shrink(col * al) / np.maximum(a, 1e-3); full = lambda v, r_: np.asarray(Image.fromarray((np.clip(v, 0, 1) * 255).astype("u1")).filter(ImageFilter.GaussianBlur(r_))).astype(float) / 255
    c = np.where(a > .02, c, np.where(full(a, 6) > .01, full(c * a, 6) / np.maximum(full(a, 6), .01), .62).clip(0, 1)); return np.dstack([c, c, c, a])
def main(suit, marks, out, png, style="short"):
    d = np.load(suit); P, Nn, U, F = d["P"].astype(float), unit(d["N"].astype(float)), d["U"].astype(float), d["F"]; M = np.asarray(Image.open(marks)).astype(float) / 255; H, W = M.shape[:2]
    F = F[(P[F][:, :, 1].min(1) > 1.45) & (np.ptp(U[F][:, :, 0], axis=1) < .3)]; near = np.unique(F); Q, QN = P[near], Nn[near]; head = np.array((0, 1.60, .02))
    tri = P[F]; big = np.linalg.norm(np.cross(tri[:, 1] - tri[:, 0], tri[:, 2] - tri[:, 0]), axis=1) / 2
    def mark(uv, c): return M[np.clip((uv[:, 1] % 1 * H).astype(int), 0, H - 1), np.clip((uv[:, 0] % 1 * W).astype(int), 0, W - 1), c]
    def roots(c, many, apart, keep=lambda p, n: 1.):
        """So many places, spread evenly, more of them where the mark is stronger."""
        share = big if c else big * (np.maximum(mark(U[F].mean(1), 0), mark(U[F].reshape(-1, 2), 0).reshape(-1, 3).max(1)) > .02) + 1e-15   # brows are small: all throws go there
        k = rng.choice(len(F), 40000, p=share / share.sum()); a = rng.random((40000, 2)); a = np.where(a.sum(1, keepdims=True) > 1, 1 - a, a); b = np.c_[1 - a.sum(1), a]; at = lambda X: (X[F[k]] * b[..., None]).sum(1)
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
    strips, hung = [], []; k = joints.Kit(pathlib.Path(__file__).resolve().parents[3] / "assets/things/people/kit.folk"); g = k.info["groups"]["ears"]; ear = np.isin(d["of"][near, d["by"][near].argmax(1)], np.frombuffer(k.blob, "<u2", g["many"], g["at"])) & (np.abs(Q[:, 0]) > .0765) & (Q[:, 1] < 1.617) & (Q[:, 2] > .006)   # the makers' "ears" reach far up the skull: only what sticks out
    soft = np.asarray(Image.open(marks).split()[1].filter(ImageFilter.GaussianBlur(W * .012))).astype(float) / 255; cu = [P[F].mean(1), U[F].mean(1)]
    tree = {}   # cells of 8 mm: only what is near is asked
    for i, c in enumerate(np.floor(cu[0] / .008).astype(int)): tree.setdefault(tuple(c), []).append(i)
    def near_edge(p):
        """How far inside the hair a place is: about a half right at its edge."""
        out = np.zeros(len(p))
        for i, x in enumerate(p):
            a, b, c = np.floor(x / .008).astype(int); near_ = [j for u in (-1, 0, 1) for v in (-1, 0, 1) for w in (-1, 0, 1) for j in tree.get((a + u, b + v, c + w), ())]
            if near_: uv = cu[1][near_[np.argmin(((cu[0][near_] - x) ** 2).sum(1))]]; out[i] = soft[int(np.clip(uv[1] % 1 * H, 0, H - 1)), int(np.clip(uv[0] % 1 * W, 0, W - 1))]
        return out
    def grow(p, n, way, long, wide, parts, height, row, dark, lies=1., few=None, early=1., only=None, hang=False):
        """Lay strips from their roots along way(x, n, t), at height(t) over the skin. early > 1: shorter steps at the root, or a long straight one cuts through the round of the skull."""
        m = len(p); x = p - n * .0008; line = [x]; ns = [n]; clear = np.ones(m, bool); on = near[surface(p)[2]]; roll = rng.normal(0, .30, m)
        for s in range(1, parts + 1):
            t = (s / parts) ** early; step = t - ((s - 1) / parts) ** early; w = way(x, n, t); into = (w * n).sum(1, keepdims=True); w = unit(w - n * (np.minimum(into, 0) if hang else into)); y = x + w * (long * step)[:, None]; n2, over, at = surface(y); clear &= ~ear[at]; want = height(t); push = want - over; y = y + n2 * ((np.maximum(push, 0) if hang else push) * lies)[:, None]; line.append(y); x, n = y, n2; ns.append(n2)
        L = np.stack(line, 1); O = np.stack(ns, 1); G = unit(np.gradient(L, axis=1)); S = unit(np.cross(G, O)); S = S * np.cos(roll)[:, None, None] + unit(np.cross(S, G)) * np.sin(roll)[:, None, None]; tt = np.linspace(0, 1, parts + 1) ** early; taper = (.75 + .25 * smooth(0, .3, tt)) * (1 - .35 * tt ** 2)
        cell = rng.integers(0, 8 if row == 0 else 5, m)
        if few is not None: cell = np.where(few, rng.integers(5, 7, m), cell)
        if only is not None: cell = np.full(m, only)
        flip = rng.random(m) < .5; V = np.stack([L - S * (wide[:, None] * taper / 2)[..., None], L + S * (wide[:, None] * taper / 2)[..., None]], 2); u = np.stack([cell + np.where(flip, .98, .02), cell + np.where(flip, .02, .98)], 1) / 8
        uv = np.zeros((m, parts + 1, 2, 2)); uv[..., 0] = u[:, None]; uv[..., 1] = ((row + .008 + .984 * tt) / 2)[None, :, None]; nn = unit(O + .35 * unit(L - head))[:, :, None].repeat(2, 2); c = np.broadcast_to((dark[:, None] * (.70 + .30 * smooth(0, .6, tt)))[:, :, None], V.shape[:3])
        base = np.arange(m * (parts + 1) * 2).reshape(m, parts + 1, 2); q = np.stack([base[:, :-1, 0], base[:, :-1, 1], base[:, 1:, 1], base[:, 1:, 0]], -1)[clear].reshape(-1, 4); hung.append(np.repeat(on, (parts + 1) * 2)); strips.append((V.reshape(-1, 3), nn.reshape(-1, 3), uv.reshape(-1, 2), c.reshape(-1), np.concatenate([q[:, [0, 1, 2]], q[:, [0, 2, 3]]])))
        return int(clear.sum())
    count = {}
    lipped = lambda p, n: ((np.abs(p[:, 0]) < .030) & (p[:, 1] > 1.545) & (p[:, 2] < -.07)) * 1.   # the upper lip
    if style == "full":
        lipped = lambda p, n: ((np.abs(p[:, 0]) < .032) & (p[:, 1] > 1.534) & (p[:, 2] < -.068)) * 1.
        # a full beard, after reference/beard/03.jpg but a few centimeters longer: long fine locks that lie on the cheek, leave the skin at the edge of the jaw and hang
        def shape(p): lip = (np.abs(p[:, 0]) < .032) & (p[:, 1] > 1.534) & (p[:, 2] < -.068); return lip, smooth(.040, .012, np.abs(p[:, 0])) * smooth(1.535, 1.515, p[:, 1]), smooth(1.528, 1.565, p[:, 1]) * smooth(.030, .045, np.abs(p[:, 0]))
        def fall(p, chin, wild): s_ = np.sign(p[:, 0]); mess = unit(rng.normal(0, 1, (len(p), 3))) * wild; clump = np.sin(p[:, 0] * 210 + 2 * np.sin(p[:, 2] * 90)) * .12; return lambda x, nn, t: np.c_[-s_ * .16 * t + clump, -np.ones(len(p)), -.10 - .30 * chin * (1 - 1.5 * t)] + mess * (.5 + .7 * t)
        many = 0
        for number, gap, wide, row, wild, few in ((1500, .0021, (.0050, .0082), 0, .20, None), (420, .0030, (.0060, .0090), 1, .42, 1)):
            p, n, q = roots(2, number, gap, lambda p, n: 1. - lipped(p, n)); lip, chin, cheek = shape(p); m = len(p); below = smooth(-.35, -.75, n[:, 1]); long = (.013 + .013 * q + .034 * chin * (1 - .30 * below)) * (1 - .64 * cheek) * (1 - .05 * below) * rng.uniform(.70, 1.25, m) * (1.15 if few else 1.); stand = (.0025 + .0045 * q + .0035 * chin * (1 - below)) * rng.uniform(.5, 1.5, m) * (1 - .6 * cheek)
            many += grow(p, n, fall(p, chin, wild), long, rng.uniform(*wide, m) * (1 - .55 * cheek), 3, lambda t: stand * np.sin(min(t * 1.6, 1.) * np.pi / 2), row, rng.uniform(.62, 1.06, m), few=None if few is None else np.ones(m, bool), hang=True) * 6
        # the mustache: from under the nose to both sides and over the lip's edge
        p, n, q = roots(2, 330, .0013, lipped); m = len(p); mess = unit(rng.normal(0, 1, (m, 3))) * .16; thick = rng.uniform(.0028, .0058, m)
        def aside(x, nn, t): s_ = np.sign(p[:, 0]); return np.c_[s_ * (.22 + 26 * np.abs(p[:, 0])).clip(0, 1.05), -(.62 + .5 * t) * np.ones(m), .10 * np.ones(m)] + mess
        count["mustache"] = grow(p, n, aside, rng.uniform(.013, .021, m), rng.uniform(.0040, .0062, m), 3, lambda t: thick * np.sin(min(t * 1.5, 1.) * np.pi / 2), 0, rng.uniform(.80, 1.04, m), hang=True) * 6; count["beard"] = many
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
        over = np.c_[np.sign(p[:, 0]) * .079, 1.630 + .010 * rng.random(m), np.full(m, .024)]; first = (p[:, 1] < 1.648) & (p[:, 2] < .012) & (np.abs(p[:, 0]) > .045); back_ = lambda a: np.linalg.norm(a - head, axis=1) * np.arccos(np.clip((unit(a - head) * unit(knot - head)).sum(1), -1, 1))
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
        V = np.stack([L - S * (wide / 2)[..., None], L + S * (wide / 2)[..., None]], 2); u = np.stack([cell + np.where(flip, .98, .02), cell + np.where(flip, .02, .98)], 1) / 8; uv = np.zeros((m, parts + 1, 2, 2)); uv[..., 0] = u[:, None]; uv[..., 1] = ((.008 + .984 * tt) / 2)[None, :, None]
        c = np.broadcast_to((rng.uniform(.80, 1.08, m)[:, None] * (.72 + .28 * f[:, None]) * (.80 + .20 * smooth(0, .2, T_)))[..., None], V.shape[:3]); base = np.arange(m * (parts + 1) * 2).reshape(m, parts + 1, 2); q4 = np.stack([base[:, :-1, 0], base[:, :-1, 1], base[:, 1:, 1], base[:, 1:, 0]], -1).reshape(-1, 4)
        hung.append(np.full(m * (parts + 1) * 2, near[surface(knot[None])[2]][0])); strips.append((V.reshape(-1, 3), O[:, :, None].repeat(2, 2).reshape(-1, 3), uv.reshape(-1, 2), c.reshape(-1), np.concatenate([q4[:, [0, 1, 2]], q4[:, [0, 2, 3]]]))); count["tail"] = m * parts * 2
        A, O = np.meshgrid(np.arange(17) / 16 * 2 * np.pi, np.arange(7) / 6 * 2 * np.pi, indexing="ij"); ring = np.stack([np.cos(A) * (.0095 + .0040 * np.cos(O)), np.sin(A) * (.0095 + .0040 * np.cos(O)), .0060 * np.sin(O) + .006], -1) + knot; nn = np.stack([np.cos(A) * np.cos(O), np.sin(A) * np.cos(O), np.sin(O)], -1)
        i = np.arange(17 * 7).reshape(17, 7); q4 = np.stack([i[:-1, :-1], i[1:, :-1], i[1:, 1:], i[:-1, 1:]], -1).reshape(-1, 4); hung.append(np.full(17 * 7, near[surface(knot[None])[2]][0])); strips.append((ring.reshape(-1, 3), nn.reshape(-1, 3), np.stack([.0625 + .012 * np.cos(O), .06 + .03 * np.sin(A)], -1).reshape(-1, 2), np.full(17 * 7, .62), np.concatenate([q4[:, [0, 1, 2]], q4[:, [0, 2, 3]]])))   # the knot is wound with her own hair
    else:
        # the head: back from the forehead, down at the sides and behind
        p, n, q = roots(1, *((1330, .0044) if style == "full" else (600, .0074))); hem = smooth(.95, .55, q) * smooth(1.63, 1.66, p[:, 1]); m = len(p); mess = unit(rng.normal(0, 1, (m, 3))) * .20; lock = np.sin(p[:, 0] * 160 + 3 * np.sin(p[:, 1] * 60)) * .22
        def back(x, nn, t): side = smooth(.35, .85, np.abs(nn[:, 0])); hind = smooth(.0, .5, nn[:, 2]); return np.c_[np.sign(x[:, 0]) * .12 + lock * smooth(1.69, 1.63, x[:, 1]), .10 - .55 * side - 1.0 * hind, 1. - .55 * side - .4 * hind] + mess
        front = smooth(.0, -.06, p[:, 2]) * smooth(1.63, 1.67, p[:, 1]); low = smooth(1.60, 1.55, p[:, 1]); long = (.048 + .022 * front - .024 * low) * rng.uniform(.8, 1.2, m) * (1 - .35 * hem); high = (.0045 + .0065 * front + .002 * rng.random(m)) * (1 - .5 * low) * rng.uniform(.5, 1.4, m)
        count["head"] = grow(p, n, back, long, rng.uniform(.0120, .0185, m) * (1 - .35 * hem) * (.38 if style == "full" else 1.), 3 if style == "full" else 4, lambda t: high * np.sin(min(t * 1.25, 1.) * np.pi * .62) + .0012, 0, rng.uniform(.66 if style == "full" else .80, 1.04 if style == "full" else 1.02, m)) * 8
    if style == "full":
        # at the crown the locks part to the sides and the back: short flat ones lie across the gap
        crown = lambda p, n: smooth(1.655, 1.675, p[:, 1]) * smooth(.015, .035, p[:, 2]) * smooth(.085, .06, np.abs(p[:, 0]))
        p, n, q = roots(1, 260, .0036, crown); m = len(p); mess = unit(rng.normal(0, 1, (m, 3))) * .22; flat = rng.uniform(.0014, .0034, m)
        count["crown"] = grow(p, n, lambda x, nn, t: np.c_[x[:, 0] * 4, -.8 * np.ones(m), .8 * np.ones(m)] + mess, rng.uniform(.026, .038, m), rng.uniform(.0050, .0078, m), 3, lambda t: flat * np.sin(min(t * 1.3, 1.) * np.pi * .6) + .0008, 0, rng.uniform(.66, 1.0, m)) * 6
    if style == "curls":
        # along the forehead and the temples tiny ones, denser than the cap and flat on the skin, fewer the further out
        def out_(p, n):
            w = smooth(1.575, 1.60, p[:, 1]) * (p[:, 2] < .03); e = np.zeros(len(p)); i = np.where(w > 0)[0]; e[i] = near_edge(p[i]); return w * smooth(.06, .60, e) * smooth(.98, .70, e)
        p, n, q = roots(1, 700, .0014, out_); m = len(p); inside = smooth(.25, .75, near_edge(p)); mess = unit(rng.normal(0, 1, (m, 3)))
        count["hem"] = grow(p, n, lambda x, nn, t: np.c_[np.sign(x[:, 0]) * .1, np.full(m, .15), np.full(m, .55)] + mess * (.9 if t < .7 else -.6), (.0035 + .0045 * inside) * rng.uniform(.8, 1.2, m), rng.uniform(.0030, .0042, m) * (1 + .5 * inside), 1, lambda t: (.0008 + .0022 * inside) * t, 0, rng.uniform(.78, 1.0, m)) * 2
    # and along the hairline short fine ones, a few at a time, that soften it
    temple = lambda p: (smooth(1.590, 1.600, p[:, 1]) * smooth(1.655, 1.640, p[:, 1]) * smooth(.012, .0, p[:, 2]) * (np.abs(p[:, 0]) > .045)) * .5 if style == "tied" else np.zeros(len(p))
    p, n, q = roots(1, dict(tied=620, curls=1).get(style, 330), .0030, lambda p, n: np.maximum(smooth(.90, .55, near_edge(p)) * smooth(1.60, 1.64, p[:, 1]) * (p[:, 2] < .03), temple(p))); m = len(p); mess = unit(rng.normal(0, 1, (m, 3))) * .35
    count["fine"] = grow(p, n, lambda x, nn, t: np.c_[np.sign(x[:, 0]) * .15, .10 - .5 * smooth(.35, .85, np.abs(nn[:, 0])), 1. - .5 * smooth(.35, .85, np.abs(nn[:, 0]))] + mess, rng.uniform(.012, .024, m) * (1. if style != "tied" else rng.uniform(.6, 1.7, m)), rng.uniform(.006, .010, m), 2, lambda t: rng.uniform(.8, 1.2) * .0040 * t * np.ones(m), 1, rng.uniform(.85, 1.02, m), few=np.ones(m, bool)) * 4
    # brows: outward and a little up, then down at their ends
    p, n, q = roots(0, dict(short=190, full=330, curls=150).get(style, 260), .0019 if style not in ("tied", "full") else .0015 if style == "full" else .00135, lambda p, n: (p[:, 2] < -.05) * (.40 + .60 * smooth(.012, .028, np.abs(p[:, 0])))); m = len(p); mess = unit(rng.normal(0, 1, (m, 3))) * (.22 if style in ("short", "full") else .12); inner = smooth(.026, .013, np.abs(p[:, 0]))   # by the nose they stand up
    count["brows"] = grow(p, n, lambda x, nn, t: np.c_[np.sign(x[:, 0]) * (1 - .55 * inner), .40 + .7 * inner - 16 * (np.abs(x[:, 0]) - .018).clip(0), np.zeros(len(x))] + mess, rng.uniform(.0065, .0100, m) * (1.60 if style == "full" else 1.25 if style == "short" else 1.), rng.uniform(.0036, .0050, m) * (.80 if style == "full" else 1. if style != "tied" else .34 + .16 * smooth(.2, .8, q)), 2, lambda t: (.0008 if style not in ("short", "full") else .0034 if style == "full" else .0020) * t + .0002, 1, rng.uniform(.8, 1., m) * (1. if style != "tied" else .85), only=7) * 4
    V, NN, UV, C, T, at = [], [], [], [], [], 0
    for v, nn, uv, c, t in strips: V.append(v); NN.append(nn); UV.append(uv); C.append(c); T.append(t + at); at += len(v)
    # what throws the shadow: the skin under all of it, lifted to the middle of the hair, in few large triangles
    G = P[F].mean(1); g = mark(U[F].mean(1), 1), mark(U[F].mean(1), 2); keep = (np.maximum(*g) > .3) & ((unit(np.cross(tri[:, 1] - tri[:, 0], tri[:, 2] - tri[:, 0])) * unit(G - head)).sum(1) > .1); T0 = F[keep]; up = np.zeros(len(P)); np.maximum.at(up, T0.ravel(), np.repeat(np.where(g[0] > g[1], .0065, .0040)[keep], 3)); X = P + Nn * up[:, None]
    for size in np.arange(.006, .02, .0005):
        ids, inv = np.unique(np.floor(X[T0.ravel()] / size).astype(int), axis=0, return_inverse=True); inv = inv.ravel(); t = inv.reshape(-1, 3); t = t[(t[:, 0] != t[:, 1]) & (t[:, 1] != t[:, 2]) & (t[:, 0] != t[:, 2])]; t = t[np.unique(np.sort(t, 1), axis=0, return_index=True)[1]]
        if len(t) <= 1500: break
    many = np.bincount(inv); Y = np.stack([np.bincount(inv, X[T0.ravel()][:, i]) / many for i in range(3)], 1); print("shadow", len(t))
    print(count, "triangles", sum(map(len, T))); V, NN, UV, C, T, on = map(np.concatenate, (V, NN, UV, C, T, hung)); use, T = np.unique(T, return_inverse=True); T = T.reshape(-1, 3); shade = near[surface(Y)[2]]
    # on, shadow_on: the point of the one skin each hangs on, whose weights (body and face) it takes: a whole strip those of its root
    np.savez(out, P=V[use], N=NN[use], U=UV[use], C=C[use], F=T, on=on[use], shadow_P=Y, shadow_F=t, shadow_on=shade); a = picture(style == "curls"); Image.fromarray((a * 255 + .5).astype("u1"), "RGBA").save(png)
if __name__ == "__main__": main(*sys.argv[1:6])
