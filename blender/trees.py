"""Trees from a recipe in tree_kinds/. No Blender: numpy only. y is up, metres.

    parts = grow(recipe, seed)      {material: [near, nearer the middle, far, furthest]}, each (at, up, color, uv, faces)

One formula says how thick the trunk is at every height and on every side, and one list says
where every branch and every spray of leaves is. The far shapes take fewer points of the same,
so a tree does not become another tree as you walk up to it.

Bark's colours are no colours but what painted.wesl needs: how stout, how charred, which bark
(1 birch, else as in BARKS), how far it sways. UVs are metres round the limb and along it."""

import json
from pathlib import Path

import numpy as np

KINDS = Path(__file__).resolve().parent / "tree_kinds"
BARKS = {"redwood": 0.30, "oak": 0.45, "smooth": 0.15}  # in blue: which bark
ROOM = 63000  # points one mesh may have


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
        self.r, self.tall, self.full, self.stout, self.foot, self.lean, self.hollow, self.broken = r, tall, max(tall, r["tall"]), stout, np.array(foot), np.array(lean), hollow, broken
        self.kind = BARKS[r["bark"]]
        self.many = [int(k) for k in rng.integers(4, 9, 3)] + [int(k) for k in rng.integers(11, 17, 2)]
        self.turn = rng.uniform(0, 6.283, 12)
        self.kink = rng.normal(0, 1, (4, 2))
        self.burls = [(rng.uniform(0, 6.283), rng.uniform(min(4.5, tall * 0.15), tall * (0.42 if tall > 12 else 0.9)), rng.uniform(0.3, 0.75), rng.uniform(0.35, 1.0)) for _ in range(r["burls"])]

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
            low = np.array([-1.3, 0.3, 1.6, 4.0, 9.0] if many > 5 else [-1.3, 0.8, 4.0])
            high = np.array([0.4, 0.6, 0.8, 1.0] if many > 5 else [0.45, 1.0]) * top
            return np.concatenate([low[low < high[0] - 0.4], high])
        t = np.linspace(0, 1, many)
        return -1.3 + (top + 1.3) * (0.30 * t + 0.70 * t**2.2)

    def skin(self, wood, sides, many, sink=0.0):
        top = self.tall * (0.985 if self.broken else 1.0)
        h = self.rows(many, top)
        many = len(h)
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
        color = np.stack([np.minimum(1, r / 0.5), char, np.full_like(r, self.kind), self.sway(high)], -1).reshape(-1, 4)
        uv = np.stack([a * self.stout * 1.25, high], -1).reshape(-1, 2)
        wood.add(at, up.reshape(-1, 3), color, uv, faces)
        if self.hollow and sides > 12:
            self._room(wood, h, a, r, opening, sides)
        if self.broken:
            n = sides + 1
            rim = at[-n:]
            wood.add(np.vstack([rim, rim.mean(0) - [0, 1.0, 0]]), np.tile([0, 1.0, 0], (n + 1, 1)), np.tile([1.0, 0.55, self.kind, 0.1], (n + 1, 1)), np.zeros((n + 1, 2)), [(k, n, k + 1) for k in range(n - 1)])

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
        color = np.tile([1.0, 1.0, self.kind, 0.0], (len(at), 1))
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
            wood.add(at, normals(at, f), np.tile([1.0, 0.9, self.kind, 0.0], (len(at), 1)), np.stack([np.tile([0, 0.25, 0.5], n), np.repeat(rows[low], 3)], 1), f)

    def sway(self, h):
        return np.clip(h / self.full, 0, 1) ** 2.2 * self.r["sway"]


def limb(wood, line, radii, sides, sway, kind):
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
    wood.add(at, np.vstack(up), np.stack([k, 0 * k, 0 * k + kind, np.repeat(sway, sides + 1)], 1),
             np.stack([np.tile(turn * max(radii[0], 0.03), n), np.repeat(along, sides + 1)], 1), f)


