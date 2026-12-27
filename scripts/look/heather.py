#!/usr/bin/env python3
"""Heather from its recipe, drawn plainly beside the photographs, without the game:
python3 scripts/look/heather.py out.jpg [--game]

A bush is a low round cushion, coloured as its sprigs are, and short sprigs stand all over
it, pointing away from its surface, so they all end near one outline: green below, a spike of
bells above, some spent and brown. y is up."""
import json, os, sys
import numpy as np
from PIL import Image
sys.path.insert(0, os.path.dirname(__file__))
from hawthorn import look, unit

R = json.load(open("assets/recipes/heather.json"))
C = {k: np.array(R[k]) for k in ("green_dark", "green", "flower_dark", "flower", "flower_pale", "brown")}


def bush(seed, simple):
    rng = np.random.default_rng(seed)
    grown = rng.random()
    tall = R["tall"][0] + R["tall"][1] * grown
    wide = (R["wide"][0] + R["wide"][1] * (0.6 * grown + 0.4 * rng.random())) / 2
    lobes = rng.uniform(0, 6.28, 5)
    # Some bushes hardly flower, the others most of all at the top.
    full = rng.uniform(0.08, 0.3) if rng.random() < R["barren"] else rng.uniform(0.75, 1.0)
    mix = lambda a, b, t: a + (b - a) * t

    def skin(a, low, f=1.0):
        """A place on the cushion, round it by `a` and by `low` from its top (0) to where it tucks in at the ground (1)."""
        t = low * 2.05
        out = wide * (1 + 0.13 * np.sin(a * 2 + lobes[0]) + 0.09 * np.sin(a * 3 + lobes[1]))
        lump = 1 + 0.055 * np.sin(a * 4 + t * 3 + lobes[2]) * np.sin(t) + 0.05 * np.sin(a * 7 - t * 5 + lobes[3]) * np.sin(t)
        lean = 1 + 0.10 * np.sin(a + lobes[4]) * np.sin(t)
        r = out * np.sin(t) * lump * f
        return np.array([np.cos(a) * r, max(tall * (0.34 + 0.66 * np.cos(t) * f * lean) * lump, 0.0), np.sin(a) * r])

    def outward(a, low):
        e = 0.02
        n = np.cross(skin(a, low + e) - skin(a, low), skin(a + e, max(low, 0.02)) - skin(a, max(low, 0.02)))
        n = unit(n + [0, 1e-6, 0])
        return n if n @ (skin(a, low) - [0, tall * 0.3, 0]) > 0 else -n

    def tone(y, bloom):
        """What the sprigs come to together at this height."""
        light = np.clip(0.25 + 0.75 * y / tall, 0, 1)
        green = mix(C["green_dark"], C["green"], light)
        return mix(green, mix(C["flower_dark"], C["flower"], light), bloom * full * light)

    tri, nor, col, count = [], [], [], [0]

    def put(p, n, x, cut):
        """One triangle with a normal and a colour at each corner. The game shades between them; here it is cut up for that."""
        p, n, x = np.array(p), np.array(n), np.array(x)
        count[0] += 1
        for i in range(cut):
            for j in range(cut - i):
                for flip in (0, 1)[:1 if i + j == cut - 1 else 2]:
                    ij = np.array([(i, j), (i + 1, j), (i, j + 1)] if not flip else [(i + 1, j), (i + 1, j + 1), (i, j + 1)]) / cut
                    w = np.column_stack([1 - ij.sum(1), ij])
                    m = w.mean(0)
                    tri.append(w @ p); nor.append(unit(m @ n)); col.append(m @ x)

    # The cushion itself: nearly as large as the bush and of its colour, so a gap shows heather.
    sides, rings, bloom = R["sides"][simple], R["rings"][simple], R["bloom"][simple]
    def spot(a, low):
        at = skin(a, low, R["core"] * rng.uniform(0.96, 1.04) * (1 - 0.08 * max(low - 0.6, 0) / 0.4))
        return at, outward(a, low), tone(at[1], bloom * rng.uniform(0.3, 1.5)) * rng.uniform(0.42, 0.92)

    # Every other ring is turned by half a side, so the edges run zigzag and never upright.
    net = [[spot((k + 0.5 * (q % 2)) * 6.2832 / sides, q / rings) for k in range(sides)] for q in range(1, rings + 1)]
    top = spot(0, 0)
    patch = lambda *corners: put(*zip(*corners), 4)
    for k in range(sides):
        patch(net[0][k], top, net[0][(k + 1) % sides])
        for q in range(rings - 1):
            a, b, c, d = net[q][k], net[q][(k + 1) % sides], net[q + 1][k], net[q + 1][(k + 1) % sides]
            if q % 2 == 0:
                patch(a, c, d); patch(a, d, b)
            else:
                patch(a, c, b); patch(b, c, d)

    # Short sprigs lying up along it like thatch, away from its surface and to the light, each one triangle: green at
    # the foot, widest in the middle of the spike, pale at the tip.
    many, thick, reach = R["sprigs"][simple], R["thick"][simple], R["long"][simple]
    for i in range(many):
        low = np.arccos(1 - 1.42 * ((i + rng.random()) / many) ** R["low"]) / 2.05
        a = i * 2.39996 + rng.normal(0, 0.2)
        n = outward(a, low)
        along = np.array([0, 1, 0]) - n * n[1]
        way = unit(n * R["out"] + along * R["up"] + rng.normal(0, 0.17, 3))
        long = reach * rng.uniform(0.7, 1.25)
        foot = skin(a, low, R["core"] * 0.96)
        tip = foot + way * long
        if tip[1] < 0.01:
            continue
        side = unit(np.cross(way, n + rng.normal(0, 0.7, 3)))
        w = thick * rng.uniform(0.75, 1.25)
        light = np.clip(0.25 + 0.75 * tip[1] / tall + rng.normal(0, 0.13), 0, 1.1)
        lit = unit(n + rng.normal(0, 0.25, 3))
        green = mix(C["green_dark"], C["green"], light) * rng.uniform(0.8, 1.2)
        flowers = rng.random() < R["flowering"] * full * np.clip(0.45 + 0.8 * tip[1] / tall, 0, 1)
        x = rng.random()
        petal = mix(C["flower_dark"], C["flower"], light)
        petal = mix(petal, C["brown"], 0.65) if x < R["spent"] else mix(petal, C["flower_pale"], 0.5 * light) if x > 0.8 else petal
        belly = foot + way * long * rng.uniform(0.35, 0.6) + side * w * 2
        if flowers:
            put([foot, belly, tip], [lit] * 3, [green * 0.7, petal * rng.uniform(0.8, 1.05), petal * rng.uniform(0.95, 1.2)], 3)
        else:
            put([foot, belly, tip], [lit] * 3, [green * 0.6, green, green * 1.25], 3)
    return np.array(tri), np.array(nor), np.clip(np.array(col), 0, 1), count[0]


