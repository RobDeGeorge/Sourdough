"""Trees from a recipe in tree_kinds/. No Blender: numpy only. y is up, metres.

    parts = grow(recipe, seed)      {material: [near, nearer the middle, far, furthest]}, each (at, up, color, uv, faces)

One formula says how thick the trunk is at every height and on every side, and one list says
where every branch and every spray of leaves is. The far shapes take fewer points of the same,
so a tree does not become another tree as you walk up to it.

Bark's colours are no colours but what painted.wesl needs: how stout, how charred, which bark
(1 birch, REDWOOD), how far it sways. UVs are metres round the limb and along it."""

import json
from pathlib import Path

import numpy as np

KINDS = Path(__file__).resolve().parent / "tree_kinds"
REDWOOD = 0.30  # in blue: which bark


def unit(v):
    return v / np.maximum(np.linalg.norm(v, axis=-1, keepdims=True), 1e-9)


def ramp(a, b, x):
    k = np.clip((x - a) / (b - a), 0, 1)
    return k * k * (3 - 2 * k)


class Shape:
    def __init__(self):
        self.all, self.n = [], 0

    def add(self, at, up, color, uv, faces):
        self.all.append((np.asarray(at, float), np.asarray(up, float), np.asarray(color, float), np.asarray(uv, float), np.asarray(faces, int) + self.n))
        self.n += len(at)

    def parts(self):
        return tuple(np.vstack(x) for x in zip(*self.all))


def normals(at, faces):
    up = np.zeros_like(at)
    n = np.cross(at[faces[:, 1]] - at[faces[:, 0]], at[faces[:, 2]] - at[faces[:, 0]])
    for c in range(3):
        np.add.at(up, faces[:, c], n)
    return unit(up)


def grid(rows, cols):
    a = (np.arange(rows - 1)[:, None] * cols + np.arange(cols - 1)).ravel()
    return np.vstack([np.stack([a, a + cols, a + 1], 1), np.stack([a + 1, a + cols, a + cols + 1], 1)])


def around(t, opening):
    """Once round, from one edge of the way in to the other. Only what is near it makes way:
    were all of it to shift, the folds of the bark would jump from row to row."""
    a = 2 * np.pi * t[None]
    near = lambda x: np.clip(1 - x / 1.3, 0, 1) ** 1.5
    return a + opening[:, None] * (near(a) - near(2 * np.pi - a))


