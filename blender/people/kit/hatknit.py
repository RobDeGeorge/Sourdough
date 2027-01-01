"""The knit of the beanie, stitch by stitch: python3 hatknit.py <folder to write to>
What the painting had of it was too small to go round: half a rib in a mirror made rows of dark beads. So it is knitted here, as
ribbing is: on every rib (46, as hatfit.py has them) the stitches lie as a chain of Vs, each leg a twisted yarn, and between two
ribs the purl side lies in the dark. Laid out as hatpaint.py does it: the body above, the turned-up edge below."""
import pathlib, sys
import numpy as np
from PIL import Image

out = pathlib.Path(sys.argv[1]); W, H, RIBS, SPLIT = 2048, 1024, 46, .7285; rng = np.random.default_rng(11)
MM = 560 / W; TALL = 5.0   # a dot is so wide, a stitch so tall, in millimetres
x, y = np.meshgrid((np.arange(W) + .5) / W * RIBS, (np.arange(H) + .5) * MM); body = (np.arange(H) + .5) / H < SPLIT
def around(a, s):   # softer, and the same at both ends of the picture
    down, along = s if isinstance(s, tuple) else (s, s); k = lambda n, s: np.exp(-2 * (np.pi * np.fft.fftfreq(n) * s) ** 2); return np.fft.ifft2(np.fft.fft2(a) * k(H, down)[:, None] * k(W, along)).real
cloud = lambda s: (lambda n: n / n.std())(around(rng.normal(size=(H, W)), s))
x = x + .016 * cloud(14); y = y + .28 * cloud(16) + np.where(body, 0, 1.7)[:, None]
rib = np.floor(x); u = (x - rib) * 2 - 1; side = np.abs(u)   # 0 on the ridge, 1 in the furrow
leg = (side - .36) / .36; run = y / TALL + .62 * side + rng.uniform(0, .25, RIBS + 2)[rib.astype(int) + 1]; stitch = np.floor(run); t = run - stitch
across = np.sqrt(np.clip(1 - leg ** 2, 0, 1)); loop = np.sqrt(np.clip(np.sin(np.pi * np.clip(t * 1.06 - .03, 0, 1)), 0, 1))
yarn = across * (.45 + .55 * loop); twist = .5 + .5 * np.sin((t * 2.1 + leg * 1.1 * np.sign(u)) * 2 * np.pi)
ground = .16 + .10 * np.sin(np.pi * y / TALL * 2) ** 2; high = np.maximum(yarn * (1 - .30 * side), ground) + .07 * twist * across * loop
fuzz = around(rng.normal(size=(H, W)), (1.6, .6)); fuzz /= fuzz.std(); each = rng.normal(size=4096)[((stitch * 97 + rib * 1013 + (u > 0) * 389) % 4096).astype(int)]
lum = .55 * np.clip(.10 + 1.10 * np.clip(high, 0, 1.1) ** .8, .1, 1.3) * np.exp(.055 * each + .05 * fuzz + .05 * cloud(50))
lum = np.clip(around(lum, .6), 0, 1); sr = np.where(lum <= .0031308, lum * 12.92, 1.055 * lum ** (1 / 2.4) - .055)
Image.fromarray((sr * 255 + .5).astype("u1")).convert("RGB").save(out / "hat-beanie.png", optimize=True)
gy, gx = np.gradient(around(high, 1.) * 1.0 + .012 * fuzz); n = np.stack([-gx / MM, gy / MM, np.ones_like(gx)], 2); n[..., :2] *= np.minimum(1, 1.1 / (np.linalg.norm(n[..., :2], axis=2, keepdims=True) + 1e-9)); n /= np.linalg.norm(n, axis=2, keepdims=True)
Image.fromarray(((n * .5 + .5) * 255 + .5).astype("u1")).save(out / "hat-beanie-relief.png", optimize=True); print("mean", lum.mean().round(3))

