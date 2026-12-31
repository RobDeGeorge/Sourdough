"""Note 136: what the spell book and its desk are painted with, one picture for all of it (blender/spell_book.py lays it on).

    python3 blender/spell_book_paint.py <out.png>

Old paper, brown ink in a script that is nobody's, leather, oak. All drawn here."""
import sys
import numpy as np
from PIL import Image, ImageDraw, ImageFilter

S = 1024
rng = np.random.default_rng(136)
# x, y, wide, high in dots: spell_book.py has the same.
LEFT, RIGHT, EDGE, RIBBON, LEATHER, WOOD = (0, 0, 384, 544), (384, 0, 384, 544), (768, 0, 256, 272), (768, 272, 256, 272), (0, 544, 512, 480), (512, 544, 512, 480)
DOTS = 384 / 0.164  # to a metre of page


def clouds(w, h, cells, stretch=(1, 1)):
    """Soft noise from 0 to 1, in several sizes."""
    out, much = np.zeros((h, w)), 0
    for k in range(5):
        n = (max(2, int(cells * 2**k * h / w / stretch[1]) + 2), max(2, int(cells * 2**k / stretch[0]) + 2))
        a = Image.fromarray(rng.random(n).astype("f4")).resize((w, h), Image.BICUBIC)
        out += np.asarray(a) * 0.55**k
        much += 0.55**k
    return np.clip(out / much, 0, 1)


