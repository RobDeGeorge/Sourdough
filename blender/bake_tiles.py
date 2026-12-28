"""Bake a large land into tiles the game loads as you walk. No Blender needed.

    python3 blender/bake_tiles.py <recipe.py> <out folder> [--only x0 y0 x1 y1 | --together]

Rain has to be worked out over wide ground, or every tile would show its edges.
So it falls on regions that overlap, each with its own seed, and what each
region wears away fades out towards its edge as its neighbour's fades in. A
tile comes out the same whichever order, and whichever others, are baked.

`at_<x>_<y>.land` is one tile: heights, then which
way is up, then sand, grass, rock and openness.
`far.land` is the whole land again in coarser squares, for what is far away:
all of it in one patch, then four, then so on down to twice a tile. A patch is
always PATCH steps wide. Rows run towards the sea, as in Blender.
"""

import argparse
import importlib.util
import json
import math
import struct
import sys
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent / "lib"))
from land import Land, smooth

TILE = 128  # metres
REGION = 128  # metres between the middles of regions
DROPS = 3.5  # to a square metre, as in the cove
PATCH = 64  # steps to a side of whatever the game draws as one piece
LOW, HIGH = -40.0, 215.0  # what 16 bits of height span: 4 mm steps


BLOCK = 32  # metres
known = {}


def block(recipe, i, j):
    """A square of the bare land, worked out once: regions and tiles overlap about six
    times over. The deep sea bed is known every 4 m and straight between."""
    if (i, j) not in known:
        def shaped(at):
            land = Land(*np.meshgrid(at + i * BLOCK, at + j * BLOCK), seed=recipe.SEED)
            recipe.shape(land)
            full = lambda v: np.broadcast_to(0.0 if v is None else v, land.x.shape)
            return [land.z, full(land.stone), full(land.sand_top), full(land.path_weight)]
        rough, fine = np.arange(0, BLOCK + 1, 4.0), np.arange(0, BLOCK, recipe.STEP)
        have = shaped(rough)
        if have[0].max() > -5:
            have = shaped(fine)
        else:
            row = lambda v: np.array([np.interp(fine, rough, line) for line in v])
            have = [row(row(v).T).T for v in have]
        known[i, j] = [np.array(v, np.float64) for v in have]
    return known[i, j]


