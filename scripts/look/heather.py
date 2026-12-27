#!/usr/bin/env python3
"""Heather from its recipe, drawn plainly beside the photographs, without the game:
python3 scripts/look/heather.py out.jpg

A bush is a low cushion: wands fan out from a small foot and turn up to the light, green
below, a spike of bells above, some spent and brown. Inside a dark mound closes it, so few
wands do. y is up."""
import json, os, sys
import numpy as np
from PIL import Image
sys.path.insert(0, os.path.dirname(__file__))
from hawthorn import look, unit

R = json.load(open("assets/recipes/heather.json"))
C = {k: np.array(R[k]) for k in ("green_dark", "green", "stem", "flower_dark", "flower", "flower_pale", "brown")}


def bush(seed, simple):
    rng = np.random.default_rng(seed)
    tall = R["tall"][0] + R["tall"][1] * rng.random()
    wide = (R["wide"][0] + R["wide"][1] * rng.random()) / 2 * (0.7 + 0.6 * (tall - R["tall"][0]) / R["tall"][1])
    lobes = rng.uniform(0, 6.28, 3)
    # Some bushes hardly flower, the others most of all at the top.
    full = rng.uniform(0.08, 0.3) if rng.random() < R["barren"] else rng.uniform(0.75, 1.0)
    # Seen from above it is no circle, and one side has grown higher.
    edge = lambda a: wide * (1 + 0.16 * np.sin(a * 2 + lobes[0]) + 0.12 * np.sin(a * 3 + lobes[1]) + 0.08 * np.sin(a * 5 + lobes[2]))

    def skin(a, low, f=1.0):
        """A place on the cushion, round the foot by `a`, and by `low` from its top (0) to the ground (1)."""
        t = low * 1.62
        h = tall * (1 + 0.10 * np.sin(a + lobes[1]) * low + 0.09 * np.sin(a * 3 + low * 4 + lobes[2]))
        return np.array([np.cos(a) * edge(a) * np.sin(t) ** 0.85 * f, max(np.cos(t), 0) ** 0.8 * h * f, np.sin(a) * edge(a) * np.sin(t) ** 0.85 * f])

    tri, nor, col = [], [], []

    def put(a, b, c, n, x):
        tri.append([a, b, c]); nor.append(n); col.append(x)

    # The mound within: dark, and never seen as a shape of its own.
    sides, rings = [(9, 4), (7, 3), (6, 3)][simple]
    m = R["mound"]
    net = [[skin((k + 0.5 * (q % 2)) * 6.2832 / sides, q / (rings - 1), m * rng.uniform(0.88, 1.06)) for k in range(sides)] for q in range(1, rings)]
    top = np.array([0, tall * m, 0])
    tint = [0.0, 0.16, 0.30][simple] * full
    tone = lambda y: (C["green_dark"] * (1 - tint) + C["flower"] * tint * y / tall) * (0.55 + 0.9 * y / tall)
    for k in range(sides):
        a, b = net[0][k], net[0][(k + 1) % sides]
        put(a, top, b, unit((a + b) * [1, 0, 1] + [0, tall * 2, 0]), tone(tall * m))
        for q in range(rings - 2):
            a, b, c, d = net[q][k], net[q][(k + 1) % sides], net[q + 1][k], net[q + 1][(k + 1) % sides]
            n = unit((a + b) * [1, 0.7, 1])
            put(a, b, c, n, tone(a[1])); put(b, d, c, n, tone((b[1] + d[1]) / 2))
    many, thick = R["wands"][simple], R["thick"][simple]
    shade = rng.random()
    # Sprigs without number, dull and broad, between the mound and the spikes: they are what fills it.
    bunch = R["sprigs"][simple]
    for i in range(bunch):
        low = np.arccos(1 - 0.97 * (i + rng.random()) / bunch) / 1.62
        a = i * 2.39996 + rng.normal(0, 0.3)
        out = unit(skin(a, low) * [1, 0.8, 1] + [0, 1e-3, 0])
        tip = skin(a, low, rng.uniform(0.74, 0.97)); tip[1] += 0.02
        way = unit(out * 0.7 + [0, 0.8, 0] + rng.normal(0, 0.22, 3))
        side = unit(np.cross(way, out + rng.normal(0, 0.5, 3)))
        size = R["sprig"][simple] * rng.uniform(0.6, 1.3)
        foot = tip - way * size * 2.6
        foot[1] = max(foot[1], 0.0)
        light = np.clip(0.15 + 0.75 * tip[1] / tall + rng.normal(0, 0.16), 0, 1)
        x = C["green_dark"] + (C["green"] - C["green_dark"]) * light
        # Far off the sprigs carry the flowers' colour too.
        bloom = [0.10, 0.34, 0.50][simple] * full * rng.uniform(0.3, 1.6) * light
        x = x * (1 - bloom) + C["flower"] * bloom
        put(foot - side * size * 0.45, tip + side * size * rng.uniform(-0.3, 0.3), foot + side * size * 0.45, unit(out + [0, 0.6, 0]), x)
    for i in range(many):
        # Evenly spread over the cushion and none in line: the sunflower's way, shaken.
        low = np.arccos(1 - 0.93 * (i + rng.random()) / many) / 1.62
        a = i * 2.39996 + rng.normal(0, 0.25)
        out = unit(skin(a, low) * [1, 0.8, 1] + [0, 1e-3, 0])
        r = np.hypot(out[0], out[2])
        tip = skin(a, low, rng.uniform(0.90, 1.14))
        way = unit(out * 0.75 + [0, 0.85, 0] + rng.normal(0, 0.13, 3))
        long = tall * rng.uniform(0.34, 0.52)
        tip[1] = max(tip[1], long * way[1] * 0.75)
        foot = tip - way * long
        foot[1] = max(foot[1], 0.0)
        side = unit(np.cross(way, rng.normal(size=3)))
        light = np.clip(0.45 + 0.55 * (tip[1] / tall) + rng.normal(0, 0.12), 0, 1.15)
        n = unit(out * r * 0.8 + [0, 0.8, 0] + rng.normal(0, 0.2, 3))
        leafy = C["green_dark"] + (C["green"] - C["green_dark"]) * light * rng.uniform(0.7, 1.1)
        if rng.random() > R["flowering"] * full * np.clip(0.35 + 0.95 * tip[1] / tall, 0, 1):
            put(foot - side * thick * 0.6, tip, foot + side * thick * 0.6, n, leafy)
            continue
        spike = long * (R["spike"][0] + R["spike"][1] * rng.random()) * 1.25
        start = tip - way * spike
        put(foot - side * thick * 0.55, start + way * spike * 0.35, foot + side * thick * 0.55, n, leafy)
        x = rng.random()
        tone = C["flower_dark"] + (C["flower"] - C["flower_dark"]) * np.clip(light * 0.9 + shade * 0.2, 0, 1)
        if x < R["spent"]:
            tone = tone * 0.35 + C["brown"] * 0.65
        elif x > 0.80:
            tone = tone * 0.5 + C["flower_pale"] * 0.5 * light
        bells = R["bells"][simple]
        if bells:
            # The far bells as one dark spindle, the near ones each by itself.
            w = thick * rng.uniform(0.7, 1.1)
            mid = start + way * spike * 0.35
            put(start, mid - side * w, mid + side * w, n, tone * 0.60); put(mid - side * w, tip, mid + side * w, n, tone * 0.78)
            b = np.cross(way, side)
            for k in range(bells):
                t = (k + rng.uniform(0.2, 0.8)) / bells
                g = k * 2.4 + x * 6
                o = side * np.cos(g) + b * np.sin(g)
                s = R["bell"] * (1.15 - 0.55 * t) * rng.uniform(0.8, 1.2)
                p = start + way * spike * t
                q = unit(np.cross(o, way))
                put(p, p + o * s * 1.15 + q * s * 0.62 - way * s * 0.25, p + o * s * 0.95 - q * s * 0.62 + way * s * 0.55, unit(n + o * 0.5), tone * rng.uniform(0.75, 1.25))
        else:
            w = thick * rng.uniform(0.8, 1.2)
            mid = start + way * spike * 0.38
            put(start, mid - side * w, mid + side * w, n, tone * 0.85); put(mid - side * w, tip, mid + side * w, n, tone * 1.08)
    return np.array(tri), np.array(nor), np.clip(np.array(col), 0, 1), 0


