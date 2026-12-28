"""Sea holly, grown from numbers as trees.py does it: grow(seed) gives {"Leaf_Holly": 4 levels}, y up, metres, each level
(at, up, colour with sway, uv, faces). Low blue-green cushions on the sand: stiff cupped leaves with pale veins and thorns,
green heads sitting in stars of thorny leaves. After reference/sea-holly."""
import numpy as np

DEEP, BLUE, FRESH = np.array((.060, .115, .092)), np.array((.165, .265, .225)), np.array((.200, .300, .190))
VEIN, THORN, HEAD, STEM, RED, OLD = np.array((.40, .52, .45)), np.array((.55, .62, .52)), np.array((.24, .34, .055)), np.array((.20, .27, .17)), np.array((.23, .10, .085)), np.array((.30, .19, .07))
KINDS = [dict(tall=.44, wide=.48, stems=34), dict(tall=.34, wide=.62, stems=38), dict(tall=.52, wide=.36, stems=24), dict(tall=.24, wide=.27, stems=13)]


def unit(v): return v / np.maximum(np.linalg.norm(v, axis=-1, keepdims=True), 1e-9)


class Shape:
    def __init__(self): self.all, self.n = [], 0
    def add(self, at, up, color, faces):
        at = np.asarray(at, float).reshape(-1, 3); color = np.asarray(color, float).reshape(-1, 4)
        self.all.append((at, np.asarray(up, float).reshape(-1, 3), color, np.zeros((len(at), 2)), np.asarray(faces, int).reshape(-1, 3) + self.n)); self.n += len(at)
    def parts(self): return tuple(np.vstack(x) for x in zip(*self.all))


def tube(shape, line, radii, sides, tone, sway):
    way = unit(np.gradient(line, axis=0)); a = unit(np.cross(way, [.31, .2, .93])); b = np.cross(way, a); t = np.linspace(0, 2 * np.pi, sides, endpoint=False)
    out = np.cos(t)[None, :, None] * a[:, None] + np.sin(t)[None, :, None] * b[:, None]; at = line[:, None] + out * radii[:, None, None]
    c = np.concatenate([np.broadcast_to(tone, at.shape), np.broadcast_to(sway[:, None, None], at.shape[:2] + (1,))], 2)
    f = [q for i in range(len(line) - 1) for j in range(sides) for q in ((i * sides + j, i * sides + (j + 1) % sides, (i + 1) * sides + j), (i * sides + (j + 1) % sides, (i + 1) * sides + (j + 1) % sides, (i + 1) * sides + j))]
    shape.add(at, out, c, f)