def from_game(path="target/heather.json"):
    """The first drift as the game grows it, near, further and far: `drawn_to_a_file` in heather.rs writes it."""
    out = []
    for at, nor, col, idx in json.load(open(path)):
        at, nor, col, idx = np.array(at), np.array(nor), np.array(col)[:, :3], np.array(idx).reshape(-1, 3)
        # Halved twice, since `look` paints a triangle in one colour.
        p, n, c = at[idx], nor[idx], col[idx]
        for _ in range(2):
            cut = lambda v: np.concatenate([np.stack([v[:, a], (v[:, a] + v[:, b]) / 2, (v[:, a] + v[:, d]) / 2], 1) for a, b, d in ((0, 1, 2), (1, 2, 0), (2, 0, 1))] + [np.stack([(v[:, 0] + v[:, 1]) / 2, (v[:, 1] + v[:, 2]) / 2, (v[:, 2] + v[:, 0]) / 2], 1)])
            p, n, c = cut(p), cut(n), cut(c)
        n = n.mean(1)
        out.append((p, n / np.maximum(np.linalg.norm(n, axis=1), 1e-9)[:, None], c.mean(1), len(idx)))
    return out


if __name__ == "__main__" and "--game" in sys.argv:
    K = 2
    im = Image.new("RGB", (1640 * K, 1400 * K), (128, 142, 82))
    for k, g in enumerate(from_game()):
        print("triangles", g[3])
        look(im, (0, k * 466 * K, 1640 * K, (k + 1) * 466 * K), g, 0.5, 1.35)
    im = im.resize((1640, 1400), Image.LANCZOS)
    for y, name in ((0, "heather/02"), (466, "heather/01")):
        ph = Image.open(f"reference/{name}.jpg").convert("RGB"); ph.thumbnail((470, 330)); im.paste(ph, (1640 - ph.width, y))
    im.save(sys.argv[1], quality=90)
elif __name__ == "__main__":
    K, W, H = 2, 1640, 1290
    im = Image.new("RGB", (W * K, H * K), (150, 158, 108))
    for k, s in enumerate((9, 4, 17, 30)):
        g = [bush(s, simple) for simple in range(3)]
        print("bush", k, "tall %.2f wide %.2f" % tuple(np.ptp(g[0][0][:, :, i]) for i in (1, 0)), "triangles", [x[3] for x in g])
        if k == 0:
            look(im, (0, 0, 820 * K, 545 * K), g[0], 0.3, 0.68)
            for q in range(3):
                look(im, (q * 547 * K, 890 * K, (q + 1) * 547 * K, 1270 * K), g[q], 1.9, 0.68)
        else:
            look(im, ((k - 1) * 547 * K, 545 * K, k * 547 * K, 890 * K), g[0], 0.0, 0.68)
    # A patch of them as one meets it some steps away, beside the heather under the hawthorn.
    rng = np.random.default_rng(5)
    patch = Image.new("RGB", (820 * K, 430 * K), (128, 142, 82))
    spots = sorted(((rng.uniform(0, 1), rng.uniform(0, 1), int(rng.integers(1000))) for _ in range(26)), key=lambda q: q[1])
    for x, y, s in spots:
        size = 120 + 150 * y
        cx, cy = 820 * x, 60 + 350 * y
        look(patch, tuple(int(v * K) for v in (cx - size, cy - size, cx + size, cy + size * 0.05)), bush(s, 0 if y > 0.6 else 1), s, 1.25)
    # The simpler two once more, at the size one sees them at from 12 and from 30 metres.
    for q, far in ((1, 12), (2, 30)):
        px = 0.68 * 1080 / far * K
        x, y = int(1150 + 547 * (q - 1) - 547 * (q - 1) * 0.35) * K, 880 * K
        for n in range(3):
            look(im, (int(x + n * px * 1.3), int(y - px), int(x + n * px * 1.3 + px * 1.6), y), bush(40 + n, q), n, 0.68)
    im = im.resize((W, H), Image.LANCZOS)
    ph = Image.open("reference/heather/02.jpg").convert("RGB"); ph.thumbnail((820, 545)); im.paste(ph, (820, 0))
    all_ = Image.new("RGB", (W, H + 430)); all_.paste(im, (0, 0)); all_.paste(patch.resize((820, 430), Image.LANCZOS), (0, H))
    ph = Image.open("reference/hawthorn/02.jpg").convert("RGB"); w, h = ph.size
    all_.paste(ph.crop((0, int(h * 0.52), int(w * 0.70), h)).resize((820, 430), Image.LANCZOS), (820, H))
    all_.save(sys.argv[1], quality=90)