if __name__ == "__main__":
    K, W, H = 2, 1640, 1290
    im = Image.new("RGB", (W * K, H * K), (150, 158, 108))
    for k, s in enumerate((4, 9, 17, 23)):
        g = [bush(s, simple) for simple in range(3)]
        print("bush", k, "tall %.2f wide %.2f" % tuple(np.ptp(g[0][0][:, :, i]) for i in (1, 0)), "triangles", [len(x[0]) for x in g])
        if k == 0:
            look(im, (0, 0, 820 * K, 545 * K), g[0], 0.3, 0.56)
            for q in range(3):
                look(im, (q * 547 * K, 890 * K, (q + 1) * 547 * K, 1270 * K), g[q], 1.9, 0.62)
        else:
            look(im, ((k - 1) * 547 * K, 545 * K, k * 547 * K, 890 * K), g[0], 0.0, 0.62)
    # A patch of them as one meets it some steps away, beside the heather under the hawthorn.
    rng = np.random.default_rng(5)
    patch = Image.new("RGB", (820 * K, 430 * K), (128, 142, 82))
    spots = sorted(((rng.uniform(0, 1), rng.uniform(0, 1), int(rng.integers(1000))) for _ in range(26)), key=lambda q: q[1])
    for x, y, s in spots:
        size = 120 + 150 * y
        cx, cy = 820 * x, 60 + 350 * y
        look(patch, tuple(int(v * K) for v in (cx - size, cy - size, cx + size, cy + size * 0.05)), bush(s, 0 if y > 0.6 else 1), s, 1.25)
    im = im.resize((W, H), Image.LANCZOS)
    ph = Image.open("reference/heather/02.jpg").convert("RGB"); ph.thumbnail((820, 545)); im.paste(ph, (820, 0))
    all_ = Image.new("RGB", (W, H + 430)); all_.paste(im, (0, 0)); all_.paste(patch.resize((820, 430), Image.LANCZOS), (0, H))
    ph = Image.open("reference/hawthorn/02.jpg").convert("RGB"); w, h = ph.size
    all_.paste(ph.crop((0, int(h * 0.52), int(w * 0.70), h)).resize((820, 430), Image.LANCZOS), (820, H))
    all_.save(sys.argv[1], quality=90)