# The flat cap: herringbone, cut in eight pieces as a tailor would, straight up the middle of each, and the peak from one piece.
import json, struct
ROWS = (26, 20); d = (out / "mara2-hat-flatcap.glb").read_bytes(); n_ = struct.unpack("<I", d[12:16])[0]; g = json.loads(d[20:20 + n_])
def read(i, wide): a = g["accessors"][i]; return np.frombuffer(d, "<f4", a["count"] * wide, 28 + n_ + g["bufferViews"][a["bufferView"]].get("byteOffset", 0)).reshape(-1, 161, wide).astype(float) * 1
pos, v = read(0, 3) * 1e3, read(3, 2)[:, 0, 1]; us = (np.arange(W) + .5) / W; vs = (np.arange(H) + .5) / H; lum, tall = np.ones((H, W)), np.zeros((H, W)); sizes = []
for k, r in enumerate((slice(0, ROWS[0]), slice(ROWS[0], sum(ROWS)))):
    p, q = pos[r], v[r]; lines = np.where(vs < (v[ROWS[0] - 1] + v[ROWS[0]]) / 2 if k == 0 else vs >= (v[ROWS[0] - 1] + v[ROWS[0]]) / 2)[0]; f = np.clip(np.interp(vs[lines], q, np.arange(len(q))), 0, len(q) - 1.001); lo = f.astype(int); ring = p[lo] * (1 - f % 1)[:, None, None] + p[lo + 1] * (f % 1)[:, None, None]
    cu = us * 160; c0 = cu.astype(int); at = ring[:, c0] * (1 - cu % 1)[None, :, None] + ring[:, c0 + 1] * (cu % 1)[None, :, None]; across = np.linalg.norm(np.roll(at, -1, 1) - at, axis=2).mean(1); up = np.r_[0, np.linalg.norm(np.diff(at, axis=0), axis=2).mean(1)]; sizes.append((lines, across, np.maximum(up, .02)))
    X, Y = ((us * 8 % 1 - .5)[None] / 8 * (across * W)[:, None], np.cumsum(up)[:, None] + 0 * us) if k == 0 else (at[..., 0], at[..., 2])
    X = X + .25 * cloud(20)[lines]; Y = Y + .3 * cloud(20)[lines]; col = np.floor(X / 8.5); zig = np.abs((X / 17) % 1 - .5) * 17; run = (Y + zig * 1.05) / 2.1 + .5 * (col % 2); wave = np.sin(2 * np.pi * run); near = np.minimum((X / 8.5) % 1, 1 - (X / 8.5) % 1) * 8.5
    thread = np.sin(2 * np.pi * (Y - zig * 1.05) / .9); tall[lines] = .5 * wave + .12 * thread - .5 * np.exp(-(near / .35) ** 2); lum[lines] = np.exp(.27 * np.tanh(1.8 * wave) + .05 * thread - .12 * np.exp(-(near / .4) ** 2))
    if k == 0: seam = np.minimum(us * 8 % 1, 1 - us * 8 % 1)[None] / 8 * (across * W)[:, None]; cut = np.exp(-(seam / .7) ** 2); lum[lines] *= 1 - .45 * cut; tall[lines] = tall[lines] * (1 - cut) - 2.5 * cut + .8 * np.exp(-((seam - 2.4) / 1.1) ** 2)
    else: lum[lines[len(lines) // 2:]] *= .8
fleck = around(rng.normal(size=(H, W)), 1.1); fleck /= fleck.std(); lum = np.clip(around(.53 * lum * np.exp(.07 * fleck + .04 * cloud(60)), .5), 0, 1); sr = np.where(lum <= .0031308, lum * 12.92, 1.055 * lum ** (1 / 2.4) - .055)
Image.fromarray((sr * 255 + .5).astype("u1")).convert("RGB").save(out / "hat-flatcap.png", optimize=True)
tall = around(tall, .8) * .16; gy, gx = np.gradient(tall); rel = np.zeros((H, W, 3)); rel[..., 2] = 1
for lines, across, up in sizes: rel[lines, :, 0] = -gx[lines] / np.maximum(across, .06)[:, None]; rel[lines, :, 1] = gy[lines] / np.maximum(up, np.median(up) * .3)[:, None]
for lines, *_ in sizes: rel[lines[[0, 1, 2, 3, -4, -3, -2, -1]], :, :2] = 0   # where two parts meet in the picture there is no step
rel[..., :2] *= np.minimum(1, .8 / (np.linalg.norm(rel[..., :2], axis=2, keepdims=True) + 1e-9)); rel /= np.linalg.norm(rel, axis=2, keepdims=True); Image.fromarray(((rel * .5 + .5) * 255 + .5).astype("u1")).save(out / "hat-flatcap-relief.png", optimize=True); print("cap mean", lum.mean().round(3))
