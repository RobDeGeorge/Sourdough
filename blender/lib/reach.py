"""How far the light of each lamp gets, every way it shines, before something
stands in it. The browser can work out shadows for one lamp at a time; these
never move, so they are worked out here once.

Every lamp has a square of SIDE x SIDE directions, folded flat from an
octahedron with straight down in the middle. `reaches` in painted.wesl folds
the same way."""

import base64

import bpy
import numpy as np
from mathutils import Vector
from mathutils.bvhtree import BVHTree

SIDE = 96
FARTHEST = 40.0
# Light goes through these, or they give it.
CLEAR = ("Leaf", "Glass", "Emissive", "Grass", "Sea")
# Hollow and round, so it never shades itself: light ends this far inside it, not on its
# face. A lamp close to such a wall lights most of it at a flat slant, where one square
# covers metres, and what was measured in its middle drew rings on the plaster.
HOLLOW = ("Station_Well",)
INSIDE = 0.25


def directions():
    k = (np.arange(SIDE) + 0.5) / SIDE * 2 - 1
    a, b = np.meshgrid(k, k)  # a across, b down the picture
    down = 1 - abs(a) - abs(b)
    fold = down < 0
    x = np.where(fold, (1 - abs(b)) * np.where(a < 0, -1, 1), a)
    y = np.where(fold, (1 - abs(a)) * np.where(b < 0, -1, 1), b)
    d = np.stack([x, y, down], -1).reshape(-1, 3)
    d /= np.linalg.norm(d, axis=1, keepdims=True)
    # The game's x, z and down, in Blender's axes.
    return [Vector((x, -z, -down)) for x, z, down in d]


def solid_shapes(meshes, lamps):
    graph = bpy.context.evaluated_depsgraph_get()
    points, faces, hollow = [], [], []
    for o in meshes:
        if o.get("solid") in ("loose", "boat") or "antern_" in o.name + "_" and max(o.dimensions) < 1.5 or o.name.startswith(("Sea", "Woods_Far", "Fire_Logs", "Fire_Coals")):
            continue
        box = [o.matrix_world @ Vector(c) for c in o.bound_box]
        lo, hi = (Vector([f(c[i] for c in box) for i in range(3)]) for f in (min, max))
        if not any(all(lo[i] - r < at[i] < hi[i] + r for i in range(3)) for at, r in lamps):
            continue
        e = o.evaluated_get(graph)
        me = e.to_mesh()
        clear = {i for i, m in enumerate(o.data.materials) if m and m.name.startswith(CLEAR)}
        first = len(points)
        points.extend(o.matrix_world @ v.co for v in me.vertices)
        faces.extend([first + v for v in p.vertices] for p in me.polygons if p.material_index not in clear)
        hollow.extend([o.name.split(".")[0] in HOLLOW] * (len(faces) - len(hollow)))
        e.to_mesh_clear()
    return BVHTree.FromPolygons(points, faces), hollow


def reach(meshes, lamps):
    """`lamps`: (where, how far it shines, how close to it to start looking) or
    None for one that moves. Gives the squares one after another, as text."""
    fixed = [(at, far) for at, far, _ in filter(None, lamps)]
    if not fixed:
        return ""
    shapes, hollow = solid_shapes(meshes, fixed)
    ways = directions()
    out = np.full((len(lamps), SIDE * SIDE), 65535, ">u2")
    for i, lamp in enumerate(lamps):
        if lamp is None:
            continue
        at, far, skip = lamp
        for k, way in enumerate(ways):
            _, normal, face, gone = shapes.ray_cast(at + way * skip, way, far)
            if gone is not None:
                if hollow[face]:
                    gone += (INSIDE + (gone + skip) * 2.5 / SIDE) / max(abs(way.dot(normal)), 0.03)
                out[i, k] = min(65535, round((gone + skip) / FARTHEST * 65535))
    return base64.b64encode(out.tobytes()).decode()
