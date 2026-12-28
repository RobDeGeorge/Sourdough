"""Gives the rock at the cave's mouth the daylight of the cliff beside it.

    python3 blender/cave_front.py [cave.glb]

cave.py cannot know how dark the land is in the cutting before the mouth: its front stood there three times
as bright as the cliff, like a pane of glass with a clean edge. Here every corner outside takes the daylight
that the land carries at its height close by, and over the first metres inside that goes over into the cave's
own. Run it after blender/cave.py and after the tiles are baked. Running it twice is refused.
"""
import json, struct, sys
from pathlib import Path
import numpy as np

ROOT = Path(__file__).resolve().parent.parent
GLB = Path(sys.argv[1]) if len(sys.argv) > 1 else ROOT / "assets/things/cave.glb"
TILES = ROOT / "assets/areas/island_cove/tiles"
MARK = "front"
INSIDE = 3.0   # metres in which it goes over into the cave's own light
NEAR = 2.5     # metres round about in which the land is asked

plan = json.loads((TILES / "tiles.json").read_text())
N, WIDE = plan["points"], plan["tile"]
STEP = WIDE / (N - 1)
files = {}


def point(x, z):
    """Height and daylight of the land at one of its points, as `Points` in src/world/tiles.rs reads them."""
    tx, ty = int(np.floor(x / WIDE)), int(np.floor(-z / WIDE))
    raw = files.setdefault((tx, ty), (TILES / f"at_{tx}_{ty}.land").read_bytes())
    k = round((-z - ty * WIDE) / STEP) * N + round((x - tx * WIDE) / STEP)
    return plan["low"] + struct.unpack_from("<H", raw, k * 2)[0] / 65535 * (plan["high"] - plan["low"]), raw[N * N * 6 + k * 4 + 3] / 255


west, _, east, front = plan["hole"]
mouth = np.array([(west + east) / 2, 0, front])
mouth[1] = point(mouth[0], front + 2)[0]
land = np.array([(x, h, z, a) for x in np.arange(-34, 4, STEP) for z in np.arange(front - 6, front + 8, STEP) for h, a in [point(x, z)]])

raw = GLB.read_bytes()
size = struct.unpack_from("<I", raw, 12)[0]
g, data = json.loads(raw[20:20 + size]), bytearray(raw[28 + size:])
if (g["asset"].get("extras") or {}).get(MARK):
    sys.exit("it has that light already")


def view(number, kind, wide):
    a = g["accessors"][number]
    v = g["bufferViews"][a["bufferView"]]
    assert "byteStride" not in v or v["byteStride"] == np.dtype(kind).itemsize * wide
    return np.frombuffer(data, kind, a["count"] * wide, v.get("byteOffset", 0) + a.get("byteOffset", 0)).reshape(-1, wide)


for name in ("Cave_0", "Stones"):
    part = next(m for m in g["meshes"] if m["name"] == name)["primitives"][0]["attributes"]
    at, cover = view(part["POSITION"], "<f4", 3), view(part["COLOR_0"], "<u2", 4)
    for i in np.flatnonzero(at[:, 2] > -INSIDE):
        p = at[i] + mouth
        aside = np.hypot(land[:, 0] - p[0], land[:, 2] - p[2])
        near = np.exp(-(aside / (NEAR / 2)) ** 2 - ((land[:, 1] - p[1]) / 0.8) ** 2) + 1e-9 * np.exp(-aside)
        there = (near * land[:, 3]).sum() / near.sum()
        t = np.clip(-at[i, 2] / INSIDE, 0, 1)
        t = t * t * (3 - 2 * t)
        cover[i, 3] = round((there + (cover[i, 3] / 65535 - there) * t) * 65535)
    out = cover[at[:, 2] > 0, 3] / 65535
    print(name, len(out), "corners before the mouth, daylight now", out.min().round(2), out.mean().round(2), out.max().round(2))
g["asset"]["extras"] = {**(g["asset"].get("extras") or {}), MARK: True}
text = json.dumps(g, separators=(",", ":")).encode()
text += b" " * (-len(text) % 4)
GLB.write_bytes(struct.pack("<4sII", b"glTF", 2, 28 + len(text) + len(data)) + struct.pack("<I4s", len(text), b"JSON") + text + struct.pack("<I4s", len(data), b"BIN\0") + data)
