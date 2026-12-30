"""White hair had strayed into the old man's ear canals in the skin picture: python3 earhole.py <in.png> <out.png>. Only gray dots in there change, into dark ear skin."""
import sys, numpy as np
from PIL import Image
im = Image.open(sys.argv[1]); A = np.asarray(im).astype(float).copy(); h, w = A.shape[:2]; y, x = np.mgrid[:h, :w]; r = np.random.default_rng(2); C = A[..., :3]; sat = C.max(-1) - C.min(-1); n = 0
s = lambda a, b, v: (lambda t: t * t * (3 - 2 * t))(np.clip((v - a) / (b - a), 0, 1))
for cx in (834 / 1024 * w, w - 834 / 1024 * w):
    d = np.hypot((x - cx) / (23 / 1024 * w), (y - 243 / 512 * h) / (24 / 512 * h)); much = s(1.15, .80, d) * s(92, 55, sat); deep = s(.95, .15, d); to = np.array((176., 96, 78)) * (1 - .62 * deep)[..., None] * (1 + r.normal(0, .02, (h, w)))[..., None]; C[:] = C * (1 - much[..., None]) + to * much[..., None]; n += int((much > .1).sum())
A[..., :3] = C; Image.fromarray(np.clip(np.round(A), 0, 255).astype("u1"), im.mode).save(sys.argv[2], optimize=True); print("dots painted", n, "of", h * w, im.mode, im.size)
