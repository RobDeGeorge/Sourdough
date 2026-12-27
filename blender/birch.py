"""Birches for land in tiles, after reference/birch. No Blender.

    python3 blender/birch.py look.png      draws them, plainly, beside each other

One to three slim stems, white but for the cracked black foot; fine branches
that rise, and twigs that hang from them with small leaves. y is up.
`gather_growth.py` puts them in growing.glb when an area's `strewn` asks for them."""

import sys

import numpy as np

MANY = 5
LEAVES = 5900  # to a tree, four triangles each
SHOOTS = 1500  # the finest twigs, one triangle each, most leaves hang on them
FAR_BARK = (0.27, 0.255, 0.23, 0.0)
DARK, LIGHT, SUNNY = np.array([0.040, 0.066, 0.018]), np.array([0.128, 0.180, 0.046]), np.array([0.215, 0.250, 0.070])


def unit(v):
    return v / np.maximum(np.linalg.norm(v, axis=-1, keepdims=True), 1e-9)


class Tree:
    def __init__(self):
        self.at, self.up, self.color, self.uv, self.faces, self.n = [], [], [], [], [], 0

    def add(self, at, up, color, uv, faces):
        for to, x in zip((self.at, self.up, self.color, self.uv, self.faces), (at, up, color, uv, np.asarray(faces) + self.n)):
            to.append(np.asarray(x, float))
        self.n += len(at)

    def parts(self):
        return [np.vstack(x) for x in (self.at, self.up, self.color, self.uv)] + [np.vstack(self.faces).astype(int)]


def sway(p):
    return np.clip(p[..., 1] / 9.0, 0, None) ** 2 * 0.40


def limb(wood, line, radii, sides, foot=0.0):
    """Bark. Colour: how stout, how much of the black foot, 1 for birch, sway. UVs in metres."""
    line, radii = np.asarray(line), np.asarray(radii)
    n = len(line)
    way = unit(np.gradient(line, axis=0))
    a = unit(np.cross(way[0], [0.31, 0.2, 0.93]))
    along = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(line, axis=0), axis=1))])
    turn = np.linspace(0, 2 * np.pi, sides + 1)
    at, up, color, uv = [], [], [], []
    for i in range(n):
        a = unit(a - way[i] * (a @ way[i]))
        b = np.cross(way[i], a)
        out = np.outer(np.cos(turn), a) + np.outer(np.sin(turn), b)
        black = foot * np.clip(1.25 - along[i] / 1.5, 0, 1)
        at.append(line[i] + out * radii[i])
        up.append(out)
        color.append(np.tile([min(1, radii[i] / 0.16), black, 1.0, float(sway(line[i]))], (sides + 1, 1)))
        uv.append(np.stack([turn * max(radii[0], 0.02), np.full(sides + 1, along[i])], 1))
    faces = [f for i in range(n - 1) for k in range(sides) for p in [i * (sides + 1) + k] for f in ((p, p + sides + 1, p + 1), (p + 1, p + sides + 1, p + sides + 2))]
    wood.add(np.vstack(at), np.vstack(up), np.vstack(color), np.vstack(uv), faces)


def wander(rng, start, way, long, steps, kink, pull):
    """A line that strays a little; `pull` bends it up, or down when negative."""
    out, way = [np.asarray(start, float)], unit(np.asarray(way, float))
    for i in range(steps):
        way = unit(way + rng.normal(0, kink, 3) + [0, pull * (i + 1) / steps, 0])
        out.append(out[-1] + way * long / steps)
    return np.array(out)


