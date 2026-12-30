"""Set a place made by hand into a large land that is already baked in tiles.

    python3 blender/set_in.py <place> <land> <new area> "Its name"

The place keeps the ground it was made with, and all that stands on it. The
land gives way: at the edge of the place it takes the place's own heights and
ground, and what that changes fades out over FADE metres. The place's own far
ground, sea and woods stay behind; the land is there now. No Blender needed.
Only for the middle of a land so far.

Things from other places come along too: see BROUGHT. The land's open places
(`places` in its recipe) get names one can go to."""

import json
import os
import struct
import sys
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from bake_tiles import baked, far, pack

AREAS = Path(__file__).resolve().parents[1] / "assets/areas"
FADE = 52.0
ROUND_IT = 14.0  # metres in which an open place runs out into the land about it
# Loose things that stand in the yard of the smithy; they were the old workshop's, a place of its own until note 74.
# The file, names that begin so, the open place they go to, what lay in their middle.
BROUGHT = [("yard_things.json", "Prop_", "workshop", (-0.1, 3.8))]  # beside the path, not on it
# What a place is called in the game, where that is not its name in the land's recipe.
CALLED = {"workshop": "smithy"}
# From the beach path to where the land's own path begins, between the trees; in Blender's
# directions. Found by target/scratch/join.py: the most level way that misses every trunk.
JOIN = [(1.2, -2.8), (-0.4, -6.0), (-2.0, -9.5), (-2.4, -12.5), (-1.7, -16.5), (-1.9, -19.5), (-1.5, -22.5), (-0.6, -25.5), (0.2, -28.5), (2.0, -32.5),
        (3.3, -36.0), (3.6, -40.0), (3.3, -44.5), (2.5, -48.0), (2.4, -51.5), (1.2, -55.0), (-0.7, -57.8), (-2.0, -60.0)]
JOIN_WIDE = 1.25
# Bare earth where people work, in an open place: metres north and east of its middle, half its
# length and width that way, and how far it runs out into the turf. blender/yard.py has what stands there.
FROM = {"cave": ((-14.5, 201.0), [-16.0, 5.8, 189.0]), "camp": ((118.1, 221.4), [126.0, 7.9, 220.5]),
        "well": ((164.3, 130.6), [161.0, 1.95, 135.5])}  # where one arrives, and what one looks at then
SEAMS = [((58, 60), 19, 0.75)]  # north and east, how far round, how much less turf
TRODDEN = {"workshop": [(-4.1, 6.6, 4.6, 3.6, 0.9), (-7.6, 1.6, 1.5, 1.7, 1.2), (6.9, -6.5, 3.05, 3.05, 0.5)]}
# Note 46: the camp fire over the eastern sea is the cove's, laid once more: stones, coals and logs. Where, x and z
# (CAMP_FIRE in blender/land/island.py), and how far it is turned, so that nobody sees the two are alike.
CAMP_FIRE, CAMP_TURN = (126.2, 221.7), 2.4
# Driftwood to put on it: which stick, x and z from the fire, how high, how it is turned, how large.
CAMP_WOOD = [(1, 1.75, -1.10, 0.03, 0.3, 1.2), (3, 1.85, -0.94, 0.03, 0.4, 1.25), (5, 1.68, -0.78, 0.03, 0.2, 1.05), (2, 1.80, -1.02, 0.12, 0.5, 1.2),
             (6, 1.74, -0.86, 0.12, 0.25, 1.0), (4, 1.78, -0.94, 0.21, 0.35, 1.25), (1, 1.30, -1.35, 0.03, 1.5, 0.9)]
# Plan 5: the cove's rowing boat once more, pulled up on the lagoon's north shore: x and z, how far it is turned, how far it
# leans on its bilge. The bow, its -z, looks up the beach. There the sand is dry above the highest tide, 0.52 m; further
# west turf comes down as far as the water, and it lay in the grass.
BEACHED = ((174.5, 102.8), 0.2, 0.20)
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


def join(half, step, cover):
    """Lay the path JOIN over the place's own ground: only its paint, for it runs level enough.
    Changes `cover`, and gives back the paint as the scene has it."""
    line = np.array(JOIN)
    for _ in range(3):  # corners cut off
        a, b = line[:-1], line[1:]
        line = np.concatenate([line[:1], np.stack([a * 0.75 + b * 0.25, a * 0.25 + b * 0.75], 1).reshape(-1, 2), line[-1:]])
    at = np.arange(cover.shape[0]) * step - half
    X, Y = np.meshgrid(at, at)
    off = np.full(X.shape, 1e9)
    for (ax, ay), (bx, by) in zip(line[:-1], line[1:]):
        dx, dy = bx - ax, by - ay
        t = np.clip(((X - ax) * dx + (Y - ay) * dy) / max(dx * dx + dy * dy, 1e-9), 0, 1)
        off = np.minimum(off, np.hypot(X - ax - t * dx, Y - ay - t * dy))
    k = np.clip((off - JOIN_WIDE * 0.35) / (JOIN_WIDE * 0.65), 0, 1)
    cover[..., :3] *= (k * k * (3 - 2 * k))[..., None]
    return np.round(cover * 65535).astype("<u2").tobytes()


