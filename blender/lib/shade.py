"""How open to the sky every corner of a built thing is, worked out once here
so the game need not: the inside of a boat, the gaps between boards, under a
porch. Kept in the alpha of the vertex colours; painted.wesl dims the light of
the sky by it. Lamps and the moon are not affected.
"""

import math

import bpy
import numpy as np
from mathutils.bvhtree import BVHTree

SKIP = ("Bark_", "Fire_Stone", "Sea", "Moon_", "Stardust", "Woods_", "Dry_", "Cycles_", "Lighthouse_Beacon", "Ground", "pine", "bush", "boulder", "pebble", "stick", "slab", "drift", "Grass")
# These give light, or let it through.
CLEAR = ("Glass", "Emissive", "SeaGlass", "Lantern_Glass", "Mat_")
RAYS = 40
FAR = 1.8


def _directions():
    """Spread over the sky above a flat spot, more where light counts for more."""
    out = []
    for i in range(RAYS):
        r = math.sqrt((i + 0.5) / RAYS)
        a = i * 2.399963
        out.append((r * math.cos(a), r * math.sin(a), math.sqrt(1 - r * r)))
    return out


SKY = _directions()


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


def shade(objects):
    """Bake every mesh in `objects`. Things that move see only themselves."""
    built = [o for o in objects if o.type == "MESH" and not o.name.startswith(SKIP) and len(o.data.polygons)]
    fixed = [o for o in built if o.get("solid") not in ("loose", "boat") and not o.get("hang") and not o.name.startswith(("Mara", "Oar_"))]
    ground = [o for o in objects if o.name == "Ground"]
    world = _tree(fixed + ground)
    people = [o for o in built if o.name.startswith("Mara")]
    done = set()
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
        layer = old or me.color_attributes.new("Color", "FLOAT_COLOR", "CORNER")
        a = np.ones(len(me.loops) * 4, np.float32)
        clear = {i for i, s in enumerate(me.materials) if s and s.name.startswith(CLEAR)}
        for p in me.polygons:
            if p.material_index in clear:
                continue
            n = (turn @ p.normal).normalized()
            middle = m @ p.center
            for k in p.loop_indices:
                corner = m @ me.vertices[me.loops[k].vertex_index].co
                # A little way in, so a corner is not judged by what it touches.
                a[k * 4 + 3] = _open(tree, corner.lerp(middle, 0.12), n)
        layer.data.foreach_set("color", a)
        me.color_attributes.active_color_index = me.color_attributes.render_color_index = me.color_attributes.find("Color")
    return len(done)
