"""Paint for the Petrel, worked out by sums: no photograph is copied.

    python3 blender/petrel_paint.py            # or hull, wood, throat, lining, bits: those alone

Writes assets_src/petrel/*.jpg, which blender/petrel.py wraps round the ship.
Built from reference/flying-boat: lapped plates, lines of rivets, a dark bottom
under chalky white, bare metal where boots and spray have been.
"""

import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFont

OUT = Path(__file__).resolve().parent.parent / "assets_src" / "petrel"
rng = np.random.default_rng(7)

LONG = 9.0          # metres the hull sheet covers, tail to nose
GIRTH = 3.0         # metres from keel to crown, near enough
CHINE = 0.30        # how far up that the bottom ends


def noise(h, w, across, down, octaves=4):
    """Soft lumps 0..1, that many of them across and down; wraps round."""
    out, total = np.zeros((h, w), np.float32), 0
    for o in range(octaves):
        ny, nx = max(1, int(down * 2 ** o)), max(1, int(across * 2 ** o))
        g = rng.random((ny, nx), np.float32)
        y, x = np.arange(h) * ny / h, np.arange(w) * nx / w
        yi, xi = y.astype(int), x.astype(int)
        fy, fx = y - yi, x - xi
        fy, fx = (fy * fy * (3 - 2 * fy))[:, None], (fx * fx * (3 - 2 * fx))[None]
        a = g[yi % ny][:, xi % nx] * (1 - fx) + g[yi % ny][:, (xi + 1) % nx] * fx
        b = g[(yi + 1) % ny][:, xi % nx] * (1 - fx) + g[(yi + 1) % ny][:, (xi + 1) % nx] * fx
        out += (a * (1 - fy) + b * fy) * 0.5 ** o
        total += 0.5 ** o
    return out / total


