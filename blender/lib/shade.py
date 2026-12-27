"""How open to the sky every corner of a built thing is, worked out once here
so the game need not: the inside of a boat, the gaps between boards, under a
porch. Kept in the alpha of the vertex colours; painted.wesl dims the light of
the sky by it. Lamps and the moon are not affected.
"""

import json
import math
from pathlib import Path

import bpy
import numpy as np
from mathutils.bvhtree import BVHTree

SKIP = ("Slates_", "Bark_", "Fire_Stone", "Sea", "Moon_", "Stardust", "Woods_", "Dry_", "Cycles_", "Lighthouse_Beacon", "Ground", "pine", "bush", "boulder", "pebble", "stick", "slab", "drift", "Grass")
# These give light, or let it through.
CLEAR = ("Glass", "Emissive", "SeaGlass", "Lantern_Glass", "Mat_")
RAYS = 40
FAR = 1.8


def _directions(rays=RAYS):
    """Spread over the sky above a flat spot, more where light counts for more."""
    out = []
    for i in range(rays):
        r = math.sqrt((i + 0.5) / rays)
        a = i * 2.399963
        out.append((r * math.cos(a), r * math.sin(a), math.sqrt(1 - r * r)))
    return out


SKY = _directions()
SKY_FINE = _directions(90)


def _tree(objects):
    points, faces = [], []
    for o in objects:
        first = len(points)
        m = o.matrix_world
        clear = {i for i, s in enumerate(o.data.materials) if s and s.name.startswith(CLEAR)}
        points += [m @ v.co for v in o.data.vertices]
        faces += [[first + v for v in p.vertices] for p in o.data.polygons if p.material_index not in clear]
    return BVHTree.FromPolygons(points, faces)


def _open(tree, at, n):
    t = n.orthogonal().normalized()
    b = n.cross(t)
    at = at + n * 0.004
    seen = 0.0
    for x, y, z in SKY:
        hit = tree.ray_cast(at, t * x + b * y + n * z, FAR)
        seen += 1.0 if hit[0] is None else (hit[3] / FAR) ** 0.7
    return seen / RAYS


def _house():
    """Tells whether a place is in a room of the area's house: `HouseDef` in src/area.rs."""
    file = Path(__file__).resolve().parents[2] / "assets/areas" / Path(bpy.data.filepath).stem / "area.json"
    h = json.loads(file.read_text()).get("house") if file.is_file() else None
    if not h:
        return lambda p: False
    cos, sin = math.cos(math.radians(h["turn"])), math.sin(math.radians(h["turn"]))

    def in_tower(p):
        t = h.get("tower")
        if not t or not t["floor"] - 0.1 < p.z < t["ceiling"]:
            return False
        a = math.radians(t["faces"])
        x, y = p.x - t["middle"][0], p.y + t["middle"][1]
        out, aside = x * math.cos(a) + y * math.sin(a), abs(y * math.cos(a) - x * math.sin(a))
        start, stop, half, top = t["front"]
        r, wall = math.hypot(x, y), 3.70 - 0.0635 * (p.z - 7.10)  # as in indoors.rs
        return (r < t["radius"] + 0.05 or p.z > 9.1 and r < wall - 0.30
                or 0 < out < start and r > wall - 0.06 and aside < half and p.z < top - 0.1 - 0.75 * aside
                or start < out < stop and aside < half and p.z < top
                or 0 < out <= start and aside < t["way"][0] + 0.02 and p.z < t["floor"] + t["way"][1] + 0.02)

    def inside(p):
        if in_tower(p):
            return True
        if not h["floor"] - 0.1 < p.z < h["ceiling"] + 0.1:
            return False
        x, y = p.x - h["middle"][0], p.y + h["middle"][1]
        x, y = x * cos + y * sin + h["size"][0] / 2, y * cos - x * sin + h["size"][1] / 2
        return any(w < x < e and s < y < n for w, e, s, n in h["rooms"])
    return inside


# In a room it is the far wall that counts, and a window is a small part of
# the view: this many times the share of the sky seen comes out as full light.
ROOM_FAR = 15.0
WINDOWS = 4.0