class Trunk:
    def __init__(self, r, rng, tall, stout, foot=(0.0, 0.0), lean=(0.0, 0.0), hollow=None, broken=False):
        self.r, self.tall, self.stout, self.foot, self.lean, self.hollow, self.broken = r, tall, stout, np.array(foot), np.array(lean), hollow, broken
        self.many = [int(k) for k in rng.integers(4, 9, 3)] + [int(k) for k in rng.integers(11, 17, 2)]
        self.turn = rng.uniform(0, 6.283, 12)
        self.kink = rng.normal(0, 1, (4, 2))
        self.burls = [(rng.uniform(0, 6.283), rng.uniform(4.5, tall * 0.42), rng.uniform(0.3, 0.75), rng.uniform(0.35, 1.0)) for _ in range(r["burls"])]

    def middle(self, h):
        h = np.asarray(h, float)
        t = np.clip(h / self.tall, 0, 1)[..., None]
        sway = sum(self.kink[k] * np.sin(t * np.pi * (k + 1)) / (k + 1) ** 1.5 for k in range(4)) * self.r["crooked"]
        xz = self.foot + self.lean * t * self.tall + sway
        return np.stack([xz[..., 0], h, xz[..., 1]], -1)

    def bare(self, h):
        """How thick without foot and flutes."""
        t = np.clip(h / self.tall, 0, 1)
        end = 0.30 if self.broken else 0.02
        return self.stout * ((1 - t) ** self.r["taper"] * (1 - end) + end)

    def thick(self, a, h):
        """On side a at height h: the foot spreads, and the wood stands in flutes that run up from its roots."""
        low = np.maximum(h, 0)
        wide = self.bare(h) + self.stout * self.r["foot"] * (0.75 * np.exp(-low / 0.9) + 0.42 * np.exp(-low / 4.5)) * np.where(h < 0, 1 - h * 0.35, 1)
        twist = a + 0.05 * np.sin(h * 0.5 + self.turn[5]) + h * self.r["twist"]
        ridge = sum((1 - np.abs(np.sin(twist * n / 2 + self.turn[k])) ** 0.8 * 1.5) * w for k, (n, w) in enumerate(zip(self.many, (0.42, 0.34, 0.24, 0.20, 0.16))))
        deep = self.r["flutes"] * (0.42 * np.exp(-low / 2.2) + 0.24 * np.exp(-low / 11.0) + 0.055)
        out = wide * (1 + ridge * deep)
        for side, high, big, far in self.burls:
            d = (np.angle(np.exp(1j * (a - side))) * self.stout / big) ** 2 + ((h - high) / big) ** 2
            out = out + np.exp(-d * 1.6) * big * 0.55 * far
        return out

    def rows(self, many, top):
        """Close together at the foot, where it is widest and nearest."""
        if many < 10:
            return np.array([-1.3, 0.3, 1.6, 4.0, 9.0, 0.4 * top, 0.6 * top, 0.8 * top, top] if many > 5 else [-1.3, 0.8, 4.0, 0.45 * top, top])
        t = np.linspace(0, 1, many)
        return -1.3 + (top + 1.3) * (0.30 * t + 0.70 * t**2.2)

    def skin(self, wood, sides, many, sink=0.0):
        top = self.tall * (0.985 if self.broken else 1.0)
        h = self.rows(many, top)
        opening = np.zeros(many)
        if self.hollow and sides > 12:
            inside = np.linspace(0, self.hollow["high"], max(6, many // 5))
            h = np.unique(np.concatenate([h[h < -0.05], inside, h[h > self.hollow["high"] + 0.12]]))
            opening = self._mouth(h)
            many = len(h)
        side = self.hollow["side"] if self.hollow else 0.0
        t = np.linspace(0, 1, sides + 1)
        a = side + around(t, opening)
        high = np.repeat(h[:, None], sides + 1, 1)
        r = self.thick(a, high)
        if self.broken:  # splinters
            high = high + (h[:, None] / top > 0.97) * np.sin(a * 5 + self.turn[6]) * 0.7
        mid = self.middle(high)
        at = mid + np.stack([np.cos(a) * r, 0 * r, np.sin(a) * r], -1)
        at = at.reshape(-1, 3)
        faces = grid(many, sides + 1)
        up = normals(at, faces).reshape(many, sides + 1, 3)
        shut = opening < 1e-4  # the seam where it closes
        up[shut, 0] = up[shut, -1] = unit(up[shut, 0] + up[shut, -1])
        char = np.zeros_like(r)
        if self.hollow:
            away = np.abs(np.angle(np.exp(1j * (a - side))))
            char = np.clip(1.25 - (away - opening[:, None]) * 2.4, 0, 1) * (1 - ramp(self.hollow["high"] * 0.9, self.hollow["high"] * 2.4, high)) * ramp(-1.2, 0.2, high)
        color = np.stack([np.minimum(1, r / 0.5), char, np.full_like(r, REDWOOD), self.sway(high)], -1).reshape(-1, 4)
        uv = np.stack([a * self.stout * 1.25, high], -1).reshape(-1, 2)
        wood.add(at, up.reshape(-1, 3), color, uv, faces)
        if self.hollow and sides > 12:
            self._room(wood, h, a, r, opening, sides)
        if self.broken:
            n = sides + 1
            rim = at[-n:]
            wood.add(np.vstack([rim, rim.mean(0) - [0, 1.0, 0]]), np.tile([0, 1.0, 0], (n + 1, 1)), np.tile([1.0, 0.55, REDWOOD, 0.1], (n + 1, 1)), np.zeros((n + 1, 2)), [(k, n, k + 1) for k in range(n - 1)])

    def _mouth(self, h):
        """Half the width of the way in, as an angle: a tall uneven arch that narrows to a scar."""
        t = np.clip(h / self.hollow["high"], 0, 1)
        return np.where(h < self.hollow["high"], self.hollow["wide"] * np.sqrt(np.clip(1 - t**1.7, 0, 1)) * (1 + 0.10 * np.sin(h * 3.1)), 0.0)

    def _room(self, wood, h, a, r, opening, sides):
        """What the fire left inside: walls all round, and a vault above."""
        high = self.hollow["high"] * 1.35
        rows = np.concatenate([h[h <= self.hollow["high"]], np.linspace(self.hollow["high"], high, 7)[1:]])
        w = self._mouth(rows)
        side = self.hollow["side"]
        t = np.linspace(0, 1, sides + 1)
        a = side + around(t, w)
        hh = np.repeat(rows[:, None], sides + 1, 1)
        outer = self.thick(a, hh)
        vault = np.sqrt(np.clip(1 - (np.clip(rows / high, 0, 1)) ** 3.0, 0.0004, 1))[:, None]
        inner = np.minimum(outer - self.hollow["wall"], self.stout * 0.93 * (1 + 0.05 * np.sin(a * 7 + hh * 1.3) + 0.03 * np.sin(a * 17 - hh * 2.1))) * vault
        ring = lambda q: (self.middle(hh) + np.stack([np.cos(a) * q, 0 * q, np.sin(a) * q], -1))
        inn = ring(inner)
        faces = grid(len(rows), sides + 1)[:, ::-1]
        at = inn.reshape(-1, 3)
        color = np.tile([1.0, 1.0, REDWOOD, 0.0], (len(at), 1))
        uv = np.stack([a * self.stout, hh], -1).reshape(-1, 2)
        wood.add(at, normals(at, faces), color, uv, faces)
        # The edges of the way in, rounded a little by the years.
        low = rows <= self.hollow["high"]
        out = ring(outer)
        for col, turn in ((0, False), (-1, True)):
            a_, b_ = out[low, col], inn[low, col]
            mid = (a_ + b_) / 2 + (np.array([np.cos(side), 0, np.sin(side)]) * 0.05)
            n = low.sum()
            at = np.stack([a_, mid, b_], 1).reshape(-1, 3)
            f = grid(n, 3)
            f = f if turn else f[:, ::-1]
            wood.add(at, normals(at, f), np.tile([1.0, 0.9, REDWOOD, 0.0], (len(at), 1)), np.stack([np.tile([0, 0.25, 0.5], n), np.repeat(rows[low], 3)], 1), f)

    def sway(self, h):
        return np.clip(h / self.tall, 0, 1) ** 2.2 * self.r["sway"]


def limb(wood, line, radii, sides, sway):
    n = len(line)
    way = unit(np.gradient(line, axis=0))
    a = unit(np.cross(way[0], [0.31, 0.93, 0.2]))
    along = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(line, axis=0), axis=1))])
    turn = np.linspace(0, 2 * np.pi, sides + 1)
    at, up = [], []
    for i in range(n):
        a = unit(a - way[i] * (a @ way[i]))
        out = np.outer(np.cos(turn), a) + np.outer(np.sin(turn), np.cross(way[i], a))
        at.append(line[i] + out * radii[i])
        up.append(out)
    f = grid(n, sides + 1)
    at = np.vstack(at)
    if ((np.cross(at[f[0, 1]] - at[f[0, 0]], at[f[0, 2]] - at[f[0, 0]])) @ up[0][0]) < 0:
        f = f[:, ::-1]
    k = np.repeat(np.minimum(1, np.asarray(radii) / 0.5), sides + 1)
    wood.add(at, np.vstack(up), np.stack([k, 0 * k, 0 * k + REDWOOD, np.repeat(sway, sides + 1)], 1),
             np.stack([np.tile(turn * max(radii[0], 0.03), n), np.repeat(along, sides + 1)], 1), f)