def leaf(S, r, level, foot, way, face, long, tone, sway, lobes=7, slim=1.0):
    """One leaf: a fan about its middle, thorn, notch, thorn, notch; the veins run from the middle to the thorns."""
    way = unit(way); side = unit(np.cross(way, face)); face = np.cross(side, way); lobes = (lobes, max(3, lobes - 2), 3, 1)[level]
    if level == 3:
        at = np.array([foot, foot + way * long * .55 + side * long * .5 * slim, foot + way * long, foot + way * long * .55 - side * long * .5 * slim])
        c = np.tile(tone, (4, 1)); S.add(at, np.tile(unit(face + (0, .4, 0)), (4, 1)), np.c_[c, np.full(4, sway)], [(0, 1, 2), (0, 2, 3)]); return
    n = lobes * 2 - 1; a = np.linspace(-2.25, 2.25, n); thorn = np.arange(n) % 2 == 0; mid = .44 * long
    far = np.where(thorn, r.uniform(.50, .62, n) * (1 - .13 * np.abs(a) / 2.25), r.uniform(.33, .39, n)) * long; far[n // 2 if thorn[n // 2] else n // 2 - 1] *= 1.10
    def lay(q, lift): x, y = np.cos(a) * q + mid, np.sin(a) * q * slim; return foot + way * x[:, None] + side * y[:, None] + face * (lift + .55 * np.abs(y) ** 1.6 / long ** .6 - .22 * np.maximum(x - long * .5, 0) ** 2 / long)[:, None]
    rim = lay(far, np.where(thorn, r.uniform(.03, .13, n), r.uniform(-.05, 0, n)) * long); core = (foot + way * mid)[None]; base = foot[None]
    col = lambda t: np.c_[t, np.full(len(t), sway)]
    rc = np.where(thorn[:, None], THORN, tone * 1.25 + VEIN * .12)
    if level == 0:    # an inner ring, so that veins are pale lines and the blade between them is dark
        ring = lay(far * np.where(thorn, .60, .66), np.where(thorn, -.012, .022) * long); gc = np.where(thorn[:, None], tone * .55 + VEIN * .42, tone * .86)
        at = np.vstack([base, core, ring, rim]); c = np.vstack([tone * .8 + VEIN * .2, tone * .5 + VEIN * .5, gc, rc]); i = np.arange(n - 1)
        F = [(0, 2, 1), (0, n + 1, 1)[::-1], (0, n + 2, 2), (0, n + 1, 2 * n + 1)] + [f for k in i for f in ((1, 2 + k, 3 + k), (2 + k, 2 + n + k, 3 + k), (3 + k, 2 + n + k, 3 + n + k))]
        up = np.vstack([face, face, unit(face + (ring - core) / long * -.5), unit(face + (rim - core) / long * -.8)])
    else:
        at = np.vstack([base, core, rim]); c = np.vstack([tone, tone * .75 + VEIN * .25, rc * .6 + tone * .4]); F = [(0, 2, 1), (0, 1, n + 1)] + [(1, 2 + k, 3 + k) for k in range(n - 1)]; up = np.vstack([face, face, unit(face + (rim - core) / long * -.6)])
    F = np.array(F); q = np.cross(at[F[:, 1]] - at[F[:, 0]], at[F[:, 2]] - at[F[:, 0]]) @ face < 0; F[q] = F[q][:, ::-1]    # every face looks the way its leaf does
    S.add(at, unit(up + np.array((0, .18, 0))), col(c), F)


def head(S, r, level, at, way, size, sway):
    """The flower: a green burr."""
    a = unit(np.cross(way, [.3, .2, .9])); b = np.cross(way, a); m = (34, 10, 4, 0)[level]
    if not m: return
    h = (np.arange(m) + .5) / m; g = np.arange(m) * 2.4 + r.random() * 6; w = np.sqrt(np.maximum(1 - (h * 1.0) ** 2, .02)); out = unit((np.cos(g) * w)[:, None] * a + (np.sin(g) * w)[:, None] * b + way * (h * 1.15)[:, None])
    q = at + way * size * .35 + out * size * .55; s = unit(np.cross(out, way) + 1e-6) * size * (.20, .36, .62, 0)[level]; k = np.cross(s, out); tip = at + way * size * .35 + out * size * r.uniform(1.0, 1.35, m)[:, None]
    v = np.stack([q - s - k * .5, q + s - k * .5, q + k, tip], 1); c = np.ones((m, 4, 4)) * sway; c[:, :3, :3] = HEAD * .62; c[:, 3, :3] = HEAD * r.uniform(1.0, 1.5, (m, 1))
    S.add(v, np.repeat(unit(out + (0, .2, 0)), 4, 0), c, (np.arange(m)[:, None, None] * 4 + np.array([(0, 1, 3), (1, 2, 3), (2, 0, 3)])).reshape(-1, 3))


def grow(seed):
    out = []
    for level in range(4):
        r = np.random.default_rng(400 + seed); k = KINDS[seed]; S = Shape(); H, W = k["tall"], k["wide"]; stems = k["stems"]
        for n in range(stems):
            q = np.random.default_rng((seed, n)); a = n * 2.4 + q.normal(0, .3); d = ((n + .5) / stems) ** .55; lump = .82 + .3 * np.sin(a * 2 + seed) * d
            spread = np.array([np.cos(a), 0, np.sin(a) * .85]); foot = spread * W * d * .42 * lump - (0, .02, 0); end = spread * W * d * lump + (0, H * (1 - .62 * d ** 2.2) * q.uniform(.82, 1.12), 0)
            t = np.linspace(0, 1, 6)[:, None]; line = foot * (1 - t) + end * t + spread * (-.10 * W * d) * np.sin(t * np.pi) + np.sin(t * np.pi) * q.normal(0, .012, 3); sw = lambda y: float(.035 * np.clip(y / H, 0, 1.2) ** 1.5)
            if level < 2 or (level == 2 and n % 2 == 0): tube(S, line if level == 0 else line[[0, 2, 5]], np.linspace(.0052, .0034, 6)[: 6 if level == 0 else 3], (5, 3, 3)[level], STEM * q.uniform(.75, 1.1), np.array([sw(p[1]) for p in (line if level == 0 else line[[0, 2, 5]])]))
            top = unit(line[-1] - line[-3]); age = np.clip(end[1] / H, 0, 1)
            def whorl(at, up, many, long, tone, rise, lobes, slim, turn, lv):
                x = unit(np.cross(up, [.31, .1, .9])); y = np.cross(up, x)
                for i in range(many):
                    g = turn + i * 6.283 / many + q.normal(0, .16); o = np.cos(g) * x + np.sin(g) * y; w = unit(o + up * (rise + q.normal(0, .12))); L = long * q.uniform(.8, 1.18); old = lv == "low" and q.random() < .10
                    leaf(S, q, level, at + o * .003, w, unit(up - o * rise), L, (OLD if old else tone) * q.uniform(.82, 1.15), sw(at[1]), lobes, slim)
            low = DEEP + (BLUE - DEEP) * (.25 + .45 * age)
            few = level == 3
            for j, (s, many, long) in enumerate(((.36, 3, .100), (.60, 3, .098), (.80, 3, .086))):
                if few and j != 2 and n % 2: continue
                p = np.array([np.interp(s, t[:, 0], line[:, i]) for i in range(3)]); p[1] = max(p[1], .025); whorl(p, unit(top + (0, .5, 0)), 2 if few else many, long * (1.35 if few else 1), low + (BLUE - low) * (.2 + .5 * s), .30, 7, 1.12, q.random() * 6, "low")
            crown = [(line[-1], top, 1.0)]    # the chief head, and on most stems two or three on red stalks below it
            for i in range(q.integers(1, 4)):
                g = q.random() * 6.28; o = unit(np.cross(top, [np.cos(g), .2, np.sin(g)])); e = line[-2] + o * q.uniform(.045, .085) + top * q.uniform(.05, .10); crown.append((e, unit(e - line[-2] + top * .06), q.uniform(.6, .85)))
                if level < 2: tube(S, np.array([line[-2], (line[-2] + e) / 2 + o * .008, e]), np.array([.0028, .0024, .0022]), 4 if level == 0 else 3, RED + (STEM - RED) * q.random() * .6, np.full(3, sw(e[1])))
            for p, up, z in crown[: (9, 9, 2, 1)[level]]:
                if few: p = p * (.90, .86, .90)    # no stem is drawn here to hold it up
                whorl(p, up, (6, 5, 4, 3)[level], .062 * z * (1, 1.05, 1.2, 1.8)[level], BLUE + (FRESH - BLUE) * q.random(), .55, 5, .74, q.random() * 6, "top"); head(S, q, level, p, up, .0135 * z * (1, 1.05, 1.3, 1)[level], sw(p[1]))
        at, up, c, uv, F = S.parts(); q = (np.cross(at[F[:, 1]] - at[F[:, 0]], at[F[:, 2]] - at[F[:, 0]]) * up[F].mean(1)).sum(1) < 0; F[q] = F[q][:, ::-1]; out.append((at, up, c, uv, F))    # every face looks the way it is lit
    # From afar a leaf is one tone; it must be as light as the leaves, thorns and heads it stands for, or the drift darkens as one walks away.
    def seen(p): at, _, c, _, F = p; a = np.linalg.norm(np.cross(at[F[:, 1]] - at[F[:, 0]], at[F[:, 2]] - at[F[:, 0]]), axis=1) * np.clip(at[F].mean(1)[:, 1] / k["tall"] - .25, 0, 1); return (c[F].mean(1)[:, :3] * a[:, None]).sum(0) / a.sum()
    want = seen(out[2]) * .5 + seen(out[1]) * .5; out[3][2][:, :3] *= want / seen(out[3])
    # In the game's own light the first ones shone on the sand like pale blue paper. A leaf of it is grey-green and gives back about a seventh.
    for p in out: p[2][:, :3] *= (.40, .42, .33)
    return {"Leaf_Holly": out}