def number(data):
    """A number for all the bytes of a file, the same as `number` in src/area.rs. By it the game
    sees that the island was made with the cove that lies beside it."""
    words = np.frombuffer(data + b"\0" * (-len(data) % 8), "<u8")
    return (len(data) + int((words * np.arange(1, 2 * len(words), 2, dtype="<u8")).sum(dtype="<u8"))) % 2**64


def borrow(g, file, paint):
    """The scene as a file of its own that keeps only what is new, the paint of the ground. All
    other numbers it takes out of the place's own scene.glb, `file`: 55 MB that would otherwise be
    stored, sent and packed twice. So it goes with that very file and no other: scripts/island."""
    whole = file.read_bytes()
    begins = 20 + struct.unpack_from("<I", whole, 12)[0] + 8
    assert whole[begins - 4:begins] == b"BIN\0" and len(g["buffers"]) == 1 and "uri" not in g["buffers"][0]
    # The first is the one in the file itself.
    g["buffers"] = [{"byteLength": len(paint)}, {"byteLength": len(whole), "uri": f"../{file.parent.name}/{file.name}"}]
    for view in g["bufferViews"]:
        view["buffer"], view["byteOffset"] = 1, view.get("byteOffset", 0) + begins
    node = next(n for n in g["nodes"] if n.get("name") == "Ground")
    a = g["accessors"][g["meshes"][node["mesh"]]["primitives"][0]["attributes"]["COLOR_0"]]
    a["bufferView"] = len(g["bufferViews"])
    a.pop("byteOffset", None)
    g["bufferViews"].append({"buffer": 0, "byteOffset": 0, "byteLength": len(paint), "target": 34962})
    text = json.dumps(g, separators=(",", ":")).encode()
    text += b" " * (-len(text) % 4)
    paint += b"\0" * (-len(paint) % 4)
    return b"glTF" + struct.pack("<IIII", 2, 28 + len(text) + len(paint), len(text), 0x4E4F534A) + text + struct.pack("<I", len(paint)) + b"BIN\0" + paint


def place_of(tx, ty, points):
    """Where a tile's points lie among those of the four."""
    x, y = (tx + 1) * (points - 1), (ty + 1) * (points - 1)
    return np.s_[y:y + points, x:x + points]


def less_turf(cover, x, y):
    """Where the edge of the turf ran along the seam for twenty metres it changed there from a shaped
    rim to a painted one, in a straight line. Moved outwards, it crosses the seam in one spot."""
    out = cover.copy()
    for (north, east), wide, much in SEAMS:
        d = np.hypot(x - north, y + east) / wide
        t = np.clip(1 - d, 0, 1)
        gone = np.minimum(out[..., 1], much * t * t * (3 - 2 * t))
        out[..., 1] -= gone
        out[..., 0] += gone
    return out


def steps(tiles, points, low, high):
    """The highest step in the ground where two tiles meet, in metres."""
    n, worst = points * points, 0.0
    z = {}
    for f in tiles.glob("at_*_*.land"):
        z[tuple(map(int, f.stem.split("_")[1:]))] = np.frombuffer(f.read_bytes()[:2 * n], "<u2").reshape(points, points) / 65535 * (high - low) + low
    for (x, y), own in z.items():
        for other, a, b in ((z.get((x + 1, y)), np.s_[:, -1], np.s_[:, 0]), (z.get((x, y + 1)), np.s_[-1], np.s_[0])):
            if other is not None:
                worst = max(worst, float(np.abs(own[a] - other[b]).max()))
    return worst