def branches(r, rng, trunk):
    """Where each begins, its line, how thick. Short and level, hanging at the ends; longest low in the crown."""
    out = []
    c, tall = r["crown"], trunk.tall
    spin = rng.uniform(0, 6.283)
    for i in range(c["many"]):
        k = (i + rng.uniform(0, 0.8)) / c["many"]
        h = tall * (c["from"] + (0.985 - c["from"]) * k ** 0.92)
        spin += 2.4 + rng.normal(0, 0.5)
        shape = np.interp(k, (0, 0.18, 0.5, 0.85, 1), (0.55, 1.0, 0.86, 0.46, 0.14))
        long = c["wide"] * shape * rng.uniform(0.55, 1.25)
        if rng.random() < c["gaps"]:
            continue
        way = np.array([np.cos(spin), np.interp(k, (0, 0.6, 1), (-0.12, 0.10, 0.9)) + rng.normal(0, 0.12), np.sin(spin)])
        steps = 5
        at, line = trunk.middle(h) + unit(way * [1, 0, 1]) * trunk.bare(h) * 0.7, []
        line.append(at)
        way = unit(way)
        for s in range(steps):
            way = unit(way + rng.normal(0, 0.10, 3) + [0, c["droop"] * (1 if s < 3 else -0.9), 0])
            at = at + way * long / steps
            line.append(at)
        out.append((k, np.array(line), np.clip(trunk.bare(h) * 0.24, 0.02, 0.17) * (0.6 + 0.5 * shape), long))
    return out


