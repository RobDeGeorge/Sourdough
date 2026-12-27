#!/usr/bin/env python3
"""A quick look at the bracken without the game: `cargo test drawn_to_a_file -- --ignored`
writes the shapes, this draws them, lit from one side. python3 scripts/look/bracken.py out.jpg"""
import json, sys
import numpy as np
from PIL import Image, ImageDraw

def draw(path, eye, target, size, fov):
    p, n, c, i = (np.array(x) for x in json.load(open(path)))
    f = np.array(target, float) - eye; f /= np.linalg.norm(f)
    r = np.cross(f, [0, 1, 0]); r /= np.linalg.norm(r); u = np.cross(r, f)
    d = p - eye; z = d @ f; s = size[1] / 2 / np.tan(np.radians(fov / 2))
    xy = np.stack([size[0] / 2 + d @ r / z * s, size[1] / 2 - d @ u / z * s], 1)
    sun = np.array([0.5, 0.75, 0.35]); sun = sun / np.linalg.norm(sun)
    tri = i.reshape(-1, 3); tri = tri[(z[tri] > 0.05).all(1)]
    lit = 0.35 + 2.6 * np.clip(n[tri].mean(1) @ sun, 0, 1)
    col = np.clip(c[tri][:, :, :3].mean(1) * lit[:, None], 0, 1) ** (1 / 2.2) * 255
    im = Image.new("RGB", (size[0] * 2, size[1] * 2), (92, 74, 52)); g = ImageDraw.Draw(im)
    for k in np.argsort(-z[tri].mean(1)):
        g.polygon([tuple(v * 2) for v in xy[tri[k]]], fill=tuple(int(v) for v in col[k]))
    return im.resize(size, Image.LANCZOS), len(i) // 3

out = Image.new("RGB", (1500, 1420))
for k in range(3):
    im, n = draw(f"target/bracken-one-{k}.json", (1.1, 1.5, 1.1), (0, 0.45, 0), (500, 460), 45); print("one", k, n)
    out.paste(im, (500 * k, 0))
im, n = draw("target/bracken-many-0.json", (0, 1.65, 4.4), (0, 0.4, 0), (1500, 480), 42); print("many 0", n); out.paste(im, (0, 460))
for k in (1, 2):
    im, n = draw(f"target/bracken-many-{k}.json", (0, 2.0, 9 * k), (0, 0.4, 0), (750, 480), 42 / (2 * k)); print("many", k, n); out.paste(im, (750 * (k - 1), 940))
out.save(sys.argv[1], quality=90)
