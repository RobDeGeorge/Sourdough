"""Look at a land before baking it, or after: a map, sections, and three questions.

    python3 blender/look_land.py blender/land/island.py map.png            # the recipe, without rain
    python3 blender/look_land.py blender/land/island.py map.png <tiles>    # what was baked

Can every place in PLACES be walked to from the first? Does the stream run
downhill all the way? How high and how large is the land? Quick: no Blender."""

import importlib.util
import json
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw

sys.path[:0] = [str(Path(__file__).resolve().parent), str(Path(__file__).resolve().parent / "lib")]
from land import Land, smooth

STEEP = np.tan(np.radians(48))  # MAX_SLOPE_DEG in src/player/motion.rs
WADE = -0.9


def recipe_at(path):
    spec = importlib.util.spec_from_file_location("recipe", path)
    r = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(r)
    return r


def reckoned(r, half):
    a = np.arange(-half, half + 1.0)
    land = Land(*np.meshgrid(a, a), seed=r.SEED)
    r.shape(land)
    return a, land.z, land.materials()


def baked(folder, half):
    about = json.loads((folder / "tiles.json").read_text())
    n, tile, low, high = about["points"], about["tile"], about["low"], about["high"]
    every = round((n - 1) / tile)
    a = np.arange(-half, half + 1.0)
    z, ground = np.zeros((len(a), len(a))), np.zeros((len(a), len(a), 4))
    for f in folder.glob("at_*_*.land"):
        tx, ty = map(int, f.stem.split("_")[1:])
        raw = f.read_bytes()
        h = (np.frombuffer(raw, "<u2", n * n).reshape(n, n) / 65535 * (high - low) + low)[::every, ::every]
        c = (np.frombuffer(raw, "u1", n * n * 4, n * n * 6).reshape(n, n, 4) / 255)[::every, ::every]
        ox, oy = int(tx * tile + half), int(ty * tile + half)
        for j in range(tile + 1):
            for_x = np.arange(tile + 1) + ox
            ok = (for_x >= 0) & (for_x < len(a))
            if 0 <= oy + j < len(a):
                z[oy + j, for_x[ok]], ground[oy + j, for_x[ok]] = h[j, ok], c[j, ok]
    ground[..., 3] = 0
    return a, z, ground


def reach(z, start):
    """Where one gets to on foot, one metre at a time."""
    been = np.zeros(z.shape, bool)
    been[start] = True
    edge = [start]
    while edge:
        new = []
        for j, i in edge:
            for dj, di in ((0, 1), (1, 0), (0, -1), (-1, 0), (1, 1), (1, -1), (-1, 1), (-1, -1)):
                b, a = j + dj, i + di
                if 0 <= b < z.shape[0] and 0 <= a < z.shape[1] and not been[b, a] and z[b, a] > WADE and abs(z[b, a] - z[j, i]) <= STEEP * np.hypot(dj, di):
                    been[b, a] = True
                    new.append((b, a))
        edge = new
    return been


