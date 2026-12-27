#!/usr/bin/env python3
"""The far woods without Blender and without the game: scripts/look/woods.py <out.png>

Takes `woods_shape` as it stands in blender/make_land.py and draws a few trees large, and a
stand of them about as large as one sees them from the roof. Light is only a guess at the game's."""
import re
import sys
from pathlib import Path

import numpy as np
from PIL import Image

source = (Path(__file__).resolve().parents[2] / "blender/make_land.py").read_text()
found = {"np": np}
exec(re.search(r"^def woods_shape\(.*?(?=^def )", source, re.S | re.M)[0], found)
shape = found["woods_shape"]
SUN = np.array((0.45, -0.55, 0.70))
SUN = SUN / np.linalg.norm(SUN)


def draw(picture, spots, eye, at, zoom, seed):
    """Seen from `eye` towards `at`: x across, z up, far first."""
    points, faces, colours, normals = shape(np.array(spots, float), seed)
    ahead = np.subtract(at, eye) / np.linalg.norm(np.subtract(at, eye))
    right = np.cross(ahead, (0, 0, 1))
    right /= np.linalg.norm(right)
    seen = points - eye
    deep = seen @ ahead
    across = picture.width / 2 + seen @ right / deep * zoom
    down = picture.height / 2 - seen @ np.cross(right, ahead) / deep * zoom
    light = colours * (0.55 + 1.9 * np.clip(normals @ SUN, 0, 1))[:, None] * 2.2
    haze = np.clip(deep / 900, 0, 0.35)[:, None]
    light = np.clip(light * (1 - haze) + np.array((0.42, 0.52, 0.60)) * haze, 0, 1) ** (1 / 2.2) * 255
    # Colours run from corner to corner, as on the card: one colour to a face looks far more angular than it is.
    canvas, depth = np.array(picture, float), np.full((picture.height, picture.width), np.inf)
    for f in faces:
        x, y = across[f], down[f]
        x0, x1, y0, y1 = max(int(x.min()), 0), min(int(x.max()) + 2, picture.width), max(int(y.min()), 0), min(int(y.max()) + 2, picture.height)
        area = (x[1] - x[0]) * (y[2] - y[0]) - (x[2] - x[0]) * (y[1] - y[0])
        if x0 >= x1 or y0 >= y1 or abs(area) < 1e-9:
            continue
        px, py = np.meshgrid(np.arange(x0, x1) + 0.5, np.arange(y0, y1) + 0.5)
        b = ((px - x[0]) * (y[2] - y[0]) - (x[2] - x[0]) * (py - y[0])) / area
        c = ((x[1] - x[0]) * (py - y[0]) - (px - x[0]) * (y[1] - y[0])) / area
        a = 1 - b - c
        d = a * deep[f[0]] + b * deep[f[1]] + c * deep[f[2]]
        here = (a >= 0) & (b >= 0) & (c >= 0) & (d < depth[y0:y1, x0:x1])
        depth[y0:y1, x0:x1][here] = d[here]
        canvas[y0:y1, x0:x1][here] = (a[..., None] * light[f[0]] + b[..., None] * light[f[1]] + c[..., None] * light[f[2]])[here]
    picture.paste(Image.fromarray(canvas.astype(np.uint8)))
    return len(points), len(faces)


big, stand = (Image.new("RGB", (2880, 1200), (120, 160, 125)) for _ in range(2))
each = draw(big, [(k * 9 - 22, 60, 0, 11, k / 6) for k in range(6)], (0, 0, 7), (0, 60, 5), 2700, 5)
rng = np.random.default_rng(1)
# Twice too large, then made small: edges as soft as the game's.
many = [(rng.uniform(-45, 45), rng.uniform(75, 170), 0, rng.uniform(9, 13), rng.uniform()) for _ in range(60)]
print("six trees:", *each, "| sixty:", *draw(stand, many, (0, 0, 22), (0, 120, 3), 2100, 7))
out = Image.new("RGB", (1440, 1200))
for i, one in enumerate((big, stand)):
    out.paste(one.resize((1440, 600), Image.LANCZOS), (0, i * 600))
out.save(sys.argv[1])