def boughs(r, rng, trunk):
    """For a broad tree: heavy limbs that leave the trunk low, turn this way and that, and fork, and fork again.
    Each: how many forks from the trunk, its line, how thick along it, how long."""
    b, out = r["boughs"], []
    spin = rng.uniform(0, 6.283)

    def go(at, way, thick, long, deep):
        steps = (9, 6, 4, 2)[deep]
        line, w = [at], unit(way)
        for s in range(steps):
            w = unit(w + rng.normal(0, b["kink"], 3) * [1, 0.7, 1] + [0, b["rise"] * (s / steps - b["sag"]), 0])
            # It keeps clear of the ground, and under the round of the crown.
            low, high = line[-1][1] - b["clear"], line[-1][1] - r["tall"] * 0.90
            w = unit(w + [0, max(0, 0.9 - low) * 0.7 - max(0, high + 0.8) * 0.6, 0])
            line.append(line[-1] + w * long / steps)
        line = np.array(line)
        radii = thick * (1 - (1 - b["thin"]) * np.linspace(0, 1, steps + 1) ** 0.8)
        out.append((deep, line, radii, long))
        if deep == 3:
            return
        many = b["forks"][deep]
        side = rng.choice([-1, 1])
        for k in range(many):
            v = np.clip(0.28 + 0.72 * (k + rng.uniform(0.1, 0.9)) / many, 0, 0.999) if k < many - 1 else 0.999
            i = int(v * steps)
            p = line[i] + (line[i + 1] - line[i]) * (v * steps - i)
            along = unit(line[i + 1] - line[i])
            across = unit(np.cross(along, [0, 1.0, 0])) * side
            side = -side
            turn = rng.uniform(0.35, 1.15) if k < many - 1 else rng.uniform(0.0, 0.35)
            to = along * np.cos(turn) + (across + [0, rng.normal(0.25, 0.45), 0]) * np.sin(turn)
            here = np.interp(v * steps, np.arange(steps + 1), radii)
            go(p, to, max(here * rng.uniform(0.5, 0.78), 0.006), long * rng.uniform(0.42, 0.68) * (1.12 - 0.35 * v), deep + 1)

    n = b["many"]
    for i in range(n):
        k = (i + rng.uniform(0, 0.6)) / n
        h = trunk.tall * (b["from"] + (0.97 - b["from"]) * k)
        spin += 2.4 + rng.normal(0, 0.35)
        way = np.array([np.cos(spin), np.interp(k, (0, 1), b["up"]) + rng.normal(0, 0.1), np.sin(spin)])
        go(trunk.middle(h) + unit(way * [1, 0, 1]) * trunk.bare(h) * 0.25, way, trunk.bare(h) * rng.uniform(*b["stout"]), b["long"] * np.interp(k, (0, 0.4, 1), (0.9, 1.0, 0.72)) * rng.uniform(0.82, 1.15), 0)
    return out


def bunches(r, rng, limbs):
    """Leaves of a broad tree: small bunches turned every way, about the ends of its limbs."""
    root, way, long = [], [], []
    c = r["crown"]
    for deep, line, radii, reach in limbs:
        if deep < 2:
            continue
        many = rng.poisson(c["sprays"] * reach * (1.0 if deep == 3 else 0.45))
        if not many:
            continue
        v = (0.25 + 0.75 * rng.random(many)) * (len(line) - 1.001)
        i = v.astype(int)
        root.append(line[i] + (line[i + 1] - line[i]) * (v - i)[:, None] + rng.normal(0, c["loose"], (many, 3)))
        way.append(unit(unit(line[i + 1] - line[i]) * 0.7 + rng.normal(0, 0.6, (many, 3)) + [0, c["hang"], 0]))
        long.append(c["long"] * rng.uniform(0.7, 1.3, many))
    return [np.concatenate(x) for x in (root, way, long)] + [None]


BALL = np.array([[1.0, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0], [0, 0, 1], [0, 0, -1]])
BALL_FACES = np.array([[2, 4, 0], [2, 0, 5], [2, 5, 1], [2, 1, 4], [3, 0, 4], [3, 5, 0], [3, 1, 5], [3, 4, 1]])