def bring(g, layout, places, ground):
    """Things the place has a model of itself, by the model's name; so nothing is stored twice."""
    models = {m["name"]: k for k, m in enumerate(g["meshes"])}
    count = 0
    for source, begin, to, (cx, cz) in BROUGHT:
        spot = next((p for p in places if p.get("name") == to), None)
        if spot is None:
            continue
        for n in json.loads((AREAS.parents[1] / "blender/shapes" / source).read_text()):
            x, high, z = n["translation"]
            x, z = x - cx + spot["at"][0], z - cz + spot["at"][1]
            # Those that lay on others stay on them; the lot is let down on the ground.
            thing = {k: v for k, v in n.items() if k in ("rotation", "scale")}
            name = f"{begin}{to}_{n['name'][len(begin):]}"
            thing |= {"name": name, "mesh": models[n["model"]],
                      "translation": [x, float(ground(x, -z)) + 0.32 + max(high, 0), z]}
            g["scenes"][0]["nodes"].append(len(g["nodes"]))
            g["nodes"].append(thing)
            layout["solids"][name] = n["solid"]
            count += 1
    return count


def camp(g, layout, ground):
    """The cove's camp fire once more: see CAMP_FIRE. Its models are the cove's own, so nothing is stored twice."""
    hearth = next(l for l in layout["lights"] if l["name"] == "hearth_campfire")
    hx, _, hz = hearth["pos"]
    (cx, cz), c, s = CAMP_FIRE, np.cos(CAMP_TURN), np.sin(CAMP_TURN)

    def put(name, node, solid):
        layout["solids"][name] = solid
        g["scenes"][0]["nodes"].append(len(g["nodes"]))
        g["nodes"].append(node | {"name": name})

    def spun(turn, q=(0, 0, 0, 1)):
        """That turn about the upright, after the turn `q`."""
        (x, y, z, w), a, b = q, np.sin(turn / 2), np.cos(turn / 2)
        return [float(v) for v in (b * x + a * z, b * y + a * w, b * z - a * x, b * w - a * y)]

    count = 0
    for n in list(g["nodes"]):
        name = n.get("name", "")
        if not name.startswith(("Fire_Stone_", "Fire_Coals", "Fire_Logs")):
            continue
        x, y, z = n.get("translation", [0, 0, 0])
        # Coals and logs have their numbers from the middle of the cove, the stones from their own.
        far_ = "translation" not in n
        ox, oz = (hx, hz) if far_ else (x, z)
        rise = -float(ground(ox, -oz)) + (0 if far_ else y)
        dx, dz = x - hx, z - hz
        tx, tz = cx + c * dx + s * dz, cz - s * dx + c * dz
        own = float(ground(*((cx, -cz) if far_ else (tx, -tz))))
        put("Camp_" + name, {"mesh": n["mesh"], "translation": [tx, own + rise, tz], "rotation": spun(CAMP_TURN, n.get("rotation", (0, 0, 0, 1)))}
            | ({"scale": n["scale"]} if "scale" in n else {}), layout["solids"][name])
        count += 1
    models = {m["name"]: k for k, m in enumerate(g["meshes"])}
    for k, (which, north, east, up, turn, size) in enumerate(CAMP_WOOD):
        x, z = cx + north, cz + east
        put(f"stick_camp_{k}", {"mesh": models[f"stick_{which}"], "translation": [x, float(ground(x, -z)) + up, z], "rotation": spun(turn), "scale": [size] * 3},
            {"shape": "loose", "density": 500.0})
    # Last of all: the 24 lamps painted.wesl knows are given away, and this one is the engine's (src/world/lights.rs).
    high = hearth["pos"][1] - float(ground(hx, -hz))
    layout["lights"].append(hearth | {"name": "camp_fire", "pos": [cx, round(float(ground(cx, -cz)) + high, 3), cz]})
    return count + len(CAMP_WOOD)


def turned(q):
    x, y, z, w = q
    return np.array([[1 - 2 * (y * y + z * z), 2 * (x * y - z * w), 2 * (x * z + y * w)],
                     [2 * (x * y + z * w), 1 - 2 * (x * x + z * z), 2 * (y * z - x * w)],
                     [2 * (x * z - y * w), 2 * (y * z + x * w), 1 - 2 * (x * x + y * y)]])


def as_turn(m):
    """The quaternion of a turn, by its largest part."""
    k = np.array([[m[0, 0] - m[1, 1] - m[2, 2], 0, 0, 0], [m[0, 1] + m[1, 0], m[1, 1] - m[0, 0] - m[2, 2], 0, 0],
                  [m[0, 2] + m[2, 0], m[1, 2] + m[2, 1], m[2, 2] - m[0, 0] - m[1, 1], 0],
                  [m[2, 1] - m[1, 2], m[0, 2] - m[2, 0], m[1, 0] - m[0, 1], m[0, 0] + m[1, 1] + m[2, 2]]]) / 3
    return [float(v) for v in np.linalg.eigh(k)[1][:, -1]]