def sprays(r, rng, trunk, arms):
    """Every flat spray of needles: where, which way, how long, how much sun."""
    root, way, long, shade = [], [], [], []
    c = r["crown"]
    for k, line, thick, reach in arms:
        many = max(5, int(c["sprays"] * reach))
        v = (0.16 + 0.84 * rng.random(many) ** 0.75) * (len(line) - 1.001)
        i = v.astype(int)
        p = line[i] + (line[i + 1] - line[i]) * (v - i)[:, None]
        along = unit(line[i + 1] - line[i])
        side = unit(np.cross(along, [0, 1.0, 0])) * rng.choice([-1, 1], many)[:, None]
        out = v / (len(line) - 1)
        w = unit(along * rng.uniform(0.35, 1.2, many)[:, None] + side * rng.uniform(0.2, 1.1, many)[:, None] * (1.15 - out[:, None]) + np.stack([0 * v, rng.normal(-0.22, 0.24, many), 0 * v], 1))
        # Each stands off its branch on a side twig, so that the plates have some depth.
        root.append(p + side * (rng.random(many) ** 1.3 * reach * 0.20 * (1.1 - out))[:, None] + rng.normal(0, 0.06, (many, 3)))
        way.append(w)
        long.append(c["long"] * rng.uniform(0.6, 1.25, many) * (0.75 + 0.35 * np.sqrt(reach / c["wide"])))
        shade.append(0.35 + 0.65 * out)
    return [np.concatenate(x) for x in (root, way, long, shade)]


# A spray lies flat: across from -1 to 1, along from 0 to 1. A frond: leaflets to both sides of one stalk, nine triangles.
FEATHER = np.array([[0, 0], [0, 0.22], [0, 0.42], [0, 0.62], [0, 0.80], [-0.40, 0.36], [0.36, 0.30], [-0.50, 0.60], [0.48, 0.54], [-0.42, 0.82], [0.44, 0.76], [-0.24, 0.98], [0.26, 0.94], [0.02, 1.12]])
FEATHER_FACES = np.array([[0, 1, 5], [0, 6, 1], [1, 2, 7], [1, 8, 2], [2, 3, 9], [2, 10, 3], [3, 4, 11], [3, 12, 4], [3, 13, 4]])
LANCE = np.array([[0, 0], [-0.34, 0.42], [0.30, 0.55], [0.0, 1.0]])
LANCE_FACES = np.array([[0, 2, 1], [1, 2, 3]])
SLIVER = np.array([[-0.26, 0.10], [0.36, 0.42], [-0.04, 1.0]])


def foliage(r, rng, trunk, all_, take, grow, form, faces, seen=1.0):
    root, way, long, shade = all_
    n = len(root)
    pick = np.sort(rng.permutation(n)[: max(8, int(n * take))])
    root, way, long, shade = root[pick], way[pick], long[pick] * grow, shade[pick]
    root = root - way * (long * (1 - 1 / grow) * 0.5)[:, None]  # larger about its own middle, or the crown would grow with it
    n = len(pick)
    flat = unit(np.cross(way, [0, 1.0, 0]) + rng.normal(0, 0.30, (n, 3)))
    face = unit(np.cross(flat, way))
    face *= np.sign(face[:, 1:2] + 1e-6)
    x, y = form[None, :, 0, None], form[None, :, 1, None]
    droop = -0.24 * y**2
    at = root[:, None] + flat[:, None] * x * long[:, None, None] * r["crown"]["broad"] + way[:, None] * y * long[:, None, None] + np.array([0, 1.0, 0]) * droop * long[:, None, None]
    h = root[:, 1]
    mid = trunk.middle(h)
    off = (root - mid) / r["crown"]["wide"]
    low, high = trunk.tall * r["crown"]["from"], trunk.tall
    t = np.clip((h - low) / (high - low), 0, 1)
    dark, light, sunny = (np.array(c) for c in r["leaf"])
    sun = np.clip(0.18 + 0.30 * shade + 0.30 * t + 0.22 * np.clip(np.linalg.norm(off[:, [0, 2]], axis=1), 0, 1) + rng.normal(0, 0.12, n), 0, 1)[:, None]
    tone = (dark + (light - dark) * np.clip(sun * 1.5, 0, 1) + (sunny - light) * np.clip(sun * 2.2 - 1.25, 0, 1)) * np.exp(rng.normal(0, 0.12, (n, 1))) * seen
    old = rng.random(n) < r["brown"]
    tone[old] = np.array([0.150, 0.075, 0.030]) * rng.uniform(0.7, 1.2, (old.sum(), 1))
    # Lit as the round of the crown, with some of the spray's own way.
    up = unit(unit(off * [1, 0, 1] + [0, 0.45, 0]) + face * 0.75)
    edge = 0.80 + 0.35 * form[None, :, 1, None]
    sway = trunk.sway(h)[:, None] + 0.03 + 0.10 * form[None, :, 1]
    color = np.concatenate([tone[:, None] * edge, sway[..., None]], 2)
    m = len(form)
    f = (np.arange(n)[:, None, None] * m + faces[None]).reshape(-1, 3)
    return at.reshape(-1, 3), np.repeat(up, m, 0), color.reshape(-1, 4), np.zeros((n * m, 2)), f


