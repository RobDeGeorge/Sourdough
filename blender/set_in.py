"""Set a place made by hand into a large land that is already baked in tiles.

    python3 blender/set_in.py <place> <land> <new area> "Its name"

The place keeps the ground it was made with, and all that stands on it. The
land gives way: at the edge of the place it takes the place's own heights and
ground, and what that changes fades out over FADE metres. The place's own far
ground, sea and woods stay behind; the land is there now. No Blender needed.
Only for the middle of a land so far."""

import json
import os
import struct
import sys
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from bake_tiles import far, pack

AREAS = Path(__file__).resolve().parents[1] / "assets/areas"
FADE = 52.0
LEFT_BEHIND = ("Ground_Far", "Sea_Far", "Woods_Far")


def read(file):
    raw = file.read_bytes()
    n = struct.unpack_from("<I", raw, 12)[0]
    return json.loads(raw[20:20 + n]), raw[20 + n:]


def numbers(g, rest, accessor):
    a = g["accessors"][accessor]
    view = g["bufferViews"][a["bufferView"]]
    wide = {"VEC3": 3, "VEC4": 4}[a["type"]]
    at = 8 + view.get("byteOffset", 0) + a.get("byteOffset", 0)
    assert "byteStride" not in view, "numbers of several kinds lie mixed"
    out = np.frombuffer(rest, {5126: "<f4", 5123: "<u2"}[a["componentType"]], a["count"] * wide, at).reshape(-1, wide)
    return out / 65535.0 if a["componentType"] == 5123 else out.astype(float)


def ground(g, rest, step):
    """Heights and cover of the place's own ground, rows running towards the sea as in the tiles."""
    node = next(n for n in g["nodes"] if n.get("name") == "Ground")
    assert not {"translation", "rotation", "scale"} & node.keys(), "the ground has been moved"
    part, = g["meshes"][node["mesh"]]["primitives"]
    p, c = (numbers(g, rest, part["attributes"][k]) for k in ("POSITION", "COLOR_0"))
    half = p[:, 0].max()
    side = round(2 * half / step) + 1
    assert len(p) == side * side, "the ground is no whole square of points"
    p, cover = p.reshape(side, side, 3), c.reshape(side, side, 4)
    # Within, make_land.py moves points about a little; the edge must be exact.
    line = np.arange(side) * step - half
    off = max(np.abs(q - w).max() for q, w in ((p[0, :, 0], line), (p[-1, :, 0], line), (p[:, 0, 2], -line), (p[:, -1, 2], -line)))
    assert off < 1e-3 and np.abs(p[..., 0] - line).max() < 2 * step, "the points are not in rows"
    z = p[..., 1].copy()
    return half, z, cover


def place_of(tx, ty, points):
    """Where a tile's points lie among those of the four."""
    x, y = (tx + 1) * (points - 1), (ty + 1) * (points - 1)
    return np.s_[y:y + points, x:x + points]


def main():
    place, land, new, name = AREAS / sys.argv[1], AREAS / sys.argv[2], AREAS / sys.argv[3], sys.argv[4]
    plan = json.loads((land / "tiles/tiles.json").read_text())
    points, tile, low, high = plan["points"], plan["tile"], plan["low"], plan["high"]
    step = tile / (points - 1)
    g, rest = read(place / "scene.glb")
    half, own, own_cover = ground(g, rest, step)
    assert half + FADE + 2 < tile, "it would reach past the four tiles in the middle"
    (new / "tiles").mkdir(parents=True, exist_ok=True)

    # The four tiles round the middle as one.
    side = 2 * (points - 1) + 1
    z, cover, up = np.zeros((side, side)), np.zeros((side, side, 4)), np.zeros((side, side, 2))
    for tx in (-1, 0):
        for ty in (-1, 0):
            raw = (land / f"tiles/{tx}_{ty}.land").read_bytes()
            at = place_of(tx, ty, points)
            n = points * points
            z[at] = np.frombuffer(raw[:2 * n], "<u2").reshape(points, points) / 65535 * (high - low) + low
            up[at] = np.frombuffer(raw[2 * n:6 * n], "<i2").reshape(points, points, 2) / 32767
            cover[at] = np.frombuffer(raw[6 * n:], np.uint8).reshape(points, points, 4) / 255
    line = np.arange(side) * step - tile
    X, Y = np.meshgrid(line, line)
    # The nearest point of the place, and how far off it is.
    nx, ny = np.clip(X, -half, half), np.clip(Y, -half, half)
    away = np.hypot(X - nx, Y - ny)
    i, j = np.round((nx + half) / step).astype(int), np.round((ny + half) / step).astype(int)
    a, b = np.round((nx + tile) / step).astype(int), np.round((ny + tile) / step).astype(int)
    t = np.clip(1 - away / FADE, 0, 1)
    t = t * t * (3 - 2 * t)
    gap = own[j, i] - z[b, a]
    edge = away == 0
    edge[1:-1, 1:-1] &= ~(edge[:-2, 1:-1] & edge[2:, 1:-1] & edge[1:-1, :-2] & edge[1:-1, 2:])
    print(f"at the edge the land stood off by {np.abs(gap[edge]).mean():.2f} m on average, {np.abs(gap[edge]).max():.2f} at most")
    z = z + gap * t
    t = np.clip(1 - away / 9.0, 0, 1)[..., None]
    cover = cover * (1 - t) + own_cover[j, i] * t
    gy, gx = np.gradient(z, step)
    slope = np.stack([-gx, -gy], -1) / np.sqrt(1 + gx * gx + gy * gy)[..., None]
    changed = away < FADE + 1
    up[changed] = slope[changed]

    for f in (land / "tiles").glob("*_*.land"):
        to = new / "tiles" / f.name
        to.unlink(missing_ok=True)
        tx, ty = map(int, f.stem.split("_"))
        if tx in (-1, 0) and ty in (-1, 0):
            at = place_of(tx, ty, points)
            to.write_bytes(pack(z[at], up[at], cover[at]))
        else:
            os.link(f, to)
    far(new / "tiles", plan["size"], points)
    (new / "tiles/tiles.json").write_text(json.dumps(plan) + "\n")
    grown = new / "tiles/growing.glb"
    grown.unlink(missing_ok=True)
    os.link(land / "tiles/growing.glb", grown)

    # The scene without its far parts. Their numbers stay in the file, unused.
    drop = {k for k, n in enumerate(g["nodes"]) if n.get("name", "").startswith(LEFT_BEHIND)}
    for s in g["scenes"]:
        s["nodes"] = [k for k in s["nodes"] if k not in drop]
    text = json.dumps(g, separators=(",", ":")).encode()
    text += b" " * (-len(text) % 4)
    (new / "scene.glb").write_bytes(b"glTF" + struct.pack("<IIII", 2, 20 + len(text) + len(rest), len(text), 0x4E4F534A) + text + rest)
    layout = json.loads((place / "layout.json").read_text())
    layout["bounds"] = json.loads((land / "layout.json").read_text())["bounds"]
    (new / "layout.json").write_text(json.dumps(layout) + "\n")
    (new / "lore.json").write_bytes((place / "lore.json").read_bytes())
    about = json.loads((place / "area.json").read_text())
    about |= {"name": name, "tiles": True, "own_ground": half, "strewn": json.loads((land / "area.json").read_text())["strewn"]}
    (new / "area.json").write_text(json.dumps(about, indent=1) + "\n")
    print(f"{len(drop)} far parts left behind; {name} is in {new}")


if __name__ == "__main__":
    main()