def step(a, b, x):
    t = np.clip((x - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


def lin(r, g, b):
    return np.array([r, g, b], np.float32)


CREAM, INK, OCHRE = lin(0.60, 0.565, 0.49), lin(0.040, 0.072, 0.110), lin(0.42, 0.20, 0.050)
METAL, PRIMER = lin(0.42, 0.42, 0.41), lin(0.23, 0.115, 0.060)


def save(name, color, height, rough, metal, mx, my):
    """`height` in metres; `mx`, `my` metres to a dot."""
    srgb = np.where(color < 0.0031308, color * 12.92, 1.055 * np.clip(color, 0, 1) ** (1 / 2.4) - 0.055)
    Image.fromarray((np.clip(srgb, 0, 1) * 255).astype(np.uint8)).save(OUT / f"{name}_color.jpg", quality=88)
    dx = (np.roll(height, -1, 1) - np.roll(height, 1, 1)) / (2 * mx)
    dy = (np.roll(height, -1, 0) - np.roll(height, 1, 0)) / (2 * my)
    n = np.dstack([-dx, dy, np.ones_like(dx)])     # rows run down the picture
    n /= np.linalg.norm(n, axis=2, keepdims=True)
    Image.fromarray(((n * 0.5 + 0.5) * 255).astype(np.uint8)).save(OUT / f"{name}_normal.jpg", quality=90, subsampling=0)
    orm = np.dstack([np.ones_like(rough), np.clip(rough, 0.05, 1), np.clip(metal, 0, 1)])
    Image.fromarray((orm * 255).astype(np.uint8)).save(OUT / f"{name}_orm.jpg", quality=84)


def plates(X, Y, ups, alongs, height, pitch=0.034):
    """Lapped seams at `ups` (x in metres) and `alongs` (y), riveted each side.
    Returns how close to a seam every dot is."""
    near = np.full(X.shape, 9.0, np.float32)
    for lines, P, Q in ((ups, X, Y), (alongs, Y, X)):
        for at in lines:
            wob = at + 0.0015 * np.sin(Q * 3.1 + at * 40)
            d = P - wob
            near = np.minimum(near, np.abs(d))
            # The upper plate stands proud and ends in a small step.
            height += 0.0011 * step(-0.0035, 0.0035, d) * (1 - step(0.0, 0.10, d))
            for off in (-0.016, 0.020):
                r = np.hypot(d - off, (Q + at * 7.3) % pitch - pitch / 2)
                height += 0.0013 * np.sqrt(np.clip(1 - (r / 0.0066) ** 2, 0, 1)) - 0.0004 * np.exp(-((r - 0.0085) / 0.003) ** 2)
    return near


def weather(X, Y, near, base, h, w, wear):
    """Sun, salt and boots: colour, roughness, metal. `wear` 0..1 asks for more."""
    big, mid, fine = noise(h, w, 5, 4), noise(h, w, 24, 18), noise(h, w, 170, 120, 3)
    c = base * (0.86 + 0.26 * big + 0.10 * (mid - 0.5))[..., None]
    # Chalk, and dirt lying along every seam.
    c = c * (1 - 0.30 * np.exp(-near / 0.012) - 0.16 * np.exp(-near / 0.05) * (0.4 + mid))[..., None]
    # Paint lets go in flakes: first at seams, then where it is rubbed.
    loose = fine * 0.55 + mid * 0.45 + 0.13 * np.exp(-near / 0.022) + 0.24 * wear
    bare, edge = step(0.735, 0.750, loose), step(0.708, 0.735, loose)
    c = c * (1 - edge[..., None]) + PRIMER * edge[..., None]
    c = c * (1 - bare[..., None]) + METAL * (0.75 + 0.5 * mid)[..., None] * bare[..., None]
    rough = 0.50 + 0.22 * (mid - 0.5) + 0.12 * big + 0.14 * edge - 0.22 * bare
    return c, rough, bare * 0.92, edge


def hull():
    w = h = 2048
    x = (np.arange(w) + 0.5) / w * LONG
    row = 1 - (np.arange(h) + 0.5) / h            # v upwards, as the ship reads it
    v = (row * 2) % 1.0
    X, V = np.meshgrid(x, v)
    X, V = X.astype(np.float32), V.astype(np.float32)
    Y = V * GIRTH
    height = (noise(h, w, 16, 14, 2) - 0.5) * 0.006       # oil-canning between frames
    frames = np.array([0.42, 1.05, 1.62, 2.30, 2.98, 3.60, 4.25, 4.93, 5.55, 6.20, 6.88, 7.46, 8.02, 8.50])
    near = plates(X, Y, frames, np.array([0.10, 0.30, 0.46, 0.61, 0.78, 0.93]) * GIRTH, height)
    # The line between bottom and side rides up toward the bow, not quite straight.
    line = CHINE + 0.055 + 0.10 * step(5.5, 9.0, X) + 0.004 * np.sin(X * 2.3)
    dark = step(-0.0015, 0.0015, line - V)[..., None]
    stripe = (step(-0.001, 0.001, V - line - 0.012) * step(-0.001, 0.001, line + 0.030 - V))[..., None]
    base = CREAM * (1 - dark) + INK * dark
    base = base * (1 - stripe) + OCHRE * stripe
    wear = np.exp(-((V - CHINE) / 0.014) ** 2) * 1.0 + np.exp(-(V / 0.03) ** 2) * 1.0 + 0.5 * step(8.2, 9.0, X)
    left = (row >= 0.5)[:, None]
    # Boots, on the side with the ladder.
    wear = wear + left * 0.85 * np.exp(-((X - 5.95) / 0.30) ** 2) * step(0.40, 0.62, V) * (1 - step(0.90, 0.98, V))
    c, rough, metal, edge = weather(X, Y, near, base, h, w, wear)
    # Rain and salt run down from seams; rust under a few of them.
    runs = noise(h, w, 260, 3, 2) * noise(h, w, 9, 5, 2)
    # Not on the flat of her back, where the two halves meet: rain stands there, it does not run.
    c = c * (1 - 0.55 * step(0.30, 0.55, runs) * step(CHINE, 0.80, V) * (1 - step(0.80, 0.95, V)))[..., None]
    salt = np.exp(-((V - line + 0.05 + 0.03 * noise(h, w, 40, 2)) / 0.030) ** 2) * noise(h, w, 90, 30)
    c = c * (1 - 0.6 * salt[..., None]) + lin(0.42, 0.41, 0.38) * 0.6 * salt[..., None]
    weed = (1 - step(0.05, 0.30, V + 0.15 * noise(h, w, 30, 8))) * 0.4
    c = c * (1 - weed[..., None]) + lin(0.050, 0.060, 0.034) * weed[..., None]
    rough = rough + 0.25 * salt + 0.15 * weed
    save("hull", c, height - edge * 0.00035, rough, metal, LONG / w, GIRTH * 2 / h)


def sheet(name, base, wear):
    """A plated sheet three metres each way, for wings, pods and fins."""
    w = h = 1024
    m = 3.0
    X, Y = np.meshgrid((np.arange(w) + 0.5) / w * m, (np.arange(h) + 0.5) / h * m)
    X, Y = X.astype(np.float32), Y.astype(np.float32)
    height = (noise(h, w, 7, 7, 2) - 0.5) * 0.005
    near = plates(X, Y, [0.31, 0.93, 1.42, 2.04, 2.66], [0.52, 1.21, 1.77, 2.49], height, pitch=0.03488)
    c, rough, metal, edge = weather(X, Y, near, base[None, None] * np.ones((h, w, 1), np.float32), h, w, wear * noise(h, w, 3, 3))
    c = c * (1 - 0.35 * step(0.30, 0.55, noise(h, w, 3, 140, 2) * noise(h, w, 5, 6, 2)))[..., None]
    save(name, c, height - edge * 0.00035, rough, metal, m / w, m / h)


def wood():
    """Varnished plank for the dash and the floor, half a metre by half."""
    w = h = 512
    X, Y = np.meshgrid(np.linspace(0, 1, w, dtype=np.float32), np.linspace(0, 1, h, dtype=np.float32))
    ring = np.sin((Y * 9 + 2.2 * noise(h, w, 2, 5, 3) + 0.4 * X) * 6.283 * 1.6) * 0.5 + 0.5
    pore = noise(h, w, 14, 190, 2)
    # The rings only just show; what tells one board from the next is its tone.
    tone = noise(h, w, 2, 7, 1)
    c = lin(0.20, 0.085, 0.032) * (0.86 + 0.26 * ring[..., None] ** 1.5) * (0.70 + 0.6 * pore[..., None]) * (0.62 + 0.76 * tone[..., None])
    save("wood", c, pore * 0.0004, 0.30 + 0.25 * pore, np.zeros((h, w)), 0.5 / w, 0.5 / h)


def leather():
    w = h = 512
    big, grain = noise(h, w, 5, 5), noise(h, w, 90, 90, 3)
    crease = np.abs(noise(h, w, 8, 8, 4) - 0.5)
    worn = step(0.55, 0.75, big)[..., None]
    c = lin(0.105, 0.046, 0.022) * (1 - worn) + lin(0.24, 0.125, 0.062) * worn
    c = c * (0.6 + 0.6 * grain[..., None]) * (1 - 0.55 * np.exp(-crease / 0.012))[..., None]
    save("leather", c, grain * 0.0010 - 0.0012 * np.exp(-crease / 0.012), 0.62 - 0.2 * worn[..., 0], np.zeros((h, w)), 0.5 / w, 0.5 / h)


def dials():
    """Four faces in a row: how fast, how high, how hard, which way."""
    n = 256
    strip = Image.new("RGB", (n * 4 * 2, n * 2), (14, 13, 12))
    d = ImageDraw.Draw(strip)
    ink = (232, 214, 168)
    for k in range(4):
        cx, cy, r = (k * 2 + 1) * n, n, n * 0.92
        spread = 360 if k == 3 else 270
        ticks = 36 if k == 3 else 30
        for i in range(ticks + (k != 3)):
            a = np.radians(-90 - (spread / 2 if k != 3 else 0) + spread * i / ticks)
            long = i % (9 if k == 3 else 5) == 0
            inner = r * (0.72 if long else 0.83)
            late = k == 2 and i > 25
            d.line([cx + np.cos(a) * inner, cy + np.sin(a) * inner, cx + np.cos(a) * r * 0.93, cy + np.sin(a) * r * 0.93],
                   fill=(220, 90, 40) if late else ink, width=9 if long else 4)
        d.arc([cx - r * 0.97, cy - r * 0.97, cx + r * 0.97, cy + r * 0.97], 0, 360, fill=(90, 82, 64), width=3)
        d.ellipse([cx - 17, cy - 17, cx + 17, cy + 17], fill=(70, 62, 46))
    strip.resize((n * 4, n), Image.LANCZOS).save(OUT / "dials_color.jpg", quality=92)


def throat():
    """The light in an engine, from the lip of its nozzle (left) in along the
    wall, over the burning ring at the back and out to the tip of the plug."""
    h, w = 256, 256
    u, v = np.meshgrid(np.linspace(0, 1, w), np.arange(h) / h)
    streak = noise(h, w, 2, 22, 3)
    wall = step(0.04, 0.56, u) ** 2.4 * (0.35 + 0.9 * streak)
    ring = np.exp(-((u - 0.62) / 0.055) ** 2) * (0.75 + 0.25 * np.cos(v * np.pi * 2 * 18))
    plug = step(1.0, 0.68, u) ** 1.6 * (u > 0.62) * 0.40 * (0.6 + 0.6 * streak)
    heat = np.clip(wall * 0.42 * (u <= 0.64) + ring + plug, 0, 1)[..., None]
    # Dull violet where it is only warm, blue, then white where it burns.
    c = heat * (lin(0.10, 0.24, 0.80) * (1 - heat) + lin(0.80, 0.93, 1.0) * heat)
    c += lin(0.030, 0.012, 0.022) * step(0.0, 0.25, u)[..., None] * (1 - heat)
    srgb = np.where(c < 0.0031308, c * 12.92, 1.055 * np.clip(c, 0, 1) ** (1 / 2.4) - 0.055)
    Image.fromarray((np.clip(srgb, 0, 1) * 255).astype(np.uint8)).save(OUT / "throat_color.jpg", quality=92)


def lining():
    """Green primer inside her, 0.8 m by 0.8: rivets, knees, elbows, damp."""
    w = h = 768
    Y, X = np.meshgrid(np.linspace(0, 0.8, h, dtype=np.float32), np.linspace(0, 0.8, w, dtype=np.float32), indexing="ij")
    big, fine, streak = noise(h, w, 4, 4), noise(h, w, 40, 40, 3), noise(h, w, 30, 3, 3)
    c = lin(0.115, 0.150, 0.088) * (0.72 + 0.45 * big[..., None]) * (0.85 + 0.25 * fine[..., None])
    c = c * (1 - 0.35 * step(0.45, 0.75, streak)[..., None])
    worn = step(0.71, 0.75, 0.45 * big + 0.55 * noise(h, w, 22, 22, 4))
    c = c * (1 - worn[..., None]) + METAL * 0.8 * worn[..., None]
    height = -0.0004 * worn
    # A lapped seam and its rivets, twice each way.
    for P, Q in ((X, Y), (Y, X)):
        for at in (0.1, 0.5):
            d = np.abs(P - at)
            c *= (1 - 0.55 * np.exp(-(d / 0.0022) ** 2))[..., None]
            height -= 0.0008 * np.exp(-(d / 0.0018) ** 2)
            r = np.hypot(P - at - 0.014, (Q + 0.02) % 0.04 - 0.02)
            height += 0.0011 * step(0.0055, 0.0025, r)
            c *= (1 + 0.35 * step(0.0045, 0.002, r) - 0.35 * np.exp(-((r - 0.0065) / 0.0015) ** 2))[..., None]
    save("lining", c, height, 0.62 + 0.2 * fine - 0.25 * worn, 0.8 * worn, 0.8 / w, 0.8 / h)


# Where things are in bits_color.jpg, in eighths from the top left: across, down, wide, high.
BITS = {"chart": (0, 0, 4, 4), "small": (4, 0, 4, 1), "signs": (4, 1, 4, 2), "card": (4, 3, 2, 1), "tape": (6, 3, 2, 1),
        "red": (0, 4, 1, 1), "cream": (1, 4, 1, 1), "yellow": (2, 4, 1, 1), "green": (3, 4, 1, 1), "blue": (4, 4, 1, 1),
        "grey": (0, 5, 4, 3), "canvas": (4, 5, 4, 3)}
SIGNS = ["LAMPS", "PUMPS", "HEAT", "RADIO", "TRIM", "MIXTURE", "PITCH", "THROTTLE"]


def bits():
    """Everything small in the cockpit on one sheet: a chart, four little
    gauges, labels, a picture card, and scuffed enamel in five colours."""
    n = 1024
    e = n // 8
    font = lambda size, name="LiberationSans-Bold": ImageFont.truetype(f"/usr/share/fonts/liberation/{name}.ttf", size)
    im = Image.new("RGB", (n, n), (90, 88, 80))
    d = ImageDraw.Draw(im)
    # The chart: the cove from memory, soundings, a course in pencil, a ring from a mug.
    d.rectangle([0, 0, 511, 511], fill=(214, 199, 160))
    d.rectangle([14, 14, 497, 497], outline=(92, 78, 56), width=3)
    shore = [(14, 330), (70, 318), (120, 290), (150, 240), (205, 215), (262, 232), (300, 285), (352, 300), (392, 262), (440, 180), (497, 150)]
    x = np.linspace(14, 497, 160)
    y = np.interp(x, *zip(*shore)) + 5 * np.sin(x * 0.13) + 3 * np.sin(x * 0.37 + 1)
    line = list(zip(x.tolist(), y.tolist()))
    d.polygon(line + [(497, 497), (14, 497)], fill=(190, 170, 118))
    d.line(line, fill=(70, 56, 38), width=4)
    for k in (1, 2, 3):
        d.line([(a, b - 26 * k - 6 * np.sin(a * 0.03 + k)) for a, b in line], fill=(120, 142, 138), width=2)
    for k in range(38):
        a, b = 30 + rng.random() * 450, 40 + rng.random() * 230
        if b < np.interp(a, x, y) - 16:
            d.text((a, b), str(int(2 + (np.interp(a, x, y) - b) / 9)), fill=(80, 78, 66), font=font(13, "LiberationSerif-Italic"))
    for a in range(0, 360, 15):
        r = 46 if a % 45 else 58
        d.line([90, 100, 90 + r * np.cos(np.radians(a)), 100 + r * np.sin(np.radians(a))], fill=(150, 92, 60), width=1 if a % 45 else 2)
    course = [(230, 226), (262, 130), (404, 66)]
    d.line(course, fill=(168, 52, 36), width=3)
    for a, b in course:
        d.ellipse([a - 6, b - 6, a + 6, b + 6], outline=(168, 52, 36), width=3)
    d.text((176, 420), "Twinmoon Cove", fill=(70, 56, 38), font=font(34, "LiberationSerif-Italic"))
    for q in range(3):
        d.arc([330 - q, 356 - q, 440 + q, 466 + q], 20, 330, fill=(150, 116, 74), width=2)
    for a in (171, 341):                     # folds
        d.line([a, 0, a, 511], fill=(176, 160, 122), width=3)
        d.line([0, a, 511, a], fill=(176, 160, 122), width=3)
    # Four little gauges.
    for k, name in enumerate(("OIL", "FUEL", "AIR", "VOLTS")):
        cx, cy, r = 4 * e + k * e + e / 2, e / 2, e * 0.47
        d.rectangle([4 * e + k * e, 0, 5 * e + k * e, e], fill=(16, 15, 14))
        for i in range(11):
            a = np.radians(150 + 24 * i)
            q = r * (0.68 if i % 5 == 0 else 0.80)
            d.line([cx + q * np.cos(a), cy + q * np.sin(a), cx + r * 0.94 * np.cos(a), cy + r * 0.94 * np.sin(a)],
                   fill=(214, 84, 40) if i > 8 else (230, 214, 172), width=4 if i % 5 == 0 else 2)
        a = np.radians(150 + 24 * (3.2 + 1.7 * k))
        d.line([cx - 8 * np.cos(a), cy - 8 * np.sin(a), cx + r * 0.72 * np.cos(a), cy + r * 0.72 * np.sin(a)], fill=(236, 150, 60), width=4)
        d.ellipse([cx - 7, cy - 7, cx + 7, cy + 7], fill=(96, 84, 60))
        d.text((cx, cy + r * 0.52), name, fill=(200, 186, 150), font=font(15), anchor="mm")
    # Labels, cut in black with brass letters.
    for k, word in enumerate(SIGNS):
        a, b = 4 * e + (k % 2) * 2 * e, e + (k // 2) * e // 2
        d.rectangle([a, b, a + 2 * e - 1, b + e // 2 - 1], fill=(20, 19, 18))
        d.rectangle([a + 5, b + 5, a + 2 * e - 6, b + e // 2 - 6], outline=(150, 118, 66), width=2)
        d.text((a + e, b + e // 4), word, fill=(222, 198, 146), font=font(34), anchor="mm")
    # A picture card: the lighthouse at sundown.
    a, b = 4 * e, 3 * e
    for i in range(e):
        t = i / e
        d.line([a, b + i, a + 2 * e - 1, b + i], fill=(int(226 - 90 * t), int(150 - 40 * t), int(96 + 40 * t)))
    d.rectangle([a, b + 88, a + 2 * e - 1, b + e], fill=(52, 82, 96))
    d.ellipse([a + 58, b + 66, a + 92, b + 100], fill=(250, 214, 140))
    d.rectangle([a, b + 88, a + 150, b + e], fill=(48, 78, 92))
    d.polygon([(a + 140, b + e), (a + 168, b + 90), (a + 255, b + 82), (a + 255, b + e)], fill=(44, 46, 38))
    d.polygon([(a + 192, b + 88), (a + 198, b + 30), (a + 212, b + 30), (a + 218, b + 88)], fill=(232, 226, 210))
    d.rectangle([a + 197, b + 18, a + 213, b + 30], fill=(250, 220, 130))
    d.polygon([(a + 194, b + 18), (a + 205, b + 6), (a + 216, b + 18)], fill=(120, 42, 34))
    d.rectangle([a, b, a + 2 * e - 1, b + e - 1], outline=(236, 228, 208), width=7)
    # A strip of tape with a hand's writing on it.
    a = 6 * e
    d.rectangle([a, b, a + 2 * e - 1, b + e - 1], fill=(206, 192, 150))
    d.text((a + e, b + 40), "gear UP", fill=(48, 44, 60), font=font(44, "LiberationSerif-Italic"), anchor="mm")
    d.text((a + e, b + 90), "before sea!", fill=(48, 44, 60), font=font(40, "LiberationSerif-Italic"), anchor="mm")
    paint = {"red": (150, 26, 18), "cream": (214, 204, 176), "yellow": (204, 142, 26), "green": (44, 110, 62), "blue": (34, 66, 116),
             "grey": (58, 63, 62), "canvas": (126, 112, 78)}
    for name, colour in paint.items():
        a, b, wide, high = (q * e for q in BITS[name])
        d.rectangle([a, b, a + wide - 1, b + high - 1], fill=colour)
    A = np.asarray(im, np.float32) / 255
    lump, speck = noise(n, n, 10, 10), noise(n, n, 60, 60, 3)
    A = A * (0.80 + 0.28 * lump[..., None]) * (0.92 + 0.16 * speck[..., None])
    chip = step(0.70, 0.73, 0.5 * lump + 0.5 * noise(n, n, 34, 34, 4))
    chip[:5 * e] = 0
    chip[:, 4 * e:] = 0
    A = A * (1 - chip[..., None]) + np.array([0.52, 0.51, 0.49]) * chip[..., None]
    # Canvas is woven.
    j, i = np.mgrid[0:3 * e, 0:4 * e]
    A[5 * e:, 4 * e:] *= (0.86 + 0.14 * np.sin(i * 1.05) * np.sin(j * 1.05))[..., None]
    Image.fromarray((np.clip(A, 0, 1) * 255).astype(np.uint8)).save(OUT / "bits_color.jpg", quality=91)


OUT.mkdir(parents=True, exist_ok=True)
some = [f for f in (hull, wood, throat, lining, bits) if f.__name__ in sys.argv]
for f in some:
    f()
if some:
    sys.exit()
hull()
sheet("cream", CREAM, 0.45)
sheet("ink", INK * 0.85, 0.22)
wood()
leather()
dials()
throat()
lining()
bits()
