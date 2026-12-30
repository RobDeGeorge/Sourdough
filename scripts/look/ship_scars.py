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


def mark(seed):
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
    # A gash along it, jagged, wider in the middle.
    bend = (fractal(rng, N, 4)[N // 2] - 0.5)[None, :] * 0.5 + (fractal(rng, N, 22)[N // 3] - 0.5)[None, :] * 0.16
    wide = (0.085 * (1 - (u / 0.46) ** 2)).clip(0, 1) * (0.6 + 0.9 * fine)
    off = np.abs(v - bend) - wide
    torn, lip = step(0.006, -0.012, off) * (np.abs(u) < 0.46), step(0.045, 0.0, off) * (np.abs(u) < 0.5)
    soot = (step(0.98, 0.12, np.hypot(x, y * 1.1) + (rough - 0.5) * 0.5) ** 1.5) * 0.80 * step(1.0, 0.85, np.hypot(x, y))
    metal = 0.30 + 0.34 * streaks + 0.10 * (fine - 0.5)
    rgb = np.stack([metal * 1.02, metal, metal * 0.97], -1)
    dark = np.array([0.045, 0.040, 0.036], np.float32)
    # Soot lies over paint and metal alike, thinner where it was scraped.
    over = (soot * (1 - 0.55 * scraped))[..., None]
    alpha = 1 - (1 - scraped) * (1 - soot)
    # What is seen of a mix of the two, told as one colour and one cover.
    paint = (rgb * scraped[..., None] * (1 - over) + dark * over) / np.maximum(alpha, 1e-3)[..., None]
    paint = paint * (1 - lip[..., None] * 0.2) + lip[..., None] * 0.2 * np.array([0.75, 0.74, 0.72], np.float32)
    paint = paint * (1 - torn[..., None]) + torn[..., None] * 0.012
    alpha = np.maximum(alpha, torn)
    edge = step(1.0, 0.93, np.maximum(np.abs(x), np.abs(y)))
    return np.concatenate([paint.clip(0, 1), (alpha * edge)[..., None].clip(0, 1)], -1)


if __name__ == "__main__":
    out = sys.argv[1] if len(sys.argv) > 1 else "assets/textures"
    for i, seed in enumerate((3, 11, 27, 42)):
        Image.fromarray((mark(seed) * 255).round().astype(np.uint8), "RGBA").save(f"{out}/ship_scar_{i}.png", optimize=True)
