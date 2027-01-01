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