def main():
    r, out = recipe_at(sys.argv[1]), sys.argv[2]
    half = int(r.ACROSS * 0.5 + 170)
    a, z, ground = baked(Path(sys.argv[3]), half) if len(sys.argv) > 3 else reckoned(r, half)
    at = lambda p: (int(round(p[1] + half)), int(round(p[0] + half)))
    dry = z > 0
    js, is_ = np.nonzero(dry)
    print(f"{np.ptp(a[is_]):.0f} by {np.ptp(a[js]):.0f} m, {dry.sum() / 1e4:.1f} ha, highest {z.max():.1f} m")
    print("ground, share of the dry land:", {k: round(float(ground[..., i][dry].mean()), 2) for i, k in enumerate(("sand", "grass", "rock"))})
    places = {k: r.far_off(p) for k, p in r.PLACES.items() if k not in r.WITHOUT}
    been = reach(z, at(next(iter(places.values()))))
    for k, p in places.items():
        j, i = at(p)
        near = been[max(j - 4, 0):j + 5, max(i - 4, 0):i + 5].mean()
        print(f"  {k:11} {z[j, i]:6.1f} m  {'on foot' if near > 0.3 else 'NOT REACHED'}")
    print(f"walkable: {been[dry].mean():.0%} of the dry land")
    way = None
    if "stream" not in r.WITHOUT:
        c = r.course()
        gone = np.concatenate([[0], np.cumsum(np.hypot(*np.diff(c[:, :2], axis=0).T))])
        s = np.arange(0, gone[-1], 1.0)
        x, y = (np.interp(s, gone, c[:, k]) + half for k in (0, 1))
        i, j = x.astype(int), y.astype(int)
        fx, fy = x - i, y - j
        way = z[j, i] * (1 - fx) * (1 - fy) + z[j, i + 1] * fx * (1 - fy) + z[j + 1, i] * (1 - fx) * fy + z[j + 1, i + 1] * fx * fy
        # A pool is deeper than its way out; what counts there is the water.
        for w in r.waters(lambda x, y: np.zeros_like(x)):
            mx, high, mz = w["pool"]["middle"]
            in_it = np.hypot(x - half - mx, y - half + mz) < 8
            way = np.where(in_it, np.maximum(way, high - r.FULL), way)
        back = way - np.minimum.accumulate(way)
        print(f"stream: {gone[-1]:.0f} m long, from {way[0]:.1f} to {way[-1]:.1f} m; most it goes up again: {back.max():.2f} m, {s[back.argmax()]:.0f} m from the spring; steepest fall {-np.diff(way).min():.1f} m in one")

    # The map: west (the sea by the cove) on top, north to the right, lit from the upper left.
    gy, gx = np.gradient(z)
    lit = np.clip(0.75 + (-gy - gx) * -0.35, 0.35, 1.25)[..., None]
    land = ground[..., :3] @ np.array([[222, 202, 160], [104, 134, 74], [138, 132, 126]]) + (1 - ground[..., :3].sum(-1, keepdims=True)).clip(0) * 120
    sea = np.array([60, 110, 140]) + smooth(-7, 0, z)[..., None] * np.array([70, 80, 60])
    pic = np.where(dry[..., None], land * lit, sea)
    pic[dry & ~been] = pic[dry & ~been] * 0.45 + np.array([210, 40, 40]) * 0.55
    for step, dark in ((2, 0.93), (10, 0.75)):
        k = np.floor(z / step)
        lines = dry & ((k != np.roll(k, 1, 0)) | (k != np.roll(k, 1, 1)))
        pic[lines] *= dark
    big = 2 if half < 500 else 1
    top = int((half - 60) * 0.6) * big  # open sea by the cove, nothing to see
    im = Image.fromarray(pic.clip(0, 255).astype("uint8")[::-1]).resize((len(a) * big,) * 2, Image.LANCZOS).crop((0, top, len(a) * big, len(a) * big))
    draw = ImageDraw.Draw(im)
    spot = lambda p: ((p[0] + half) * big, (half - p[1]) * big - top)
    draw.rectangle([*spot((-60, 60)), *spot((60, -60))], outline="white")
    if way is not None:
        draw.line([spot(p) for p in r.course()[:, :2]], fill=(40, 90, 200), width=2)
    for k, p in places.items():
        px, py = spot(p)
        draw.ellipse([px - 3, py - 3, px + 3, py + 3], fill="white")
        draw.text((px + 6, py - 6), k, fill="white", stroke_width=2, stroke_fill="black")
    # Sections, three times as high as true.
    x, y = r.far_off(r.HILL)
    px, _ = r.far_off(r.POOL)
    rows = [("across, through the hill", z[int(y + half)]), ("across, through the pool", z[int(r.far_off(r.POOL)[1] + half)]),
            ("from the far shore to the sea, through the hill", z[:, int(x + half)]), ("across, through cape and cove", z[half - 5])]
    if way is not None:
        rows.append(("along the stream", way))
    tall = 150
    sheet = Image.new("RGB", (im.width, im.height + tall * len(rows)), "white")
    sheet.paste(im)
    draw = ImageDraw.Draw(sheet)
    for n, (name, line) in enumerate(rows):
        base = im.height + tall * (n + 1) - 25
        wide = im.width / len(line)
        draw.line([(0, base), (im.width, base)], fill=(90, 140, 190))
        draw.line([(k * wide, base - max(v, -6) * 3 * (big / 2 if n < 4 else 1)) for k, v in enumerate(line)], fill="black", width=2)
        draw.text((8, base - tall + 32), name, fill="black")
    sheet.save(out)


if __name__ == "__main__":
    main()