def berries(r, rng, limbs, leaf):
    """Clusters hanging from the outer twigs, each a flat dome of berries; from further off one lump, then a fleck. How many points."""
    b = r["berries"]
    ends = np.array([line[-1] + unit(line[-1] - line[0]) * 0.16 for deep, line, _, _ in limbs if deep == 3])
    # Where the sun is: the outer ends, most of all.
    heart = np.median(ends, 0)
    ends = ends[np.argsort(-np.linalg.norm((ends - heart) * [1, 0.8, 1], axis=1) * rng.uniform(0.55, 1.0, len(ends)))[: b["many"]]]
    ends = ends[rng.permutation(len(ends))]
    ends = ends + [0, -0.09, 0] + rng.normal(0, 0.04, ends.shape)
    red, sway = np.array(b["colour"]), 0.12 + r["sway"] * 0.5
    points = 0
    for level, one, size, share in ((0, b["each"], b["size"], 1.0), (1, 1, b["wide"] * 0.8, 1.0), (2, 1, b["wide"] * 1.1, 0.6), (3, 1, b["wide"] * 1.7, 0.2)):
        heart = np.repeat(ends[: max(1, int(len(ends) * share))], one, 0)
        n = len(heart)
        if one > 1:
            a, q = rng.uniform(0, 6.283, n), np.sqrt(rng.random(n)) * b["wide"]
            heart = heart + np.stack([np.cos(a) * q, -q * q / b["wide"] * 0.7 + rng.normal(0, size * 0.7, n), np.sin(a) * q], 1)
        at = heart[:, None] + BALL[None] * size * ([1, 1, 1] if one > 1 else [1, 0.6, 1])
        tone = red * np.exp(rng.normal(0, 0.16, (n, 1, 1))) * (0.78 + 0.35 * BALL[None, :, 1:2])
        shape = np.concatenate([np.broadcast_to(tone, at.shape), np.full(at.shape[:2] + (1,), sway)], 2)
        leaf[level].add(at.reshape(-1, 3), np.tile(BALL, (n, 1)), shape.reshape(-1, 4), np.zeros((n * 6, 2)), (np.arange(n)[:, None, None] * 6 + BALL_FACES).reshape(-1, 3))
        points = max(points, n * 6)
    return points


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


# A spray lies flat: across from -1 to 1, along from 0 to 1.
# A card, for the needles that the shader cuts out of it (`frond` in painted.wesl).
# A leaf that is what it seems is a plate of tin from close by.
FROND = np.array([[-0.30, 0], [0.30, 0], [-0.50, 0.38], [0.50, 0.38], [-0.50, 0.74], [0.50, 0.74], [-0.20, 1.06], [0.20, 1.06]])
FROND_FACES = np.array([[0, 1, 3], [0, 3, 2], [2, 3, 5], [2, 5, 4], [4, 5, 7], [4, 7, 6]])
LANCE = np.array([[0, 0], [-0.34, 0.42], [0.30, 0.55], [0.0, 1.0]])
LANCE_FACES = np.array([[0, 2, 1], [1, 2, 3]])
# Broad leaves on one twig, overlapping: across, along, and how far each stands out of the flat.
BUNCH = np.array([[0, 0.02, 0], [0.02, 0.24, 0.05], [-0.02, 0.44, 0], [0.02, 0.62, 0.05], [0, 0.80, 0],
                  [-0.36, 0.13, 0.12], [-0.33, 0.31, 0.17], [0.40, 0.10, -0.08], [0.35, 0.28, -0.13], [-0.45, 0.45, -0.10], [-0.38, 0.62, -0.14],
                  [0.42, 0.38, 0.14], [0.36, 0.57, 0.18], [-0.38, 0.76, 0.12], [-0.27, 0.92, 0.15], [0.40, 0.70, -0.10], [0.30, 0.88, -0.13], [-0.09, 1.10, -0.04], [0.12, 1.08, 0.05]])
BUNCH_FACES = np.array([f for a, b, c, d in ((0, 1, 5, 6), (1, 0, 8, 7), (1, 2, 9, 10), (2, 1, 12, 11), (2, 3, 13, 14), (3, 2, 16, 15), (4, 3, 17, 18)) for f in ([a, b, c], [b, d, c])])
SLIVER = np.array([[-0.26, 0.10], [0.36, 0.42], [-0.04, 1.0]])