def birch(seed):
    rng = np.random.default_rng(seed)
    wood, leaf = Tree(), Tree()
    stems = [1, 2, 1, 3, 2][seed % 5]
    twigs = []
    round_to = rng.uniform(0, 6.28)
    for s in range(stems):
        turn = round_to + s * 6.28 / stems + rng.uniform(-0.4, 0.4)
        lean = rng.uniform(0.02, 0.07) if stems == 1 else rng.uniform(0.13, 0.24)
        tall = rng.uniform(8.2, 9.8) * (1 - 0.10 * s)
        stout = rng.uniform(0.082, 0.108) * (tall / 9) * (1 if stems == 1 else 0.82)
        out = np.array([np.cos(turn), 0, np.sin(turn)])
        line = wander(rng, out * (0 if stems == 1 else 0.13) + [0, -0.35, 0], out * lean + [0, 1, 0], tall + 0.35, 12, 0.055, 0.09)
        t = np.linspace(0, 1, 13)
        thick = stout * (1 - 0.90 * t**1.15) + stout * 0.55 * np.exp(-t * 26)
        limb(wood, line, thick, 9, foot=1.0)
        # Branches begin above a man's head and grow shorter to the top.
        count = int(rng.integers(30, 36) / (1 if stems == 1 else 1.45))
        spin = rng.uniform(0, 6.28)
        for i in range(count):
            k = 0.24 + 0.75 * (i + rng.uniform(0, 0.7)) / count
            spin += 2.4 + rng.normal(0, 0.35)
            j = k * 12
            at = line[int(j)] + (line[min(int(j) + 1, 12)] - line[int(j)]) * (j % 1)
            to = np.array([np.cos(spin), 0, np.sin(spin)])
            if stems > 1 and to @ out < -0.5 and rng.random() < 0.4:
                continue  # its neighbour takes the light there
            u = (k - 0.24) / 0.75
            # Widest a third of the way up the crown, a loose oval.
            long = tall * (0.115 + 0.20 * np.sin(np.pi * min(1.0, 0.22 + 0.78 * u) ** 0.85)) * rng.uniform(0.65, 1.25)
            b = wander(rng, at, to + [0, rng.uniform(0.8, 1.3) + 1.1 * k, 0], long, 5, 0.09, -0.10)
            r = max(0.008, min(thick[int(j)] * 0.34, 0.026))
            limb(wood, b, r * np.linspace(1, 0.35, 6), 3)
            for m in range(rng.integers(6, 9)):
                u = 0.22 + 0.78 * (m + rng.random()) / 8
                v = u * 5
                q = b[int(min(v, 4))] + (b[int(min(v, 4)) + 1] - b[int(min(v, 4))]) * (min(v, 5) - int(min(v, 4)))
                side = unit(to * rng.uniform(0.2, 1.0) + np.array([-to[2], 0, to[0]]) * rng.normal(0, 1.1) + [0, rng.uniform(-0.2, 0.7), 0])
                w = wander(rng, q, side, rng.uniform(0.55, 1.45) * (1.1 - 0.4 * k), 5, 0.12, -0.42 + 0.30 * k)
                twigs.append(w)
        # The leader ends in twigs like any branch.
        for m in range(9):
            j = 12 * (0.80 + 0.20 * m / 8)
            q = line[min(int(j), 11)] + (line[min(int(j), 11) + 1] - line[min(int(j), 11)]) * (j - min(int(j), 11))
            a = m * 2.4
            twigs.append(wander(rng, q, [np.cos(a) * 0.6, 1.0, np.sin(a) * 0.6], rng.uniform(0.35, 0.7), 5, 0.10, -0.15))
    # Twigs: a flat strip each, as fine as may be.
    for w in twigs:
        way = unit(np.gradient(w, axis=0))
        side = unit(np.cross(way, [0.3, 0.1, 1.0])) * np.linspace(0.0055, 0.0025, len(w))[:, None]
        n = len(w)
        wood.add(np.vstack([w - side, w + side]), np.tile([0, 1.0, 0], (2 * n, 1)), np.hstack([np.tile([0.02, 0.0, 1.0], (2 * n, 1)), np.tile(sway(w), 2)[:, None] + 0.02]),
                 np.zeros((2 * n, 2)), [f for i in range(0, n - 1) for f in ((i, i + 1, i + n), (i + 1, i + n + 1, i + n))])

    # Leaves, more towards the ends, broad below and drawn out to a tip, folded along the middle, hanging from their stalks.
    w = np.array(twigs)
    # Some twigs are bare and some are full, so the sky shows through in places.
    full = rng.gamma(4.0, 1.0, len(w))
    which = rng.choice(len(w), LEAVES, p=full / full.sum())
    v = (0.10 + 0.90 * rng.random(LEAVES) ** 0.75) * 4.999
    i = v.astype(int)
    root = w[which, i] + (w[which, i + 1] - w[which, i]) * (v - i)[:, None]
    # Two leaves in three on fine shoots that hang from the twigs. Before, they hung as far out with nothing to hold them.
    which_s, v_s = rng.choice(len(w), SHOOTS, p=full / full.sum()), (0.12 + 0.88 * rng.random(SHOOTS) ** 0.8) * 4.999
    i_s = v_s.astype(int)
    foot = w[which_s, i_s] + (w[which_s, i_s + 1] - w[which_s, i_s]) * (v_s - i_s)[:, None]
    hang = unit(rng.normal(0, 0.75, (SHOOTS, 3)) + [0, -0.75, 0]) * rng.uniform(0.09, 0.27, SHOOTS)[:, None]
    thin = unit(np.cross(hang, rng.normal(size=(SHOOTS, 3)))) * 0.0018
    three = np.stack([foot - thin, foot + thin, foot + hang], 1)
    wood.add(three.reshape(-1, 3), np.tile([0, 1.0, 0], (SHOOTS * 3, 1)), np.hstack([np.tile([0.02, 0.0, 1.0], (SHOOTS * 3, 1)), np.repeat(sway(foot), 3)[:, None] + 0.04]),
             np.zeros((SHOOTS * 3, 2)), np.arange(SHOOTS * 3).reshape(-1, 3))
    held, k = rng.random(LEAVES) < 0.67, rng.integers(0, SHOOTS, LEAVES)
    root = np.where(held[:, None], foot[k] + hang[k] * rng.uniform(0.3, 1.0, LEAVES)[:, None], root)
    away = unit(np.stack([rng.normal(size=LEAVES), rng.normal(-0.55, 0.5, LEAVES), rng.normal(size=LEAVES)], 1))
    root = root + away * rng.uniform(0.0, 0.012, LEAVES)[:, None]
    long = rng.uniform(0.066, 0.108, LEAVES)[:, None]  # with the stalk, which is the first quarter
    tip = unit(away + [0, -0.45, 0])
    flat = unit(np.cross(tip, unit(rng.normal(size=(LEAVES, 3)))))
    face = np.cross(tip, flat)
    # Foot, the two broad sides, the two where it narrows, and the tip, bent back a little.
    def side(up, out, fold):
        return [root + tip * long * up + face * long * fold + flat * long * out * s for s in (-1, 1)]
    six = np.stack([root, *side(0.42, 0.31, 0.12), *side(0.68, 0.19, 0.05), root + tip * long - face * long * 0.10], 1)
    heart = np.array([np.median(root[:, 0]), np.percentile(root[:, 1], 40), np.median(root[:, 2])])
    reach = np.percentile(np.abs(root - heart), 95, axis=0)
    off = (root - heart) / reach
    out = np.clip(np.linalg.norm(off, axis=1), 0, 1.3) / 1.3
    # The outside and the top see the sky; no two leaves are quite alike.
    sun = np.clip(0.12 + 0.55 * out**1.5 + 0.25 * np.clip(off[:, 1], -1, 1) + rng.normal(0, 0.13, LEAVES), 0, 1)[:, None]
    tone = DARK + (LIGHT - DARK) * np.clip(sun * 1.5, 0, 1) + (SUNNY - LIGHT) * np.clip(sun * 2.2 - 1.2, 0, 1)
    tone = tone * np.exp(rng.normal(0, 0.10, (LEAVES, 1)))
    yellow = rng.random(LEAVES) < 0.025
    tone[yellow] = [0.33, 0.25, 0.045]
    # Lit as the crown is, with a little of the leaf's own way.
    up = unit(unit(off + [0, 0.35, 0]) * 1.0 + face * np.sign((face * off).sum(1))[:, None] * 0.55)
    bright = np.array([0.80, 0.90, 1.0, 1.0, 1.10, 1.22])
    color = np.concatenate([tone[:, None] * bright[None, :, None], (sway(root)[:, None] + np.array([0.05, 0.08, 0.08, 0.11, 0.11, 0.14]))[..., None]], 2)
    first = np.arange(LEAVES)[:, None] * 6
    leaf.add(six.reshape(-1, 3), np.repeat(up, 6, 0), color.reshape(-1, 4), np.zeros((LEAVES * 6, 2)), np.vstack([first + f for f in ([0, 1, 2], [1, 3, 2], [2, 3, 4], [3, 5, 4])]))
    return {"Leaf_Birch": leaf.parts(), "Bark": wood.parts()}


