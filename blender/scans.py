"""Scans of cloth, leather and wood as the game wants them: one picture for each, 1024 wide.

    python3 blender/scans.py <folder with the scans, one folder for each>

Red and green: which way it leans; blue: how rough it is; alpha: how bright beside its mean, 128. What is broad and would be seen
coming again is taken out of the brightness. The colours stay the game's. Sources: assets/things/scans/SOURCES.md.
"""

import sys
from pathlib import Path

import numpy as np
from PIL import Image

SIZE = 1024
# Name here, folder of the scan, how strongly it leans and how strong its light and dark are, how much of its broad light and dark stays, from and to which roughness.
SCANS = [
    ("wool", "poly_wool_herringbone", 1.9, 0.3, (0.80, 1.00)),
    ("linen", "rough_linen", 1.6, 0.3, (0.74, 0.98)),
    ("twill", "denim_fabric_05", 1.6, 0.3, (0.74, 0.98)),
    ("leather", "brown_leather", 1.3, 0.5, (0.36, 0.80)),
    ("beam", "rough_wood", 1.0, 0.6, (0.58, 1.00)),
]


def read(file):
    a = np.asarray(Image.open(file)).astype(np.float32)
    a /= 65535.0 if a.max() > 255 else 255.0
    a = a[..., None] if a.ndim == 2 else a[..., :3]
    return np.stack([np.asarray(Image.fromarray(a[..., k]).resize((SIZE, SIZE), Image.Resampling.BOX if a.shape[0] >= 2 * SIZE else Image.Resampling.BICUBIC)) for k in range(a.shape[2])], 2)


def broad(a, dots):
    f = np.fft.fftfreq(SIZE)
    return np.fft.ifft2(np.fft.fft2(a) * np.exp(-2 * (np.pi * dots) ** 2 * (f[:, None] ** 2 + f[None] ** 2))).real


def main(folder):
    to = Path(__file__).resolve().parent.parent / "assets/things/scans"
    for name, scan, strong, keeps, (low, high) in SCANS:
        at = Path(folder) / scan
        color, lean, rough = read(at / "Diffuse.jpg") ** 2.2, read(at / "nor_gl.png") * 2 - 1, read(at / "Rough.png")[..., 0]
        light = color @ np.array([0.2126, 0.7152, 0.0722])
        wide = broad(light, 60)
        light = light / np.maximum(wide, 1e-4) * (wide / wide.mean()) ** keeps
        light = np.maximum(light, 1e-3) ** min(strong, 1.5)
        light /= light.mean()
        a, b = np.percentile(rough, [2, 98])
        rough = low + (high - low) * np.clip((rough - a) / max(b - a, 1e-4), 0, 1)
        lean = lean[..., :2] - lean[..., :2].mean((0, 1))
        out = np.dstack([0.5 + 0.5 * strong * lean, rough, light * 0.5])
        Image.fromarray((np.clip(out, 0, 1) * 255 + 0.5).astype(np.uint8), "RGBA").save(to / f"{name}.png", optimize=True)
        print(name, "lean %.3f" % np.abs(lean).mean(), "light %.2f to %.2f" % tuple(np.percentile(light, [2, 98])), "%.1f MB" % ((to / f"{name}.png").stat().st_size / 1e6))


if __name__ == "__main__":
    main(sys.argv[1])