def _through_windows(tree, at, n):
    t = n.orthogonal().normalized()
    b = n.cross(t)
    at = at + n * 0.01
    free = sum(tree.ray_cast(at, t * x + b * y + n * z, ROOM_FAR)[0] is None for x, y, z in SKY_FINE)
    return min(1.0, free / len(SKY_FINE) * WINDOWS)


def shade(objects):
    """Bake every mesh in `objects`. Things that move see only themselves."""
    indoors = _house()
    built = [o for o in objects if o.type == "MESH" and not o.name.startswith(SKIP) and len(o.data.polygons)
             and not o.name.endswith("_Far")]  # a plainer copy, inside what it was made from
    fixed = [o for o in built if o.get("solid") not in ("loose", "boat") and not o.get("hang") and not o.name.startswith(("Mara", "Oar_"))]
    ground = [o for o in objects if o.name == "Ground"]
    world = _tree(fixed + ground)
    people = [o for o in built if o.name.startswith("Mara")]
    done, seen = set(), {}
    for o in built:
        me = o.data
        if me.name in done:
            continue
        done.add(me.name)
        tree = world if o in fixed and me.users == 1 else _tree(people if o in people else [o])
        m, turn = o.matrix_world, o.matrix_world.to_3x3()
        old = me.color_attributes.get("Color")
        if old and old.domain == "POINT":
            a = np.empty(len(me.vertices) * 4, np.float32)
            old.data.foreach_get("color", a)
            a[3::4] = [_open(tree, m @ v.co, (turn @ v.normal).normalized()) for v in me.vertices]
            old.data.foreach_set("color", a)
            continue
        if o.get("swings"):
            # A door is baked in one place and stands in many. By its own shape only; the
            # side towards -x is in the room, where a window's worth of sky is a quarter.
            layer = old or me.color_attributes.new("Color", "FLOAT_COLOR", "CORNER")
            own = _tree([o])
            a = np.ones(len(me.loops) * 4, np.float32)
            for p in me.polygons:
                n = (turn @ p.normal).normalized()
                for k in p.loop_indices:
                    spot = (m @ me.vertices[me.loops[k].vertex_index].co).lerp(m @ p.center, 0.12)
                    a[k * 4 + 3] = _open(own, spot, n) * (0.25 if p.normal.x < -0.2 or p.center.x < 0 else 0.75)
            layer.data.foreach_set("color", a)
            me.color_attributes.active_color_index = me.color_attributes.render_color_index = me.color_attributes.find("Color")
            continue
        layer = old or me.color_attributes.new("Color", "FLOAT_COLOR", "CORNER")
        a = np.ones(len(me.loops) * 4, np.float32)
        clear = {i for i, s in enumerate(me.materials) if s and s.name.startswith(CLEAR)}
        for p in me.polygons:
            if p.material_index in clear:
                continue
            n = (turn @ p.normal).normalized()
            flat = n
            middle = m @ p.center
            room = indoors(middle + n * 0.05)
            for k in p.loop_indices:
                corner = m @ me.vertices[me.loops[k].vertex_index].co
                # A little way in, so a corner is not judged by what it touches.
                spot = corner.lerp(middle, 0.12)
                if not room:
                    a[k * 4 + 3] = _open(tree, spot, n)
                elif tree is not world:
                    a[k * 4 + 3] = 0.15 * _open(tree, spot, n)  # it may be carried anywhere
                else:
                    # What is round is judged as round: by the flat of each side a tin looks cut from wood.
                    n = (turn @ me.corner_normals[k].vector).normalized()
                    n = n if n.dot(flat) > 0.5 else flat
                    key = (*(round(c, 3) for c in corner), *(round(c, 1) for c in n))
                    if key not in seen:
                        # Close corners are darker than the windows alone make them.
                        seen[key] = _through_windows(tree, spot, n) * (0.4 + 0.6 * _open(tree, spot, n))
                    a[k * 4 + 3] = seen[key]
        layer.data.foreach_set("color", a)
        me.color_attributes.active_color_index = me.color_attributes.render_color_index = me.color_attributes.find("Color")
    return len(done)
