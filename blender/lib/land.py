"""Mindtide's own terrain. A recipe in blender/land/<id>.py shapes a Land with
the tools below; blender/make_land.py turns it into meshes. docs/land.md explains.

Blender coordinates: x east, y towards the sea, z up, in metres. Every tool
works on whatever points the Land holds, so one recipe makes both the ground
underfoot and the distant hills.
"""

import numpy as np

SAND, GRASS, ROCK, PATH = range(4)


def smooth(a, b, x):
    t = np.clip((x - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


def mix(a, b, t):
    return a + (b - a) * t


def _hash(ix, iy, seed):
    h = (ix.astype(np.int64) * 374761393 + iy.astype(np.int64) * 668265263 + seed * 1274126177) & 0xFFFFFFFF
    h = ((h ^ (h >> 13)) * 1274126177) & 0xFFFFFFFF
    return ((h ^ (h >> 16)) & 0xFFFFFF) / 0xFFFFFF


def noise(x, y, seed=0):
    """Gradient noise, about -1..1, one feature per unit."""
    ix, iy = np.floor(x), np.floor(y)
    fx, fy = x - ix, y - iy
    u, v = fx**3 * (fx * (fx * 6 - 15) + 10), fy**3 * (fy * (fy * 6 - 15) + 10)

    def corner(dx, dy):
        a = _hash(ix + dx, iy + dy, seed) * 2 * np.pi
        return np.cos(a) * (fx - dx) + np.sin(a) * (fy - dy)

    return 1.5 * mix(mix(corner(0, 0), corner(1, 0), u), mix(corner(0, 1), corner(1, 1), u), v)


def fbm(x, y, size, octaves=4, seed=0, ridged=False):
    total, amp, norm = 0.0, 1.0, 0.0
    for i in range(octaves):
        n = noise(x / size, y / size, seed + i * 17)
        total = total + amp * ((1 - 2 * np.abs(n)) if ridged else n)
        norm += amp
        amp *= 0.5
        size *= 0.49
    return total / norm


def curve(points, per_leg=12):
    """A smooth line through the points, any number of columns."""
    p = np.asarray(points, float)
    p = np.vstack([2 * p[0] - p[1], p, 2 * p[-1] - p[-2]])
    out = []
    for a, b, c, d in zip(p, p[1:], p[2:], p[3:]):
        for t in np.arange(per_leg) / per_leg:
            out.append(0.5 * (2 * b + (c - a) * t + (2 * a - 5 * b + 4 * c - d) * t**2 + (3 * b - a - 3 * c + d) * t**3))
    out.append(p[-2])
    return np.array(out)


class Land:
    def __init__(self, x, y, seed=1, near=True):
        self.x, self.y, self.seed = x, y, seed
        self.near = near  # False for the distant hills, which skip fine work
        self.z = np.zeros_like(x)
        self.path_weight = np.zeros_like(x)
        self.paths_fade_straight = False
        self.sand_top = 1.7
        self.stone = None  # bare rock where the slope would not show it, 0 to 1
        self.water = None  # height of the sea, if there is one
        self.things = []

    # --- measuring

    def noise(self, size, octaves=4, seed=0, ridged=False):
        return fbm(self.x, self.y, size, octaves, self.seed * 101 + seed, ridged)

    def along(self, line):
        """Distance to a line, and whatever extra columns it carries, there."""
        best = np.full(self.x.shape, np.inf)
        side = np.ones(self.x.shape)
        extra = np.zeros(self.x.shape + (line.shape[1] - 2,))
        for a, b in zip(line, line[1:]):
            d = b[:2] - a[:2]
            t = np.clip(((self.x - a[0]) * d[0] + (self.y - a[1]) * d[1]) / max(d @ d, 1e-9), 0, 1)
            ox, oy = self.x - a[0] - d[0] * t, self.y - a[1] - d[1] * t
            dist = np.hypot(ox, oy)
            near = dist < best
            best = np.where(near, dist, best)
            side = np.where(near, np.sign(d[0] * oy - d[1] * ox), side)
            for k in range(extra.shape[-1]):
                extra[..., k] = np.where(near, mix(a[2 + k], b[2 + k], t), extra[..., k])
        return best, side, extra

    def along_xy(self, x, y):
        """Distance to a spot."""
        return np.hypot(self.x - x, self.y - y)

    def inland(self, coast, wobble=2.0, size=14):
        """Metres from the waterline, negative at sea. The coast runs west to east."""
        dist, side, _ = self.along(curve(coast))
        return dist * -side + self.noise(size, 3, 5) * wobble

    def inside(self, outline, wobble=1.5, size=9):
        """Metres inside a closed outline, negative outside."""
        p = curve(list(outline) + [outline[0]], 8)
        dist, _, _ = self.along(p)
        hit = np.zeros(self.x.shape, bool)
        for a, b in zip(p, p[1:]):
            crosses = (a[1] > self.y) != (b[1] > self.y)
            with np.errstate(divide="ignore", invalid="ignore"):
                hit ^= crosses & (self.x < (b[0] - a[0]) * (self.y - a[1]) / (b[1] - a[1]) + a[0])
        return np.where(hit, dist, -dist) + self.noise(size, 4, 9) * wobble

    # --- shaping

    def shore(self, inland, profile):
        """Ground height by distance from the water: [(metres inland, height), ...]."""
        d, h = np.array(profile, float).T
        self.z = np.interp(inland, d, h)

    def bluff(self, inside, height, lip=3.0, ledges=3):
        """Lift the ground to `height` over `lip` metres, in uneven rock ledges."""
        t = np.clip(inside / lip, 0, 1)
        steps = t * ledges + self.noise(6, 2, 31) * 0.3 * (t > 0) * (t < 1)
        ledge = np.floor(steps) + smooth(0.45, 1.0, steps - np.floor(steps))
        t = np.clip(mix(t, ledge / ledges, 0.65), 0, 1)
        top = np.maximum(self.z, height)
        self.z = mix(self.z, top, t)

    def add(self, amount):
        self.z = self.z + amount

    def erode(self, drops=60000, strength=0.35, steps=45):
        """Rain: gullies down the slopes, fans of silt at their feet."""
        if not self.near:
            return
        rng = np.random.default_rng(self.seed)
        z = self.z.copy()
        n, m = z.shape
        for batch in np.array_split(np.arange(drops), max(1, drops // 3000)):
            k = len(batch)
            px, py = rng.uniform(1, m - 2, k), rng.uniform(1, n - 2, k)
            dx = dy = np.zeros(k)
            speed, water, load = np.ones(k), np.ones(k), np.zeros(k)
            for _ in range(steps):
                ix, iy = px.astype(int), py.astype(int)
                fx, fy = px - ix, py - iy
                a, b, c, d = z[iy, ix], z[iy, ix + 1], z[iy + 1, ix], z[iy + 1, ix + 1]
                gx, gy = mix(b - a, d - c, fy), mix(c - a, d - b, fx)
                here = mix(mix(a, b, fx), mix(c, d, fx), fy)
                dx, dy = dx * 0.1 - gx * 0.9, dy * 0.1 - gy * 0.9
                size = np.maximum(np.hypot(dx, dy), 1e-9)
                nx, ny = np.clip(px + dx / size, 1, m - 2.01), np.clip(py + dy / size, 1, n - 2.01)
                jx, jy = nx.astype(int), ny.astype(int)
                gx2, gy2 = nx - jx, ny - jy
                there = mix(mix(z[jy, jx], z[jy, jx + 1], gx2), mix(z[jy + 1, jx], z[jy + 1, jx + 1], gx2), gy2)
                fall = here - there
                room = np.maximum(fall, 0.004) * speed * water * 3.0
                cut = np.where(
                    fall < 0, -np.minimum(-fall, load),
                    np.where(load > room, -(load - room) * 0.3, np.minimum((room - load) * strength * 0.3, fall * 0.5)),
                )
                load = load + cut
                for oy, ox, w in ((0, 0, (1 - fx) * (1 - fy)), (0, 1, fx * (1 - fy)), (1, 0, (1 - fx) * fy), (1, 1, fx * fy)):
                    np.add.at(z, (iy + oy, ix + ox), -cut * w)
                speed = np.sqrt(np.maximum(speed**2 * 0.9 + fall * 0.6, 0.01))
                water = water * 0.965
                px, py = nx, ny
        # One soft pass: droplets leave single-point pits.
        z = mix(z, _blur(z, 1), 0.5)
        # Rain runs off bare rock; left to it, a cliff folds up like a curtain.
        steep = _blur(smooth(0.7, 1.3, self.slope()), 2)
        self.z = mix(z, self.z, steep * 0.85)

    def level(self, at, radius, height=None, soft=3.0):
        """Flat ground to build on."""
        d = np.hypot(self.x - at[0], self.y - at[1])
        if height is None:
            height = float(self.z.flat[np.argmin(d)])
        self.z = mix(height, self.z, smooth(radius, radius + soft, d + self.noise(4, 2, 77) * 0.3))

    def path(self, points, width=1.5, shoulder=2.6, fade=6.0):
        """A trodden way through [(x, y, height), ...], cut in or banked up. It
        wears in over the first `fade` metres instead of starting all at once."""
        dist, _, extra = self.along(curve(points, 16))
        start = np.hypot(self.x - points[0][0], self.y - points[0][1])
        worn = smooth(0.0, fade, start + self.noise(1.6, 2, 56) * 2.0) if fade else 1.0
        dist = dist + self.noise(2.2, 2, 55) * 0.22
        cut = 1 - smooth(width * 0.5, width * 0.5 + shoulder, dist)
        self.z = mix(self.z, extra[..., 0], cut)
        self.path_weight = np.maximum(self.path_weight, np.clip(1 - dist / width, 0, 1) * worn)

    def paving(self, points, every=0.74, width=0.16, size=(0.85, 1.15), seed=0):
        """Flat stones to walk on along [(x, y), ...], one a stride."""
        if not self.near:
            return
        rng = np.random.default_rng(self.seed * 31 + seed)
        p = curve([q[:2] for q in points], 24)
        gone = np.concatenate([[0], np.cumsum(np.hypot(*np.diff(p, axis=0).T))])
        spots = []
        for i, s in enumerate(np.arange(0.2, gone[-1], every)):
            x, y = np.interp(s, gone, p[:, 0]), np.interp(s, gone, p[:, 1])
            ahead = np.interp(s + 0.1, gone, p[:, 0]) - x, np.interp(s + 0.1, gone, p[:, 1]) - y
            turn = np.arctan2(ahead[1], ahead[0])
            off = width * (1 if i % 2 else -1) + rng.uniform(-0.05, 0.05)
            x, y = x - np.sin(turn) * off, y + np.cos(turn) * off
            z = _between(self, self.z, x, y)
            spots.append((x, y, z, turn + np.pi / 2 + rng.uniform(-0.3, 0.3), rng.uniform(*size)))
        self.things.append(Scatter("slab", spots))

    def bare(self, at, radius):
        """Trodden earth: no grass comes up through steps and floors."""
        d = self.along_xy(*at) + self.noise(2.0, 2, 57) * 0.3
        self.path_weight = np.maximum(self.path_weight, 1 - smooth(radius * 0.8, radius * 1.15, d))

    # --- what the ground is made of

    def slope(self):
        """Rise over run. Only for a regular grid."""
        gy, gx = np.gradient(self.z, self.y[:, 0], self.x[0])
        return np.hypot(gx, gy)

    def materials(self):
        """How much of each point is sand, grass, rock, path. Adds up to 1."""
        steep = self.slope()
        patchy = self.noise(5, 3, 91)
        rock = smooth(0.85, 1.25, steep + patchy * 0.25)
        if self.stone is not None:
            rock = np.maximum(rock, self.stone)
        sand = 1 - smooth(self.sand_top - 0.6, self.sand_top + 0.6, self.z + patchy * 0.45)
        # Straight where the ground stays a grid: between points half a metre apart the edge of a
        # path that fades along a curve comes out as a saw. The cove's borders are cut finer.
        path = (self.path_weight if self.paths_fade_straight else smooth(0.15, 0.85, self.path_weight)) * (1 - rock)
        sand = sand * (1 - rock) * (1 - path)
        grass = np.clip(1 - rock - sand - path, 0, 1)
        return np.stack([sand, grass, rock, path], -1)

    def openness(self):
        """1 out in the open, less in hollows and at the foot of cliffs.

        The reaches are metres, not squares: in squares, the coarse land far off took
        whole hillsides for hollows, and was darker than the fine land it joins."""
        out = np.ones_like(self.z)
        step = abs(self.x[0, 1] - self.x[0, 0])
        for reach, k in ((1, 0.34), (3, 0.16), (7, 0.07)):
            r = round(reach / step)
            if r:
                out -= np.clip((_blur(self.z, r) - self.z) * k, 0, 0.35)
        return np.clip(out, 0.25, 1)


def _blur(z, r):
    k = np.ones(2 * r + 1) / (2 * r + 1)
    for _ in range(2):
        for axis in (0, 1):
            pad = [(r, r) if a == axis else (0, 0) for a in (0, 1)]
            z = np.apply_along_axis(np.convolve, axis, np.pad(z, pad, mode="edge"), k, "valid")
    return z


class Scatter:
    """Where to put things: `land.scatter(...)` collects these for make_land."""

    def __init__(self, kind, spots):
        self.kind, self.spots = kind, spots


def _sample(land, field, x, y):
    j = np.clip(((x - land.x[0, 0]) / (land.x[0, 1] - land.x[0, 0])).round().astype(int), 0, land.x.shape[1] - 1)
    i = np.clip(((y - land.y[0, 0]) / (land.y[1, 0] - land.y[0, 0])).round().astype(int), 0, land.x.shape[0] - 1)
    return field[i, j]


def _between(land, field, x, y):
    """A field's value at a spot between the points."""
    step = land.x[0, 1] - land.x[0, 0]
    u, v = (x - land.x[0, 0]) / step, (y - land.y[0, 0]) / step
    j, i = int(u), int(v)
    fu, fv = u - j, v - i
    return float(mix(mix(field[i, j], field[i, j + 1], fu), mix(field[i + 1, j], field[i + 1, j + 1], fu), fv))


def scatter(land, kind, count, where, size=(0.8, 1.3), apart=1.0, sink=0.0, seed=0, clump=0.0):
    """Drop up to `count` things where the 0..1 field `where` allows, `apart` metres
    from each other. `clump` gathers them into groups. Returns [(x, y, z, turn, size)]."""
    if not land.near:
        return
    rng = np.random.default_rng(land.seed * 977 + seed)
    n = count * 40
    x = rng.uniform(land.x.min() + 1, land.x.max() - 1, n)
    y = rng.uniform(land.y.min() + 1, land.y.max() - 1, n)
    chance = _sample(land, np.broadcast_to(where, land.x.shape), x, y)
    if clump:
        chance = chance * smooth(clump - 0.25, clump + 0.1, fbm(x, y, 9, 2, seed + 500) * 0.5 + 0.5)
    ok = rng.uniform(0, 1, n) < chance
    kept = []
    for px, py in zip(x[ok], y[ok]):
        if len(kept) >= count:
            break
        if all((px - k[0]) ** 2 + (py - k[1]) ** 2 > apart**2 for k in kept):
            s = rng.uniform(*size)
            z = float(_sample(land, land.z, np.array(px), np.array(py)))
            kept.append((px, py, z - sink * s, rng.uniform(0, 2 * np.pi), s))
    land.things.append(Scatter(kind, kept))


def shift(land, kind, at, to, where, sink=0.0):
    """Move the one of `kind` that `scatter` put at `at` to `to`, because it stands in the way of
    something: its shape and all the others stay as they are. Stops the build if there is none
    there, or if `to` is no place for it."""
    if not land.near:
        return
    for group in [g for g in land.things if g.kind == kind]:
        for i, (x, y, _, turn, s) in enumerate(group.spots):
            if (x - at[0]) ** 2 + (y - at[1]) ** 2 < 0.5**2:
                px, py = np.array(float(to[0])), np.array(float(to[1]))
                if float(_sample(land, np.broadcast_to(where, land.x.shape), px, py)) < 0.5:
                    raise SystemExit(f"shift: {to} is no place for a {kind}")
                group.spots[i] = (float(px), float(py), float(_sample(land, land.z, px, py)) - sink * s, turn, s)
                return
    raise SystemExit(f"shift: no {kind} at {at}")


def family(land, of, kind, each, size=(0.2, 0.45), seed=0, where=1.0, least=0.0):
    """Small ones round the feet of big ones: up to `each` `kind` beside every
    `of` already scattered that is at least `least` in size."""
    if not land.near:
        return
    rng = np.random.default_rng(land.seed * 557 + seed)
    kept = []
    for group in [g for g in land.things if g.kind == of]:
        for x, y, z, turn, big in group.spots:
            if big < least:
                continue
            lean = rng.uniform(0, 2 * np.pi)
            for _ in range(rng.integers(0, each + 1)):
                # Mostly on one side, where the sea left them.
                a = lean + rng.normal(0, 0.9)
                r = big * rng.uniform(0.95, 1.7)
                px, py = np.array(x + r * np.cos(a)), np.array(y + r * np.sin(a))
                if rng.uniform() > float(_sample(land, np.broadcast_to(where, land.x.shape), px, py)):
                    continue
                s = big * rng.uniform(*size)
                kept.append((float(px), float(py), float(_sample(land, land.z, px, py)) - 0.22 * s, rng.uniform(0, 2 * np.pi), s))
    land.things.append(Scatter(kind, kept))


def skip(land, count):
    """Leave a gap in the numbering, which decides the shape of all that follows."""
    if land.near:
        land.things.append(Scatter("gap", [None] * count))


def crags(land, count, where, size=(0.7, 1.3), apart=1.6, seed=0):
    """Bedrock breaking out of steep ground, its face looking down the slope.
    Most of it comes where rock meets turf, which is the edge that shows."""
    if not land.near:
        return
    rng = np.random.default_rng(land.seed * 331 + seed)
    slope, step = land.slope(), land.x[0, 1] - land.x[0, 0]
    rock = land.materials()[..., 2]
    border = 4 * rock * (1 - rock)
    soft = _blur(land.z, 2)
    gy, gx = np.gradient(soft, step)
    n = count * 60
    x = rng.uniform(land.x.min() + 3, land.x.max() - 3, n)
    y = rng.uniform(land.y.min() + 3, land.y.max() - 3, n)
    want = _sample(land, where * np.clip(border + 0.30 * rock, 0, 1) * smooth(0.45, 0.8, slope), x, y)
    kept = []
    for px, py in zip(x[(ok := rng.uniform(0, 1, n) < want)], y[ok]):
        if len(kept) >= count:
            break
        s = rng.uniform(*size) if rng.random() < 0.75 else rng.uniform(size[0] * 0.6, size[0])
        if all((px - k[0]) ** 2 + (py - k[1]) ** 2 > (apart * (s + k[4]) / 2) ** 2 for k in kept):
            at = lambda f: float(_sample(land, f, np.array(px), np.array(py)))
            # The face, +y in the model, looks where the ground falls away.
            turn = np.arctan2(-at(gy), -at(gx)) - np.pi / 2 + rng.normal(0, 0.22)
            kept.append((px, py, at(land.z) - 0.10 * s, turn, s))
    land.things.append(Scatter("crag", kept))


Land.scatter = scatter
Land.skip = skip
Land.crags = crags
Land.family = family
Land.shift = shift


def forest(land, count, where, size=(5.0, 9.0), seed=0, clump=0.0, outside=60.0):
    """Distant woods: up to `count` rough trees on the far hills, all one mesh.
    `outside` is half the width of the near land, where real trees grow."""
    if land.near:
        return
    rng = np.random.default_rng(land.seed * 733 + seed)
    n = count * 30
    # More of them close by, where each one shows.
    far = outside + (np.abs(land.x).max() - outside - 5) * rng.uniform(0, 1, n) ** 1.9
    turn = rng.uniform(0, 2 * np.pi, n)
    x, y = far * np.cos(turn) * 1.25, far * np.sin(turn) * 1.25
    chance = _sample(land, np.broadcast_to(where, land.x.shape), x, y) * (np.maximum(abs(x), abs(y)) > outside + 8)  # nobody bumps into one that is not solid
    if clump:
        chance = chance * smooth(clump - 0.2, clump + 0.1, fbm(x, y, 38, 3, seed + 900) * 0.5 + 0.5)
    ok = np.flatnonzero(rng.uniform(0, 1, n) < chance)[:count]
    z = _sample(land, land.z, x[ok], y[ok])
    land.woods = np.stack([x[ok], y[ok], z, rng.uniform(*size, len(ok)), rng.uniform(0, 1, len(ok))], -1)


Land.forest = forest
Land.woods = None
