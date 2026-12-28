#!/usr/bin/env python3
"""The island from above, once, for the round map on the screen (note 69).

    scripts/look/minimap.py [the area's folder, if it is not this one's]

Reads the baked land, its paths, the stream and the still water, and writes `assets/maps/<area>.png`:
north (x) is up, east (z) is right, PER_METRE dots to a metre, HALF metres to every side of zero.
`src/ui/desktop/chart.rs` has the same two numbers. Run it again after a bake."""

import json
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFilter

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "blender"))
from look_land import baked

HALF, PER_METRE, FINE = 288, 2, 3


def ease(a, b, x):
    t = np.clip((x - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


def main():
    top = Path(__file__).resolve().parents[2] / "assets"
    area = Path(sys.argv[1]).resolve() if len(sys.argv) > 1 else top / "areas/island_cove"
    out = top / "maps" / f"{area.name}.png"
    out.parent.mkdir(exist_ok=True)
    about = json.loads((area / "tiles/tiles.json").read_text())
    _, high, ground = baked(area / "tiles", HALF)
    # Rows of it run along Blender's y, which is -z here: turned so that x is up and z is right.
    turned = lambda m: m.swapaxes(0, 1)[::-1, ::-1]
    wide = HALF * 2 * PER_METRE
    grow = lambda m: np.asarray(Image.fromarray(turned(m)[:-1, :-1].astype("f4")).resize((wide, wide), Image.BICUBIC))
    z = grow(high)
    sand, grass, rock = (grow(ground[..., i])[..., None] for i in range(3))
    # Shaded from the lie of the land over some metres, and steeper than it is, or no hill would show.
    calm, bell = np.maximum(z, -1).astype("f8"), np.exp(-np.arange(-8, 9) ** 2 / 18.0)
    for way in (0, 1):
        calm = np.apply_along_axis(lambda row: np.convolve(np.pad(row, 8, "edge"), bell / bell.sum(), "valid"), way, calm)
    down, right = np.gradient(calm * PER_METRE)
    n = np.stack([-right, -down, np.full_like(z, 0.62)], -1)
    n /= np.linalg.norm(n, axis=-1, keepdims=True)
    light = np.array([-0.55, -0.55, 0.63])
    lit = np.clip(n @ (light / np.linalg.norm(light)), 0, 1)[..., None]
    dice = np.random.default_rng(7)
    grain = np.asarray(Image.fromarray(dice.normal(0, 1, (wide // 3, wide // 3)).astype("f4")).resize((wide, wide), Image.BICUBIC))[..., None]
    # What has none of the three is trodden earth, or the floor of a house.
    earth = np.clip(1 - sand - grass - rock, 0, 1)
    tall = np.clip(z / 45, 0, 1)[..., None]
    land = sand * [0.62, 0.52, 0.39] + grass * ([0.23, 0.30, 0.17] + tall * [0.10, 0.07, 0.04]) + rock * [0.40, 0.38, 0.37] + earth * [0.50, 0.42, 0.31]
    land = land / np.maximum(sand + grass + rock + earth, 0.5) * (0.30 + 1.02 * lit) * (1 + 0.035 * grain)
    deep = np.exp(np.minimum(z, 0) / 3.0)[..., None]
    sea = np.array([0.045, 0.085, 0.13]) + deep * [0.07, 0.17, 0.18]
    shore = ease(-0.12, 0.12, z)[..., None]
    paint = Image.fromarray((np.clip(sea * (1 - shore) + land * shore, 0, 1) * 255).astype("u1"))

    # Lines are drawn larger and made smaller, or they would be stairs.
    over = Image.new("RGBA", (wide * FINE, wide * FINE))
    pen, dots = ImageDraw.Draw(over), PER_METRE * FINE
    at = lambda x, z: ((z + HALF) * dots, (HALF - x) * dots)
    water = (74, 128, 142, 255)
    for still in about.get("stills", []):
        pen.polygon([at(*p) for p in still["edge"]], fill=water)
    for stream in about.get("streams", []):
        pen.line([at(p[0], p[2]) for p in stream["line"]], fill=water, width=int(1.8 * dots), joint="curve")
        for pond in ("spring", "pool"):
            pen.polygon([at(*p) for p in stream[pond]["edge"]], fill=water)
    line = []
    for p in [*about["ways"], None]:
        if p is None or line and np.hypot(p[0] - line[-1][0], p[1] - line[-1][1]) > 6:
            if len(line) > 1:
                pen.line([at(*q) for q in line], fill=(214, 184, 138, 235), width=int(1.5 * dots), joint="curve")
            line = []
        if p is not None:
            line.append(p)
    over = over.resize((wide, wide), Image.LANCZOS).filter(ImageFilter.GaussianBlur(0.3))
    paint.paste(over, (0, 0), over)
    paint.quantize(200, dither=Image.Dither.NONE).save(out, optimize=True)
    print(out, wide, out.stat().st_size)


if __name__ == "__main__":
    main()