def soft(a, b, x):
    t = np.clip((x - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


def glyph(d, x, y, high, ink, wide=2.2):
    """One letter of a script that is nobody's: two or three strokes of a pen."""
    for _ in range(rng.integers(2, 4)):
        a, b = rng.random(2) * [0.6, 1], rng.random(2) * [0.6, 1]
        m = (a + b) / 2 + (rng.random(2) - 0.5) * [0.7, 0.9]
        t = np.linspace(0, 1, 12)[:, None]
        p = (1 - t) ** 2 * a + 2 * t * (1 - t) * m + t * t * b
        d.line([(x + q[0] * high, y - q[1] * high) for q in p], fill=ink, width=max(1, int(wide)), joint="curve")
    if rng.random() < 0.2:
        d.ellipse([x + high * 0.2, y - high * 1.35, x + high * 0.34, y - high * 1.2], fill=ink)


def written(d, x0, x1, y, high, k):
    """A line of it: words, with a hand that is never quite level."""
    x, tilt = x0 + rng.random() * 4 * k, (rng.random() - 0.5) * 0.014
    while x < x1 - high:
        for _ in range(rng.integers(2, 7)):
            if x > x1 - high * 0.6:
                break
            glyph(d, x, y + (x - x0) * tilt + (rng.random() - 0.5) * high * 0.12, high * (1.35 if rng.random() < 0.12 else 0.85), int(150 + 80 * rng.random()), k * 0.62)
            x += high * (0.52 + 0.22 * rng.random())
        x += high * 0.65


def ring(d, c, r, wide, ink=220):
    d.ellipse([c[0] - r, c[1] - r, c[0] + r, c[1] + r], outline=ink, width=max(1, int(wide)))


def page(w, h, right):
    k = 4  # drawn large, then made smaller
    ink = Image.new("L", (w * k, h * k), 0)
    d = ImageDraw.Draw(ink)
    m = DOTS * k
    spine = 0 if right else w * k
    at = lambda x, y: (spine + (x if right else -x) * m, (h / 2) * k - y * m)  # metres from the spine and from the middle
    near, far = at(0.020, 0)[0], at(0.150, 0)[0]
    x0, x1 = min(near, far), max(near, far)
    if right:
        c = at(0.086, 0.0)
        for r, wide in [(0.0665, 5), (0.0690, 2), (0.0775, 3)]:
            ring(d, c, r * m, wide * k / 4)
        for i in range(48):
            a = i / 48 * 2 * np.pi
            r0, r1 = (0.0690, 0.0705 if i % 4 else 0.0775)
            d.line([(c[0] + np.cos(a) * r0 * m, c[1] + np.sin(a) * r0 * m), (c[0] + np.cos(a) * r1 * m, c[1] + np.sin(a) * r1 * m)], fill=200, width=k)
        for i in range(12):  # a letter in every field of the ring
            a = (i + 0.5) / 12 * 2 * np.pi
            for off in (-0.09, 0.09):
                glyph(d, c[0] + np.cos(a + off) * 0.0735 * m - 0.0016 * m, c[1] + np.sin(a + off) * 0.0735 * m + 0.0020 * m, 0.0040 * m, 210, k * 0.7)
        for sx, sy in [(-1, 1), (1, 1), (-1, -1), (1, -1)]:  # little moons in the corners
            q = (c[0] + sx * 0.058 * m, c[1] - sy * 0.0640 * m)
            ring(d, q, 0.0055 * m, 2 * k / 4 + 1)
            d.chord([q[0] - 0.0055 * m, q[1] - 0.0055 * m, q[0] + 0.0055 * m, q[1] + 0.0055 * m], 90 if sx > 0 else 270, 270 if sx > 0 else 90, fill=190)
        for y in (0.100, 0.0905):
            written(d, x0, x1, at(0, y)[1], 0.0046 * m, k)
        for y in (-0.089, -0.098, -0.107):
            written(d, x0, x1 - (0.05 * m if y < -0.1 else 0), at(0, y)[1], 0.0046 * m, k)
    else:
        glyph(d, x0, at(0, 0.084)[1], 0.020 * m, 230, k * 2.2)
        glyph(d, x0 + 2 * k, at(0, 0.084)[1], 0.020 * m, 230, k * 1.4)
        d.rectangle([x0 - 0.003 * m, at(0, 0.107)[1], x0 + 0.017 * m, at(0, 0.081)[1]], outline=190, width=k)
        for i, y in enumerate(np.arange(0.101, -0.022, -0.0092)):
            written(d, x0 + (0.022 * m if i < 3 else 0), x1 - (0.045 * m if y < -0.013 else 0), at(0, y)[1], 0.0046 * m, k)
        # The paths of the two moons, as somebody worked them out.
        c = at(0.085, -0.066)
        for r, squash in [(0.036, 0.5), (0.027, 0.5), (0.012, 1.0)]:
            d.ellipse([c[0] - r * m, c[1] - r * squash * m, c[0] + r * m, c[1] + r * squash * m], outline=210, width=k)
        for r, a, big in [(0.036, 0.7, 0.0042), (0.027, 3.6, 0.0030)]:
            q = (c[0] + np.cos(a) * r * m, c[1] - np.sin(a) * r * 0.5 * m)
            d.ellipse([q[0] - big * m, q[1] - big * m, q[0] + big * m, q[1] + big * m], fill=215)
        for i in range(16):
            a = i / 16 * 2 * np.pi
            d.line([(c[0] + np.cos(a) * 0.013 * m, c[1] + np.sin(a) * 0.013 * m), (c[0] + np.cos(a) * (0.016 if i % 2 else 0.019) * m, c[1] + np.sin(a) * (0.016 if i % 2 else 0.019) * m)], fill=200, width=k)
        for y in (-0.095, -0.104):
            written(d, x0 + 0.02 * m, x1 - 0.02 * m, at(0, y)[1], 0.0040 * m, k)
    ink = np.asarray(ink.filter(ImageFilter.GaussianBlur(k * 0.35)).resize((w, h), Image.LANCZOS)) / 255
    ink = np.clip(ink * 1.9, 0, 1) * (0.62 + 0.55 * clouds(w, h, 7))  # where the pen was dry
    x, y = np.meshgrid(np.arange(w) + 0.5, np.arange(h) + 0.5)
    rim = np.minimum(np.minimum(y, h - y), (w - x) if right else x)
    fold = x if right else w - x
    paper = np.array([0.80, 0.69, 0.49]) * (0.80 + 0.36 * clouds(w, h, 4))[..., None]
    fibre = clouds(w, h, 60, (3, 1))
    paper *= (0.93 + 0.14 * fibre)[..., None]
    torn = rim + (clouds(w, h, 14) - 0.5) * 34
    brown = 1 - soft(2, 34, torn)
    paper = paper * (1 - 0.62 * brown[..., None]) + np.array([0.27, 0.155, 0.065]) * 0.62 * brown[..., None]
    stain = soft(0.60, 0.72, clouds(w, h, 3)) * 0.22
    paper *= 1 - stain[..., None] * np.array([0.7, 1.0, 1.4])
    paper *= (0.45 + 0.55 * soft(0, 46, fold))[..., None]  # into the fold
    a = np.clip(ink, 0, 1)[..., None]
    return paper * (1 - a) + np.array([0.125, 0.062, 0.030]) * a


def edge(w, h):
    y = np.arange(h)
    lines = np.repeat(rng.random(h // 3 + 1), 3)[:h] * 0.45 + rng.random(h) * 0.15
    c = np.array([0.66, 0.53, 0.35])[None, None] * (0.50 + lines)[:, None, None]
    return np.broadcast_to(c, (h, w, 3)) * (0.75 + 0.45 * clouds(w, h, 9, (0.4, 1)))[..., None]


def leather(w, h):
    grain = clouds(w, h, 110)
    pores = soft(0.36, 0.60, grain)
    worn = soft(0.45, 0.75, clouds(w, h, 4))
    c = np.array([0.240, 0.092, 0.050]) * (0.72 + 0.36 * pores)[..., None]
    return c * (1 - 0.35 * worn[..., None]) + np.array([0.40, 0.21, 0.11]) * 0.35 * worn[..., None]


def wood(w, h):
    """Oak, its grain along x."""
    x, y = np.meshgrid(np.arange(w) / w, np.arange(h) / h)
    bend = (clouds(w, h, 3, (2.5, 1)) - 0.5) * 0.16
    rings = np.sin((y + bend) * 150 + 5 * clouds(w, h, 4, (4, 1))) * 0.5 + 0.5
    fibre = np.asarray(Image.fromarray(rng.random((h, 40)).astype("f4")).resize((w, h), Image.BICUBIC))
    # Pores: single strokes, each of its own length and strength, thin at both ends, and more of them in some rings than in others.
    pores, many = np.zeros((h, w)), clouds(w, h, 5, (6, 1))
    for _ in range(1500):
        x0, y0 = rng.integers(0, w), rng.integers(0, h)
        if rng.random() > soft(0.40, 0.68, many[y0, x0]):
            continue
        long = int(np.clip(rng.lognormal(2.7, 0.7), 5, 90))
        at = np.arange(x0, min(x0 + long, w))
        row = np.clip(y0 + np.round((at - x0) * rng.normal(0, 0.012)).astype(int), 0, h - 1)
        dark = rng.uniform(0.25, 0.9) * np.sin((at - x0 + 0.5) / long * np.pi) ** 0.6
        pores[row, at] = np.maximum(pores[row, at], dark)
    c = np.array([0.43, 0.265, 0.135]) * (0.62 + 0.26 * rings + 0.24 * fibre)[..., None]
    c *= (1 - 0.36 * pores)[..., None]
    return c * (0.80 + 0.34 * clouds(w, h, 4))[..., None]


def ribbon(w, h):
    x = np.arange(w)
    c = np.array([0.36, 0.035, 0.040]) * (0.75 + 0.25 * np.sin(x * 1.3))[None, :, None]
    return np.broadcast_to(c, (h, w, 3)) * (0.75 + 0.4 * clouds(w, h, 6))[..., None]


out = np.zeros((S, S, 3))
for (x, y, w, h), what in [(LEFT, lambda w, h: page(w, h, False)), (RIGHT, lambda w, h: page(w, h, True)), (EDGE, edge), (RIBBON, ribbon), (LEATHER, leather), (WOOD, wood)]:
    out[y : y + h, x : x + w] = what(w, h)
# Colours above are as one sees them, so nothing is to be turned.
Image.fromarray((np.clip(out, 0, 1) * 255 + 0.5).astype("u1")).save(sys.argv[1])