def beach(g, rest, layout, ground):
    """The boat on the lagoon's sand, its oars laid inside: see BEACHED."""
    (x, z), way, lean = BEACHED
    named = {n["name"]: n for n in g["nodes"] if "name" in n}
    boat = named["Moored_Rowboat"]
    own = turned(boat.get("rotation", (0, 0, 0, 1)))
    # As the sand slopes there, over the length of the boat.
    rise = np.array([float(ground(x + 1.5, -z)) - float(ground(x - 1.5, -z)), 0, float(ground(x, -z - 1.5)) - float(ground(x, -z + 1.5))]) / 3
    up = np.array([-rise[0], 1.0, -rise[2]]) / np.sqrt(1 + (rise ** 2).sum())
    axis = np.cross([0, 1, 0], up)
    sine = max(float(np.linalg.norm(axis)), 1e-9)
    slope = turned([*(axis / sine * np.sin(np.arcsin(sine) / 2)), np.cos(np.arcsin(sine) / 2)])
    pose = slope @ turned([0, np.sin(way / 2), 0, np.cos(way / 2)]) @ turned([0, 0, np.sin(lean / 2), np.cos(lean / 2)])
    points = np.concatenate([numbers(g, rest, p["attributes"]["POSITION"]) for p in g["meshes"][boat["mesh"]]["primitives"]]) @ pose.T
    # Let down until the keel has pressed itself a hand's breadth into the sand.
    high = max(float(ground(x + a, -z - b)) - h for a, h, b in points[:: max(1, len(points) // 1500)]) - 0.12
    at = np.array([x, high, z])
    for name, new in (("Moored_Rowboat", "Beached_Boat"), ("Oar_L", "Beached_Oar_1"), ("Oar_R", "Beached_Oar_2")):
        n = named[name]
        off = own.T @ (np.array(n["translation"]) - boat["translation"])
        turn = pose @ own.T @ turned(n.get("rotation", (0, 0, 0, 1)))
        thing = {"name": new, "mesh": n["mesh"], "translation": [float(v) for v in at + pose @ off], "rotation": as_turn(turn)}
        g["scenes"][0]["nodes"].append(len(g["nodes"]))
        g["nodes"].append(thing | ({"scale": n["scale"]} if "scale" in n else {}))
        if name != "Moored_Rowboat":
            layout["solids"][new] = {"shape": "none"}
    print(f"the boat lies at {x:.0f}, {z:.0f}, its middle {high:.2f} m up, its lowest point {high + points[:, 1].min():.2f}")


def main():
    place, land, new, name = AREAS / sys.argv[1], AREAS / sys.argv[2], AREAS / sys.argv[3], sys.argv[4]
    plan = json.loads((land / "tiles/tiles.json").read_text())
    points, tile, low, high = plan["points"], plan["tile"], plan["low"], plan["high"]
    step = tile / (points - 1)
    g, rest = read(place / "scene.glb")
    half, own, own_cover = ground(g, rest, step)
    line = np.arange(len(own_cover)) * step - half
    own_cover = less_turf(own_cover, *np.meshgrid(line, line))
    grown_over = own_cover.copy()  # as it was, for what lies round about
    paint = join(half, step, own_cover)
    assert half + FADE + 2 < tile, "it would reach past the four tiles in the middle"
    (new / "tiles").mkdir(parents=True, exist_ok=True)

    # The four tiles round the middle as one.
    side = 2 * (points - 1) + 1
    z, cover, up = np.zeros((side, side)), np.zeros((side, side, 4)), np.zeros((side, side, 2))
    for tx in (-1, 0):
        for ty in (-1, 0):
            raw = (land / f"tiles/at_{tx}_{ty}.land").read_bytes()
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
    changed = away < FADE + 1
    # What was level is level again, at the height it has now. Only the four tiles are changed, so at
    # their outer edge nothing may be: the next tile would not know of it, and there would be a step.
    within = np.clip((tile - np.maximum(np.abs(X), np.abs(Y)) - 1) / 8, 0, 1)
    within = within * within * (3 - 2 * within)
    for p in plan.get("places", []):
        d = np.hypot(X - p["at"][0], Y + p["at"][1])
        if not p.get("level", True) or d.min() > 1 or not (d[changed] < p["wide"] + ROUND_IT).any():
            continue
        flat = float(np.median(z[d < p["wide"]]))
        k = np.clip((d - p["wide"]) / ROUND_IT, 0, 1)
        k = np.where(away == 0, 1, 1 - (1 - k * k * (3 - 2 * k)) * within)
        print(f"{p['name']}: level at {flat:.1f} m; it had come to lie {np.ptp(z[d < p['wide']]):.1f} m askew")
        z = flat * (1 - k) + z * k
        changed |= d < p["wide"] + ROUND_IT + 1
    t = np.clip(1 - away / 9.0, 0, 1)[..., None]
    path = np.clip(1 - cover[..., :3].sum(-1, keepdims=True), 0, 1)
    round_about = cover[..., :3] / np.maximum(1 - path, 0.02) * (1 - t) + grown_over[j, i][..., :3] * t
    # The land's own paths run on to the very edge, whatever else gives way.
    outside = np.concatenate([round_about * (1 - path), cover[..., 3:] * (1 - t) + grown_over[j, i][..., 3:] * t], -1)
    cover = np.where((away == 0)[..., None], own_cover[j, i], outside)
    cover = np.where((away == 0)[..., None], cover, less_turf(cover, X, Y))
    for p in plan.get("places", []):
        for north, east, long, wide, soft in TRODDEN.get(p.get("name"), []):
            dx, dy = np.abs(X - p["at"][0] - north), np.abs(Y + p["at"][1] + east)
            k = 1 - np.clip((((dx / long) ** 4 + (dy / wide) ** 4) ** 0.25 - 1) * min(long, wide) / soft, 0, 1)
            cover[..., :3] *= (1 - k * k * (3 - 2 * k))[..., None]
    gy, gx = np.gradient(z, step)
    slope = np.stack([-gx, -gy], -1) / np.sqrt(1 + gx * gx + gy * gy)[..., None]
    up[changed] = slope[changed]

    for f in sorted((land / "tiles").glob("at_*_*.land")):
        to = new / "tiles" / f.name
        to.unlink(missing_ok=True)
        tx, ty = map(int, f.stem.split("_")[1:])
        if tx in (-1, 0) and ty in (-1, 0):
            at = place_of(tx, ty, points)
            to.write_bytes(pack(z[at], up[at], cover[at]))
        else:
            os.link(f, to)
    step_up = steps(new / "tiles", points, low, high)
    assert step_up < 0.02, f"a step of {step_up:.2f} m in the ground where two tiles meet"
    far(new / "tiles", plan["size"], points)
    (new / "tiles/tiles.json").write_text(json.dumps(plan) + "\n")
    grown = new / "tiles/growing.glb"
    grown.unlink(missing_ok=True)
    os.link(land / "tiles/growing.glb", grown)

    # The scene without its far parts. Their numbers stay in the place's file, unused.
    drop = {k for k, n in enumerate(g["nodes"]) if n.get("name", "").startswith(LEFT_BEHIND)}
    for s in g["scenes"]:
        s["nodes"] = [k for k in s["nodes"] if k not in drop]
    layout = json.loads((place / "layout.json").read_text())
    layout["bounds"] = json.loads((land / "layout.json").read_text())["bounds"]
    places, ground_at = plan.get("places", []), baked(new / "tiles", plan["size"], points)
    print(f"{bring(g, layout, places, ground_at)} things brought from elsewhere")
    print(f"{camp(g, layout, ground_at)} things at the camp")
    beach(g, rest, layout, ground_at)
    (new / "scene.glb").write_bytes(borrow(g, place / "scene.glb", paint))
    (new / "layout.json").write_text(json.dumps(layout) + "\n")
    spots = json.loads((place / "places.json").read_text())
    for p in places:
        if "name" not in p:  # ground kept free, and no more
            continue
        x, z = p["at"]
        # From its edge on the cove's side, looking over it.
        away = np.array([x, z]) / max(np.hypot(x, z), 1) * (p["wide"] - 2)
        fx, fz = x - away[0], z - away[1]
        target = [x, round(float(ground_at(x, -z)) + 1.0, 2), z]
        if p["name"] in FROM:  # what stands against a wall is not come upon from the cove
            (fx, fz), target = FROM[p["name"]]
        spots.setdefault("places", {})[CALLED.get(p["name"], p["name"])] = {"pos": [round(fx, 1), round(float(ground_at(fx, -fz)) + 1.75, 2), round(fz, 1)],
                                                    "target": target}
    (new / "places.json").write_text(json.dumps(spots, indent=1) + "\n")
    about = json.loads((place / "area.json").read_text())
    about |= {"name": name, "tiles": True, "own_ground": half, "holds": place.name, "made_with": f"{number((place / 'scene.glb').read_bytes()):016x}"}
    # What grows on the land comes with the land.
    about |= {k: v for k, v in json.loads((land / "area.json").read_text()).items() if k in ("strewn", "heaths", "wood", "grove")}
    (new / "area.json").write_text(json.dumps(about, indent=1) + "\n")
    print(f"{len(drop)} far parts left behind; {name} is in {new}")


if __name__ == "__main__":
    main()
