"""Scans of old wood as the game wants them: three boards in one picture, one below the other, each 1024 by 1024.

    python3 blender/scans.py <folder with the scans, one folder for each>

The grain runs up and down. Red and green: which way it leans; blue: how rough it is; alpha: how bright beside its mean, 128. What is
broad and would be seen coming again is taken out of the brightness. The colours stay the game's. A scan of several planks is cut
into them, and they are laid side by side without their gaps. Sources: assets/things/scans/SOURCES.md.
"""

import sys
from pathlib import Path

import numpy as np
from PIL import Image

SIZE = 1024
WIDE = 0.80  # metres of a board's scan, each way: WIDE in painted.wesl
SOFT = 0.12  # how much of it goes over into its other end
# Folder of the scan, metres it is wide, whether its grain runs sideways, and where its planks lie, in dots across the grain.
SCANS = [
    ("rough_wood", WIDE, False, None),  # half a metre, drawn larger: a beam's cracks are wide
    ("wood_planks_grey", 1.5, False, [(20, 388), (430, 797), (840, 1208)]),
    ("weathered_brown_planks", 1.8, True, [(90, 227), (247, 383), (403, 542), (562, 700), (720, 858), (878, 1015), (1035, 1171)]),
]

SCREWS = {"wood_planks_grey": [(43, 295), (302, 295)]}  # where, in the finished board


def read(file):
    a = np.asarray(Image.open(file)).astype(np.float32)
    a /= 65535.0 if a.max() > 255 else 255.0
    return a[..., None] if a.ndim == 2 else a[..., :3]


def size(a, high, wide):
    return np.stack([np.asarray(Image.fromarray(a[..., k]).resize((wide, high), Image.Resampling.LANCZOS)) for k in range(a.shape[2])], 2)


def joined(a, many):
    """The first rows go over into what comes after the last ones, so that it can be laid end to end."""
    t = np.linspace(0, 1, many, dtype=np.float32)[:, None, None]
    t = t * t * (3 - 2 * t)
    a, more = a[:-many].copy(), a[-many:]
    a[:many] = more * (1 - t) + a[:many] * t
    return a


def broad(a, dots):
    f = np.fft.fftfreq(SIZE)
    return np.fft.ifft2(np.fft.fft2(a) * np.exp(-2 * (np.pi * dots) ** 2 * (f[:, None] ** 2 + f[None] ** 2))).real


def board(at, metres, sideways, planks):
    light = read(at / "Diffuse.jpg") ** 2.2 @ np.array([0.2126, 0.7152, 0.0722], np.float32)
    all = np.dstack([read(at / "nor_gl.png") * 2 - 1, read(at / "Rough.png")[..., :1], light])[..., [0, 1, 3, 4]]
    if sideways:
        all = np.rot90(all).copy()
        all[..., 0], all[..., 1] = -all[..., 1].copy(), all[..., 0].copy()
    if planks is None:
        return size(all, SIZE, SIZE)
    long = round(all.shape[0] / metres * WIDE)
    soft = round(long * SOFT)
    strips = []
    for i, (a, b) in enumerate(planks):
        # Each begins somewhere else, or knots and nail holes of neighbours would stand in rows.
        from_ = (i * 0.37 % 1.0) * (all.shape[0] - long - soft)
        strip = all[int(from_) : int(from_) + long + soft, a:b].copy()
        strip[..., 3] /= strip[..., 3].mean()
        strips.append(joined(strip, soft))
    # Side by side, each going over into the next within a few dots, and the last into the first.
    over = 8
    row = strips[0]
    for s in strips[1:]:
        t = np.linspace(0, 1, over, dtype=np.float32)[None, :, None]
        row = np.concatenate([row[:, :-over], row[:, -over:] * (1 - t) + s[:, :over] * t, s[:, over:]], 1)
    row = joined(row.transpose(1, 0, 2), over).transpose(1, 0, 2)
    print(at.name, "%.2f m across, %.2f m along" % (row.shape[1] / all.shape[1] * metres, long / all.shape[0] * metres))
    return size(row, SIZE, SIZE)


def without(a, x, y, round=24, down=75):
    """Modern screws have no place in an old shed: wood from further down the same grain goes over them."""
    far = np.hypot(*np.meshgrid(np.arange(SIZE) - x, np.arange(SIZE) - y))
    over = np.clip((round - far) / 8, 0, 1)[..., None]
    return a * (1 - over) + np.roll(a, -down, 0) * over


def main(folder):
    boards = []
    for name, *how in SCANS:
        a = board(Path(folder) / name, *how)
        for x, y in SCREWS.get(name, []):
            a = without(a, x, y)
        light = np.maximum(a[..., 3], 1e-3)
        wide = np.maximum(broad(light, 60), 1e-3)
        light = light / wide * (wide / wide.mean()) ** 0.6
        light /= light.mean()
        low, high = np.percentile(a[..., 2], [2, 98])
        rough = 0.58 + 0.42 * np.clip((a[..., 2] - low) / max(high - low, 1e-4), 0, 1)
        lean = a[..., :2] - a[..., :2].mean((0, 1))
        boards.append(np.dstack([0.5 + 0.5 * lean, rough, light * 0.5]))
        print(name, "lean %.3f" % np.abs(lean).mean(), "light %.2f to %.2f" % tuple(np.percentile(light, [2, 98])))
    to = Path(__file__).resolve().parent.parent / "assets/things/scans/boards.png"
    Image.fromarray((np.clip(np.concatenate(boards), 0, 1) * 255 + 0.5).astype(np.uint8), "RGBA").save(to, optimize=True)
    print("%.1f MB" % (to.stat().st_size / 1e6))


if __name__ == "__main__":
    main(sys.argv[1])