def look(path, trees, wide=420, high=640, tall=10.6):
    """Plain picture: flat triangles, far ones first."""
    from PIL import Image, ImageDraw
    k = 3
    im = Image.new("RGB", (wide * len(trees) * k, high * k), (196, 208, 220))
    d = ImageDraw.Draw(im)
    px = high * k / tall
    sun = unit(np.array([-0.55, 0.65, 0.5]))
    for t, parts in enumerate(trees):
        all_ = []
        for name, (at, up, color, uv, faces) in parts.items():
            c = color[faces].mean(1)
            if name == "Bark":
                pale = np.clip(c[:, 0] * 6 - 0.6, 0, 1)[:, None] * (1 - c[:, 1:2] * 0.8)
                rgb = np.array([0.075, 0.045, 0.036]) * (1 - pale) + np.array([0.56, 0.54, 0.50]) * pale
            else:
                rgb = c[:, :3]
            lit = 0.55 + 0.95 * np.clip(up[faces].mean(1) @ sun, 0, 1)
            p = at[faces]
            all_.append((p, np.clip(rgb * lit[:, None], 0, 1) ** (1 / 2.2)))
        p, rgb = np.concatenate([a[0] for a in all_]), np.concatenate([a[1] for a in all_])
        for i in np.argsort(p[:, :, 2].mean(1)):
            d.polygon([((t + 0.5) * wide * k + q[0] * px, high * k * 0.97 - q[1] * px) for q in p[i]], fill=tuple(int(v * 255) for v in rgb[i]))
    im.resize((wide * len(trees), high), Image.LANCZOS).save(path)


if __name__ == "__main__":
    trees = [birch(k) for k in range(MANY)]
    for t in trees:
        print({k: len(v[4]) for k, v in t.items()}, "top %.1f" % t["Leaf_Birch"][0][:, 1].max())
    look(sys.argv[1], trees)