def grid(recipe, x0, y0, x1, y1):
    s = recipe.STEP
    a, b = (np.arange(round(v0 / s), round(v1 / s) + 1) for v0, v1 in ((x0, x1), (y0, y1)))
    land = Land(*np.meshgrid(a * s, b * s), seed=recipe.SEED)
    if not getattr(recipe, "BY_PLACE", False):
        recipe.shape(land)
        return land
    n = round(BLOCK / s)
    out = np.zeros((4, len(b), len(a)))
    for j in range(b[0] // n, b[-1] // n + 1):
        for i in range(a[0] // n, a[-1] // n + 1):
            ia, ib = np.flatnonzero(a // n == i), np.flatnonzero(b // n == j)
            part = block(recipe, i, j)
            for k in range(4):
                out[k][np.ix_(ib, ia)] = part[k][np.ix_(b[ib] - j * n, a[ia] - i * n)]
    land.z, land.stone, land.sand_top, land.path_weight = out
    land.water = recipe.WATER
    return land


class Rain:
    """What the rain takes and leaves, region by region, kept for the neighbours."""

    def __init__(self, recipe):
        self.recipe, self.kept = recipe, {}

    def region(self, i, j):
        if (i, j) not in self.kept:
            # Twice as wide as they are apart; 16 m more, where drops run in.
            r, more = REGION, 16
            cx, cy = i * r, j * r
            land = grid(self.recipe, cx - r - more, cy - r - more, cx + r + more, cy + r + more)
            before = land.z.copy()
            land.seed = (self.recipe.SEED * 1_000_003 + i * 7919 + j * 104_729) % (2**31)
            wide = 2 * (r + more)
            # Out at sea no rain reaches the ground, and it would take as long as on land.
            if before.max() > (-math.inf if land.water is None else land.water - 2.0):
                land.erode(int(wide * wide * DROPS))
            m = round(more / self.recipe.STEP)
            self.kept[i, j] = (land.z - before)[m:-m, m:-m].astype(np.float32)
        return self.kept[i, j]

    def over(self, land):
        r, s = REGION, self.recipe.STEP
        out, total = np.zeros_like(land.z), np.zeros_like(land.z)
        X, Y = land.x[0], land.y[:, 0]
        for i in range(int(np.floor(X[0] / r)), int(np.ceil(X[-1] / r)) + 1):
            for j in range(int(np.floor(Y[0] / r)), int(np.ceil(Y[-1] / r)) + 1):
                ix = np.flatnonzero(np.abs(X - i * r) < r)
                iy = np.flatnonzero(np.abs(Y - j * r) < r)
                if not len(ix) or not len(iy):
                    continue
                a = np.round((X[ix] - (i - 1) * r) / s).astype(int)
                b = np.round((Y[iy] - (j - 1) * r) / s).astype(int)
                fade = lambda v, c: np.cos(np.abs(v - c) / r * np.pi / 2) ** 2
                w = fade(Y[iy], j * r)[:, None] * fade(X[ix], i * r)[None]
                out[np.ix_(iy, ix)] += self.region(i, j)[np.ix_(b, a)] * w
                total[np.ix_(iy, ix)] += w
        assert np.allclose(total, 1), "regions do not cover the land"
        land.z = land.z + out


def tile(recipe, rain, tx, ty):
    """Heights and ground of one tile, its far edges shared with its neighbours."""
    s, skirt = recipe.STEP, 32  # points: what slope and shade look at round about
    land = grid(recipe, tx * TILE - skirt * s, ty * TILE - skirt * s, (tx + 1) * TILE + skirt * s, (ty + 1) * TILE + skirt * s)
    rain.over(land)
    if hasattr(recipe, "after"):
        recipe.after(land)
    cut = np.s_[skirt:-skirt, skirt:-skirt]
    cover = np.concatenate([land.materials()[..., :3], land.openness()[..., None]], -1)[cut]
    gy, gx = np.gradient(land.z, s)
    up = np.stack([-gx, -gy], -1) / np.sqrt(1 + gx * gx + gy * gy)[..., None]
    return land.z[cut], up[cut], cover


def pack(z, up, cover):
    high = np.clip(np.round((z - LOW) / (HIGH - LOW) * 65535), 0, 65535).astype("<u2")
    return high.tobytes() + np.round(up * 32767).astype("<i2").tobytes() + np.round(np.clip(cover, 0, 1) * 255).astype(np.uint8).tobytes()


def among(sums, side, every):
    """What the land is made of round every so-manyeth point: a path is narrower than
    they are apart, and would come and go. It shows a little wider than it is, as in
    `trodden` of tiles.rs."""
    at = np.arange(0, side, every)
    low, top = np.maximum(at - every // 2, 0), np.minimum(at + every // 2, side - 1) + 1
    pick = lambda a, b: sums[np.ix_(a, b)]
    mean = (pick(top, top) - pick(low, top) - pick(top, low) + pick(low, low)) / ((top - low)[:, None, None] * (top - low)[None, :, None] * 255)
    path = np.clip(1 - mean[..., :3].sum(-1, keepdims=True), 0, 1)
    mean[..., :3] *= (1 - np.minimum(path * 1.6, 1)) / np.maximum(1 - path, 0.001)
    return np.round(np.clip(mean, 0, 1) * 255).astype(np.uint8)


def far(out, size, points):
    """Every so-manyeth point of the tiles, so distant land stands just where the near land will."""
    step = TILE / (points - 1)
    across = size // TILE
    side = across * (points - 1) + 1
    high, up, cover = np.zeros((side, side), "<u2"), np.zeros((side, side, 2), "<i2"), np.zeros((side, side, 4), np.uint8)
    for f in sorted(out.glob("at_*_*.land")):
        tx, ty = map(int, f.stem.split("_")[1:])
        raw = f.read_bytes()
        x, y = ((v + across // 2) * (points - 1) for v in (tx, ty))
        at = np.s_[y:y + points, x:x + points]
        high[at] = np.frombuffer(raw[:2 * points**2], "<u2").reshape(points, points)
        up[at] = np.frombuffer(raw[2 * points**2:6 * points**2], "<i2").reshape(points, points, 2)
        cover[at] = np.frombuffer(raw[6 * points**2:], np.uint8).reshape(points, points, 4)
    parts, wide = [], size
    sums = np.pad(cover.astype(np.int64).cumsum(0).cumsum(1), ((1, 0), (1, 0), (0, 0)))
    while wide > TILE:
        every, reach = round(wide / PATCH / step), round(wide / step)
        seen = among(sums, side, every)
        for y in range(0, side - 1, reach):
            for x in range(0, side - 1, reach):
                at = np.s_[y:y + reach + 1:every, x:x + reach + 1:every]
                parts.append(high[at].tobytes() + up[at].tobytes() + seen[y // every:(y + reach) // every + 1, x // every:(x + reach) // every + 1].tobytes())
        wide //= 2
    (out / "far.land").write_bytes(b"".join(parts))
    print(f"far land: {len(parts)} patches")


def baked(out, size, points):
    """The height of the baked land at any places: ground(x, y)."""
    step, across = TILE / (points - 1), size // TILE
    side = across * (points - 1) + 1
    high = np.zeros((side, side), np.float32)
    for f in sorted(out.glob("at_*_*.land")):
        x, y = ((int(v) + across // 2) * (points - 1) for v in f.stem.split("_")[1:])
        high[y:y + points, x:x + points] = np.frombuffer(f.read_bytes()[:2 * points**2], "<u2").reshape(points, points) / 65535 * (HIGH - LOW) + LOW

    def ground(x, y):
        x, y = (np.clip((np.asarray(v) + size / 2) / step, 0, side - 1.001) for v in (x, y))
        i, j = x.astype(int), y.astype(int)
        u, v = x - i, y - j
        return (high[j, i] * (1 - u) + high[j, i + 1] * u) * (1 - v) + (high[j + 1, i] * (1 - u) + high[j + 1, i + 1] * u) * v
    return ground


def calm(out, size, points, water, step=8):
    """How much of the open sea gets to each place, 0 to 100, every `step` metres; row by
    row along the recipe's x. Swell comes from the west, which is up in y;
    behind the island little of it is left, in a lagoon nothing."""
    every, across = round(step / (TILE / (points - 1))), size // TILE
    side = size // step + 1
    dry = np.zeros((side, side), bool)
    for f in sorted(out.glob("at_*_*.land")):
        tx, ty = map(int, f.stem.split("_")[1:])
        high = np.frombuffer(f.read_bytes()[:2 * points**2], "<u2").reshape(points, points)[::every, ::every]
        x, y = ((v + across // 2) * TILE // step for v in (tx, ty))
        dry[y:y + len(high), x:x + len(high)] = high / 65535 * (HIGH - LOW) + LOW > water
    y, x = np.mgrid[:side, :side]
    got, most = np.zeros((side, side)), 0.0
    for a in np.arange(24) / 24 * 2 * np.pi:
        free = np.ones((side, side), bool)
        for far in range(1, 240 // step + 1):
            i, j = np.round(y + np.sin(a) * far).astype(int), np.round(x + np.cos(a) * far).astype(int)
            on = (i >= 0) & (j >= 0) & (i < side) & (j < side)
            free &= ~(on & dry[np.clip(i, 0, side - 1), np.clip(j, 0, side - 1)])
        much = max(np.sin(a), 0) + 0.2
        got, most = got + free * much, most + much
    got = smooth(0.06, 0.6, got / most)
    # A beach has the surf of the water before it.
    pad = np.pad(np.stack([got * ~dry, ~dry * 1.0]), ((0, 0), (1, 1), (1, 1)))
    near = sum(np.roll(pad, (i, j), (1, 2)) for i in (-1, 0, 1) for j in (-1, 0, 1))[:, 1:-1, 1:-1]
    got = np.where(dry, near[0] / np.maximum(near[1], 1), got)
    return {"step": step, "open": [int(v) for v in np.round(got * 100).ravel()]}


def area_files(folder, recipe):
    """What an area without a .blend still needs: a scene with nothing in it, and a layout."""
    x, y = recipe.START
    here = grid(recipe, x - 8, y - 8, x + 8, y + 8)
    z = float(here.z[here.z.shape[0] // 2, here.z.shape[1] // 2])
    half = recipe.SIZE / 2
    text = json.dumps({"asset": {"version": "2.0"}, "scene": 0, "scenes": [{"nodes": [0]}], "nodes": [{"name": "Nothing"}]}).encode()
    text += b" " * (-len(text) % 4)
    (folder / "scene.glb").write_bytes(b"glTF" + struct.pack("<IIII", 2, 20 + len(text), len(text), 0x4E4F534A) + text)
    (folder / "layout.json").write_text(json.dumps({
        "bounds": {"min_x": -half, "max_x": half, "min_z": -half, "max_z": half},
        "spawns": {"start": {"pos": [x, round(z + 0.8, 2), -y], "facing": [0.3, 0.1, 1.0]}},
        "lights": [], "beacons": [], "interactables": [], "solids": {}}) + "\n")


def main():
    p = argparse.ArgumentParser()
    p.add_argument("recipe", type=Path)
    p.add_argument("out", type=Path)
    p.add_argument("--only", type=int, nargs=4, metavar=("X0", "Y0", "X1", "Y1"))
    p.add_argument("--together", action="store_true", help="the tiles are there: only far.land and tiles.json")
    p.add_argument("--missing", action="store_true", help="leave the tiles that are there; not after changing the recipe")
    a = p.parse_args()
    spec = importlib.util.spec_from_file_location("recipe", a.recipe)
    recipe = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(recipe)
    n = recipe.SIZE // TILE // 2
    x0, y0, x1, y1 = a.only or (-n, -n, n, n)
    if a.together:
        y1 = y0
    a.out.mkdir(parents=True, exist_ok=True)
    rain = Rain(recipe)
    for ty in range(y0, y1):
        for tx in range(x0, x1):
            file = a.out / f"at_{tx}_{ty}.land"
            if a.missing and file.exists():
                continue
            z, up, cover = tile(recipe, rain, tx, ty)
            # Whole or not at all, so a bake that was stopped can go on.
            file.with_suffix(".new").write_bytes(pack(z, up, cover))
            file.with_suffix(".new").replace(file)
            print(f"tile {tx} {ty}: {z.min():.1f} to {z.max():.1f} m", flush=True)
        # Rows behind are not asked for again.
        rain.kept = {k: v for k, v in rain.kept.items() if k[1] >= ty}
    points = round(TILE / recipe.STEP) + 1
    if a.only:
        return  # part of the land: the whole of it is put together at the end
    far(a.out, recipe.SIZE, points)
    area_files(a.out.parent, recipe)
    (a.out / "tiles.json").write_text(json.dumps(
        {"size": recipe.SIZE, "patch": PATCH, "tile": TILE, "points": points, "low": LOW, "high": HIGH, "water": recipe.WATER,
         "calm": calm(a.out, recipe.SIZE, points, recipe.WATER),
         "places": recipe.places() if hasattr(recipe, "places") else [],
         "ways": recipe.ways() if hasattr(recipe, "ways") else [],
         "hole": recipe.hole() if hasattr(recipe, "hole") else None,
         "back": recipe.back() if hasattr(recipe, "back") else None,
         "stills": recipe.stills(baked(a.out, recipe.SIZE, points)) if hasattr(recipe, "stills") else [],
         "streams": recipe.waters(baked(a.out, recipe.SIZE, points)) if hasattr(recipe, "waters") else []}) + "\n")


if __name__ == "__main__":
    main()
