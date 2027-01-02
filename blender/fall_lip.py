"""Closes the ground over the way in behind the waterfall (notes 50, 67, 78).

    python3 blender/fall_lip.py [cave.glb]

The land leaves `back` of its plan open from top to bottom; the cliff in things/cave.glb fills that only to
just under the bed of the stream, so the banks on both sides of the lip stood open to the sky. This puts the
ground's own squares back there, above the passage, into `Cave_3`. Run it after blender/cave.py and after
the tiles are baked. And close to the sides of that opening every face gets a back: the land's edge and the
cliff's lie a hand apart there, and through the slit one looked at the cliff from behind, where it is not
drawn, and saw the sky (note 165). On the east side the cliff curves away before it meets the land's edge, and
from close by one saw between the two: there a second skin of the cliff stands behind both, inside the land.
Running it twice is refused.
"""
import json, struct, sys
from pathlib import Path
import numpy as np

ROOT = Path(__file__).resolve().parent.parent
GLB = Path(sys.argv[1]) if len(sys.argv) > 1 else ROOT / "assets/things/cave.glb"
TILES = ROOT / "assets/areas/island_cove/tiles"
PART, MARK, BACKS = "Cave_3", "lip", "backs"
CLOSE = 2.0  # metres from the sides of the opening
BEHIND = np.array([0.5, 0.0, 3.3])  # from the cliff's front to where its second skin stands, inside the land
STRIP = 1.6  # metres of the front, from the east side of the opening, that have one
UNDER = 1.6  # metres it goes down behind the cliff's upper edge, whose sides are ragged

plan = json.loads((TILES / "tiles.json").read_text())
N, WIDE = plan["points"], plan["tile"]
STEP = WIDE / (N - 1)
files = {}


def point(x, z):
    """Height, normal and cover of the land at one of its points, as `Points` in src/world/tiles.rs reads them."""
    tx, ty = int(np.floor(x / WIDE)), int(np.floor(-z / WIDE))
    raw = files.setdefault((tx, ty), (TILES / f"at_{tx}_{ty}.land").read_bytes())
    k = round((-z - ty * WIDE) / STEP) * N + round((x - tx * WIDE) / STEP)
    high = plan["low"] + struct.unpack_from("<H", raw, k * 2)[0] / 65535 * (plan["high"] - plan["low"])
    a, b = (v / 32767 for v in struct.unpack_from("<2h", raw, N * N * 2 + k * 4))
    cover = [v / 255 for v in raw[N * N * 6 + k * 4: N * N * 6 + k * 4 + 4]]
    return np.array([x, high, z, a, max(0, 1 - a * a - b * b) ** 0.5, -b, *cover])


def ground(x, z):
    """Height of the land's surface there, on the same two triangles to a square as `ground` in tiles.rs."""
    i, j = np.floor(x / STEP) * STEP, np.ceil(z / STEP) * STEP
    a, b, c, d = (point(i + p, j - q)[1] for p, q in ((0, 0), (STEP, 0), (STEP, STEP), (0, STEP)))
    u, v = (x - i) / STEP, (j - z) / STEP
    if abs(a - c) > abs(b - d):
        return a + (b - a) * u + (d - a) * v if u + v <= 1 else c + (d - c) * (1 - u) + (b - c) * (1 - v)
    return a + (b - a) * u + (c - b) * v if u >= v else a + (c - d) * u + (d - a) * v


def above(corners, low):
    """What of a triangle lies above a height."""
    out = []
    for p, q in zip(corners, corners[1:] + corners[:1]):
        if p[1] >= low:
            out.append(p)
        if (p[1] >= low) != (q[1] >= low):
            out.append(p + (q - p) * (low - p[1]) / (q[1] - p[1]))
    return [(out[0], out[i], out[i + 1]) for i in range(1, len(out) - 1)]


west, _, east, front = plan["hole"]
mouth = np.array([(west + east) / 2, 0, front])
mouth[1] = point(mouth[0], front + 2)[1]

raw = GLB.read_bytes()
size = struct.unpack_from("<I", raw, 12)[0]
g, data = json.loads(raw[20:20 + size]), bytearray(raw[28 + size:])
mesh = next(m for m in g["meshes"] if m["name"] == PART)
done = mesh.get("extras") or {}
if done.get(BACKS):
    sys.exit("it is in there already")
part = mesh["primitives"][0]


def read(number, kind, wide):
    a = g["accessors"][number]
    v = g["bufferViews"][a["bufferView"]]
    return np.frombuffer(bytes(data), kind, a["count"] * wide, v.get("byteOffset", 0) + a.get("byteOffset", 0)).reshape(-1, wide)


names = part["attributes"]
at, up, cover = read(names["POSITION"], "<f4", 3), read(names["NORMAL"], "<f4", 3), read(names["COLOR_0"], "<u2", 4)
faces = read(part["indices"], "<u2", 1).ravel()
low = mouth[1] + at[:, 1].max() - UNDER

