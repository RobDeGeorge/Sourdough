#!/usr/bin/env python3
"""The marks on the ship's skin: four of them, a file each, for `ship_wreck.rs`. Paint scraped down to the metal, the
metal torn in the middle, soot round it. Our own hand, no photograph. python3 -B scripts/look/ship_scars.py [folder]"""
import sys
import numpy as np
from PIL import Image

N = 512  # one mark


def noise(rng, n, cells, tall=1.0):
    """Smooth noise, 0 to 1, `tall` times as many cells down as across."""
    a = rng.random((max(2, int(cells * tall)) + 1, cells + 1)).astype(np.float32)
    return np.asarray(Image.fromarray(a, "F").resize((n, n), Image.BICUBIC)).clip(0, 1)


def fractal(rng, n, cells, tall=1.0):
    return sum(noise(rng, n, cells * 2**k, tall) * 0.5 ** (k + 1) for k in range(5)) / (1 - 0.5**5)


def step(a, b, x):
    t = ((x - a) / (b - a)).clip(0, 1)
    return t * t * (3 - 2 * t)


def mark(seed, gashes):
    rng = np.random.default_rng(seed)
    y, x = np.mgrid[-1:1:N * 1j, -1:1:N * 1j].astype(np.float32)
    turn = rng.uniform(-0.5, 0.5)
    u, v = x * np.cos(turn) + y * np.sin(turn), -x * np.sin(turn) + y * np.cos(turn)
    rough, fine, streaks = fractal(rng, N, 5), fractal(rng, N, 24), fractal(rng, N, 3, 26)
    # `streaks` run along x; turned with the mark by looking them up there.
    i = lambda a: ((a * 0.7 + 1) * 0.5 * (N - 1)).clip(0, N - 1).astype(int)
    streaks = streaks[i(v), i(u)]
    r = np.hypot(u * 0.95, v * 1.5) + (rough - 0.5) * 0.75
    scraped = step(0.62, 0.40, r + (streaks - 0.5) * 1.5) * step(0.98, 0.80, np.hypot(x, y))
    # Gashes along it, each a bent line that is wider in the middle and frays at its ends: (where across, how long, how wide, how far
    # it leans). Told by the distance to the line, so that the edge is as soft as we like and has no steps.
    off = np.full((N, N), 9.0, np.float32)
    fray = (fractal(rng, N, 9) - 0.5) * 0.055 + (fractal(rng, N, 40) - 0.5) * 0.018
    for across, begin, end, wide, lean, bow in gashes:
        t = ((u - begin) / (end - begin)).clip(0, 1)
        line = across + lean * (t - 0.5) + bow * np.sin(np.pi * t)
        body = wide * np.sin(np.pi * t.clip(0.02, 0.98)) ** 0.8
        beyond = np.maximum(np.maximum(begin - u, u - end), 0)
        deep = np.abs(v - line + fray) - body
        off = np.minimum(off, np.where(beyond > 0, np.hypot(np.maximum(deep, 0), beyond), deep))
    torn, lip = step(0.006, -0.016, off), step(0.036, 0.004, off + (fine - 0.5) * 0.045)
    soot = (step(0.98, 0.12, np.hypot(x, y * 1.1) + (rough - 0.5) * 0.5) ** 1.5) * 0.80 * step(1.0, 0.85, np.hypot(x, y))
    metal = 0.30 + 0.34 * streaks + 0.10 * (fine - 0.5)
    rgb = np.stack([metal * 1.02, metal, metal * 0.97], -1)
    dark = np.array([0.045, 0.040, 0.036], np.float32)
    # Soot lies over paint and metal alike, thinner where it was scraped.
    over = (soot * (1 - 0.55 * scraped))[..., None]
    alpha = 1 - (1 - scraped) * (1 - soot)
    # What is seen of a mix of the two, told as one colour and one cover.
    paint = (rgb * scraped[..., None] * (1 - over) + dark * over) / np.maximum(alpha, 1e-3)[..., None]
    # Bent up and bare at the rim, where nothing dulls it.
    bare = (0.62 + 0.22 * fine + 0.10 * (streaks - 0.5))[..., None] * np.array([1.0, 0.985, 0.96], np.float32)
    paint = paint * (1 - 0.7 * lip[..., None]) + 0.7 * lip[..., None] * bare
    alpha = np.maximum(alpha, 0.8 * lip)
    paint = paint * (1 - torn[..., None]) + torn[..., None] * 0.014
    alpha = np.maximum(alpha, torn)
    edge = step(1.0, 0.93, np.maximum(np.abs(x), np.abs(y)))
    return np.concatenate([paint.clip(0, 1), (alpha * edge)[..., None].clip(0, 1)], -1)


if __name__ == "__main__":
    out = sys.argv[1] if len(sys.argv) > 1 else "assets/textures"
    shapes = [
        (3, [(0.02, -0.52, 0.38, 0.050, 0.10, 0.10)]),
        (11, [(-0.10, -0.30, 0.52, 0.038, -0.16, -0.05), (0.13, -0.48, 0.02, 0.022, 0.05, 0.04)]),
        (27, [(0.05, -0.20, 0.22, 0.085, 0.12, 0.02)]),
        (42, [(0.14, -0.55, -0.05, 0.030, -0.10, 0.03), (-0.03, -0.12, 0.50, 0.045, -0.12, 0.05), (-0.22, 0.05, 0.42, 0.016, 0.02, 0.0)]),
    ]
    for i, (seed, gashes) in enumerate(shapes):
        Image.fromarray((mark(seed, gashes) * 255).round().astype(np.uint8), "RGBA").save(f"{out}/ship_scar_{i}.png", optimize=True)