def recipes(kind):
    """The trees of one kind: what holds for all of them, and over it what is each one's own."""
    d = json.loads((KINDS / f"{kind}.json").read_text())
    for t in d["trees"]:
        yield {**d["all"], **t, "crown": {**d["all"]["crown"], **t.get("crown", {})}}


def stems(r, rng):
    n = r.get("stems", 1)
    turn = rng.uniform(0, 6.283)
    for s in range(n):
        out = np.array([np.cos(turn + s * 6.283 / n), np.sin(turn + s * 6.283 / n)])
        apart = 0 if n == 1 else r["stout"] * 0.92
        size = 1 - 0.13 * s
        yield Trunk(r, rng, r["tall"] * size, r["stout"] * size, out * apart, out * (0.022 if n > 1 else 0) + rng.normal(0, r["lean"], 2), r.get("hollow") if s == 0 else None, r.get("broken", False) and s == 0)


def grow(r, seed=1):
    rng = np.random.default_rng(seed)
    bark, leaf = [Shape(), Shape()], [Shape() for _ in range(4)]
    for trunk in stems(r, rng):
        own = np.random.default_rng(int(rng.integers(1 << 30)))
        arms = branches(r, own, trunk)
        needles = sprays(r, own, trunk, arms)
        trunk.skin(bark[0], r["sides"], 74)
        trunk.skin(bark[1], 24, 24)
        for k, line, thick, reach in arms:
            sway = trunk.sway(line[:, 1])
            limb(bark[0], line, thick * np.linspace(1, 0.22, len(line)), 5, sway)
            if thick > 0.045:
                limb(bark[1], line[[0, 2, 5]], thick * np.array([1.0, 0.6, 0.25]), 3, sway[[0, 2, 5]])
        # Dead stubs on the bare trunk.
        for _ in range(r["stubs"]):
            h, a = trunk.tall * own.uniform(0.16, r["crown"]["from"] + 0.1), own.uniform(0, 6.283)
            way = np.array([np.cos(a), own.uniform(-0.45, 0.1), np.sin(a)])
            at = trunk.middle(h) + way * [1, 0, 1] * trunk.bare(h) * 0.8
            long = own.uniform(0.6, 2.3)
            limb(bark[0], np.array([at, at + way * long * 0.5, at + way * long + own.normal(0, 0.12, 3)]), np.array([0.075, 0.05, 0.015]) * own.uniform(0.7, 1.3), 4, trunk.sway(np.full(3, h)))
        few = r["crown"]
        leaf[0].add(*foliage(r, own, trunk, needles, 1.0, 1.0, FEATHER, FEATHER_FACES))
        leaf[1].add(*foliage(r, own, trunk, needles, 0.42, 1.38, LANCE, LANCE_FACES))
        for level, take, big, sides, rows in ((2, few["far"], few["far_size"], 8, 9), (3, few["last"], few["last_size"], 4, 5)):
            leaf[level].add(*foliage(r, own, trunk, needles, take, big, SLIVER, np.array([[0, 1, 2]]), 0.95))
            plain = Shape()
            trunk.skin(plain, sides, rows)
            at, up, color, uv, f = plain.parts()
            tone = np.array(r["far_bark"]) * (0.75 + 0.25 * ramp(0, 6, at[:, 1:2]))
            leaf[level].add(at, up, np.hstack([tone, color[:, 3:]]), uv, f)
    return {"Bark": [s.parts() for s in bark], "Leaf_Redwood": [s.parts() for s in leaf]}