x0, z0, x1, z1 = plan["back"]
said = ""
if not done.get(MARK):
    new = []
    for i in range(round((x1 - x0) / STEP)):
        for j in range(round((z1 - z0) / STEP)):
            x, z = x0 + i * STEP, z1 - j * STEP
            a, b, c, d = point(x, z), point(x + STEP, z), point(x + STEP, z - STEP), point(x, z - STEP)
            # The same diagonal as `ground` in tiles.rs.
            two = [[a, b, d], [b, c, d]] if abs(a[1] - c[1]) > abs(b[1] - d[1]) else [[a, b, c], [a, c, d]]
            new += [t for three in two for t in above(three, low)]
    new = np.array(new).reshape(-1, 10)
    assert len(new), "nothing lies above the cliff"
    at = np.vstack([at, new[:, :3] - mouth])
    up = np.vstack([up, new[:, 3:6] / np.linalg.norm(new[:, 3:6], axis=1, keepdims=True)])
    cover = np.vstack([cover, np.round(new[:, 6:] * 65535)])
    faces = np.concatenate([faces, np.arange(len(at) - len(new), len(at))])
    said = f"{len(new) // 3} triangles over the way in, from {low:.1f} to {new[:, 1].max():.1f} m; "

# How far each corner is from the sides of the opening, seen from above.
x, z = at[:, 0] + mouth[0], at[:, 2] + mouth[2]
out = np.hypot(np.maximum(np.maximum(x0 - x, x - x1), 0), np.maximum(np.maximum(z0 - z, z - z1), 0))
within = np.minimum(np.minimum(abs(x - x0), abs(x - x1)), np.minimum(abs(z - z0), abs(z - z1)))
three = faces.reshape(-1, 3)
look = np.cross(at[three[:, 1]] - at[three[:, 0]], at[three[:, 2]] - at[three[:, 0]])
second = three[((x > x1 - STRIP) & (x < x1 + 0.2) & (z > z0 - 2) & (z < z1))[three].all(1) & (look[:, 2] < 0)]
skin = at[second.ravel()] + BEHIND
# Only in the ground behind the opening: on this side the cliff's corner stands free, and in front of it one would see the skin.
deep = np.array([pz + mouth[2] > z1 + 0.05 and all(py + mouth[1] < ground(px + mouth[0] + a, pz + mouth[2] + b) - 0.05 for a in (-0.02, 0.02) for b in (-0.02, 0.02)) for px, py, pz in skin]).reshape(-1, 3).all(1)
second, skin = second[deep], skin.reshape(-1, 3, 3)[deep]
three = three[np.where(out > 0, out, within)[three].min(1) < CLOSE][:, ::-1]
faces = np.concatenate([faces, (np.arange(three.size) + len(at)).astype(faces.dtype if len(at) + three.size < 65535 else "<u4")])
at, up, cover = (np.vstack([old, sign * old[three.ravel()]]) for old, sign in ((at, 1), (up, -1), (cover, 1)))
# Seen from both sides, as the rest of it.
for way, sign in ((slice(None), 1), (slice(None, None, -1), -1)):
    faces = np.concatenate([faces, (np.arange(second.size) + len(at)).astype(faces.dtype)])
    at, up, cover = np.vstack([at, skin[:, way].reshape(-1, 3)]), np.vstack([up, sign * up[second[:, way].ravel()]]), np.vstack([cover, cover[second[:, way].ravel()]])
assert len(at) < 65535, len(at)


def put(number, values, kind):
    a = g["accessors"][number]
    data.extend(b"\0" * (-len(data) % 4))
    v = g["bufferViews"][a["bufferView"]]
    values = values.astype(kind)
    v["byteOffset"], v["byteLength"] = len(data), values.nbytes
    a["count"], a["byteOffset"] = (values.size if values.ndim == 1 else len(values)), 0
    if "min" in a and values.ndim == 2:
        a["min"], a["max"] = values.min(0).tolist(), values.max(0).tolist()
    data.extend(values.tobytes())


put(names["POSITION"], at, "<f4"); put(names["NORMAL"], up, "<f4"); put(names["COLOR_0"], cover, "<u2"); put(part["indices"], faces, "<u2")
mesh["extras"] = {MARK: True, BACKS: True}
data.extend(b"\0" * (-len(data) % 4))
g["buffers"][0]["byteLength"] = len(data)
text = json.dumps(g, separators=(",", ":")).encode()
text += b" " * (-len(text) % 4)
GLB.write_bytes(struct.pack("<4sII", b"glTF", 2, 28 + len(text) + len(data)) + struct.pack("<I4s", len(text), b"JSON") + text + struct.pack("<I4s", len(data), b"BIN\0") + data)
print(f"{said}{len(three)} triangles have a back, {len(second)} a second skin behind them; the mouth lies at {mouth.round(2).tolist()}")