def foliage(r, rng, trunk, all_, take, grow, form, faces, seen=1.0, room=ROOM):
    root, way, long, shade = all_
    n = len(root)
    broad = shade is None
    if broad:
        heart, half = (np.percentile(root, 96, axis=0) + np.percentile(root, 4, axis=0)) / 2, (np.percentile(root, 96, axis=0) - np.percentile(root, 4, axis=0)) / 2
        shade = np.zeros(n)
    pick = np.sort(rng.permutation(n)[: max(8, min(int(n * take), room // len(form)))])
    root, way, long, shade = root[pick], way[pick], long[pick] * grow, shade[pick]
    root = root - way * (long * (1 - 1 / grow) * 0.5)[:, None]  # larger about its own middle, or the crown would grow with it
    n = len(pick)
    flat = unit(np.cross(way, rng.normal(size=(n, 3)) if broad else [0, 1.0, 0]) + rng.normal(0, 0.30, (n, 3)))
    face = unit(np.cross(flat, way))
    face *= np.sign(face[:, 1:2] + 1e-6)
    x, y = form[None, :, 0, None], form[None, :, 1, None]
    droop = -0.24 * y**2
    at = root[:, None] + flat[:, None] * x * long[:, None, None] * r["crown"]["broad"] + way[:, None] * y * long[:, None, None] + np.array([0, 1.0, 0]) * droop * long[:, None, None]
    if form.shape[1] > 2:
        at = at + face[:, None] * form[None, :, 2, None] * long[:, None, None]
    h = root[:, 1]
    mid = trunk.middle(h)
    off = (root - mid) / r["crown"]["wide"]
    if broad:
        off = (root - heart) / half
    low, high = trunk.tall * r["crown"]["from"], trunk.tall
    t = np.clip((h - low) / (high - low), 0, 1)
    dark, light, sunny = (np.array(c) for c in r["leaf"])
    sun = np.clip(0.18 + 0.30 * shade + 0.30 * t + 0.22 * np.clip(np.linalg.norm(off[:, [0, 2]], axis=1), 0, 1) + rng.normal(0, 0.12, n), 0, 1)[:, None]
    if broad:  # the outside and the top see the sky, the heart of the crown is dark
        sun = np.clip(0.10 + 0.50 * np.clip(np.linalg.norm(off, axis=1), 0, 1.2) ** 1.6 + 0.24 * np.clip(off[:, 1], -1, 1) + rng.normal(0, 0.13, n), 0, 1)[:, None]
    tone = (dark + (light - dark) * np.clip(sun * 1.5, 0, 1) + (sunny - light) * np.clip(sun * 2.2 - 1.25, 0, 1)) * np.exp(rng.normal(0, 0.12, (n, 1))) * seen
    old = rng.random(n) < r["brown"]
    tone[old] = np.array([0.150, 0.075, 0.030]) * rng.uniform(0.7, 1.2, (old.sum(), 1))
    # Lit as the round of the crown, with some of the spray's own way.
    up = unit(unit(off + [0, 0.3, 0]) + face * 0.55) if broad else unit(unit(off * [1, 0, 1] + [0, 0.45, 0]) + face * 0.75)
    edge = 0.80 + 0.35 * form[None, :, 1, None]
    sway = trunk.sway(h)[:, None] + 0.03 + 0.10 * form[None, :, 1]
    color = np.concatenate([tone[:, None] * edge, sway[..., None]], 2)
    m = len(form)
    f = (np.arange(n)[:, None, None] * m + faces[None]).reshape(-1, 3)
    return at.reshape(-1, 3), np.repeat(up, m, 0), color.reshape(-1, 4), cut(form, n, 100 * r["crown"].get("cards", 1)), f


def cut(form, n, first):
    """Where on its frond a corner is, for the shader: across 0 at 20, 24, 28 .. one number for each of fifty different ones, and along.
    From 100 on they are fronds of redwood, from 200 on leaves of rowan, 300 twigs of oak, 400 of alder: `leafy` there."""
    if form is not FROND:
        return np.zeros((n * len(form), 2))
    uv = np.repeat(form[None] * [2.0, 1.0], n, 0)
    uv[..., 0] += 20 + 4 * (first + np.arange(n) * 7 % 50)[:, None]
    return uv.reshape(-1, 2)


def recipes(kind):
    """The trees of one kind: what holds for all of them, and over it what is each one's own."""
    d = json.loads((KINDS / f"{kind}.json").read_text())
    for t in d["trees"]:
        yield {**d["all"], **t, **{k: {**d["all"][k], **t.get(k, {})} for k in ("crown", "boughs") if k in d["all"]}}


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
    (broad if "boughs" in r else spire)(r, rng, bark, leaf)
    return {"Bark": [s.parts() for s in bark], r["leaves"]: [s.parts() for s in leaf]}


def from_afar(r, shape, plain, coat=1.0):
    """Wood in the mesh of the leaves: there it wears a colour, not a bark."""
    at, up, color, uv, f = plain.parts()
    tone = np.array(r["far_bark"]) * (0.75 + 0.25 * ramp(0, 6, at[:, 1:2])) * coat
    shape.add(at, up, np.hstack([tone, color[:, 3:]]), uv, f)


def broad(r, rng, bark, leaf):
    """An oak and its like: a short trunk, and a wide crown on limbs as thick as other trees."""
    trunk = Trunk(r, rng, r["tall"] * r["boughs"]["to"], r["stout"], lean=rng.normal(0, r["lean"], 2))
    limbs = boughs(r, rng, trunk)
    needles = bunches(r, rng, limbs)
    trunk.skin(bark[0], r["sides"], 40)
    trunk.skin(bark[1], 16, 12)
    for deep, line, radii, long in limbs:
        limb(bark[0], line, radii, (9, 6, 4, 3)[deep], trunk.sway(line[:, 1]), trunk.kind)
        if deep < 3:
            k = [np.arange(len(line)), np.array([0, 2, 4, 6]), np.array([0, 4])][deep]
            limb(bark[1], line[k], radii[k], (5, 3, 3)[deep], trunk.sway(line[k, 1]), trunk.kind)
    few = r["crown"]
    fruit = berries(r, rng, limbs, leaf) if "berries" in r else 0
    near, mid = ((FROND, FROND_FACES),) * 2 if few.get("cards") else ((BUNCH, BUNCH_FACES), (LANCE, LANCE_FACES))
    leaf[0].add(*foliage(r, rng, trunk, needles, 1.0, 1.0, *near, room=ROOM - fruit))
    leaf[1].add(*foliage(r, rng, trunk, needles, few["mid"], few["mid_size"], *mid))
    for level, take, big, sides, rows in ((2, few["far"], few["far_size"], 7, 6), (3, few["last"], few["last_size"], 4, 5)):
        leaf[level].add(*foliage(r, rng, trunk, needles, take, big, SLIVER, np.array([[0, 1, 2]]), 0.95))
        plain = Shape()
        trunk.skin(plain, sides, rows)
        for deep, line, radii, long in limbs:
            if deep == 0 or deep == 1 and level == 2:
                k = np.array([0, 4, 8]) if deep == 0 else np.array([0, 5])
                limb(plain, line[k], radii[k], 3, trunk.sway(line[k, 1]), trunk.kind)
        from_afar(r, leaf[level], plain)


def spire(r, rng, bark, leaf):
    """A redwood and its like: one straight stem, or two, with short level branches up high."""
    for trunk in stems(r, rng):
        own = np.random.default_rng(int(rng.integers(1 << 30)))
        arms = branches(r, own, trunk)
        needles = sprays(r, own, trunk, arms)
        trunk.skin(bark[0], r["sides"], 74)
        trunk.skin(bark[1], 24, 24)
        for k, line, thick, reach in arms:
            sway = trunk.sway(line[:, 1])
            limb(bark[0], line, thick * np.linspace(1, 0.22, len(line)), 5, sway, trunk.kind)
            if thick > 0.045:
                limb(bark[1], line[[0, 2, 5]], thick * np.array([1.0, 0.6, 0.25]), 3, sway[[0, 2, 5]], trunk.kind)
        # Dead stubs on the bare trunk.
        for _ in range(r["stubs"]):
            h, a = trunk.tall * own.uniform(0.16, r["crown"]["from"] + 0.1), own.uniform(0, 6.283)
            way = np.array([np.cos(a), own.uniform(-0.45, 0.1), np.sin(a)])
            at = trunk.middle(h) + way * [1, 0, 1] * trunk.bare(h) * 0.8
            long = own.uniform(0.6, 2.3)
            limb(bark[0], np.array([at, at + way * long * 0.5, at + way * long + own.normal(0, 0.12, 3)]), np.array([0.075, 0.05, 0.015]) * own.uniform(0.7, 1.3), 4, trunk.sway(np.full(3, h)), trunk.kind)
        few = r["crown"]
        leaf[0].add(*foliage(r, own, trunk, needles, 1.0, 1.12, FROND, FROND_FACES))
        leaf[1].add(*foliage(r, own, trunk, needles, 0.50, 1.45, FROND, FROND_FACES))
        for level, take, big, sides, rows in ((2, few["far"], few["far_size"], 8, 9), (3, few["last"], few["last_size"], 4, 5)):
            leaf[level].add(*foliage(r, own, trunk, needles, take, big, SLIVER, np.array([[0, 1, 2]]), 0.95))
            plain = Shape()
            trunk.skin(plain, sides, rows)
            from_afar(r, leaf[level], plain)
