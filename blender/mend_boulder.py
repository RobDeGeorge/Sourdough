"""The great boulder had tunnels right through it, and faces so large that the baked shade showed their edges.

    blender --background --factory-startup blender/models/great_boulder.blend --python blender/mend_boulder.py

Its clefts are filled deep inside, BACK cells behind the front, so they stay clefts and nothing shows through; every edge over LONG that can be seen is cut. Run once."""
import os

import bmesh
import bpy
import numpy as np
from mathutils import Vector, noise
from mathutils.bvhtree import BVHTree

CELL, REACH, BACK, LONG = 0.025, 5, 3, 0.09
o = bpy.data.objects["Boulder_Great"]
me = o.data
low = np.array([v.co for v in me.vertices]).min(0) - 8 * CELL
high = np.array([v.co for v in me.vertices]).max(0) + 8 * CELL
size = np.ceil((high - low) / CELL).astype(int)
b = bmesh.new()
b.from_mesh(me)
b.verts.ensure_lookup_table()
tree = BVHTree.FromBMesh(b)


def inside():
    """Along every column, in and out where the surface is crossed."""
    grid = np.zeros(size, bool)
    for i in range(size[0]):
        for j in range(size[1]):
            x, y = low[0] + (i + 0.503) * CELL, low[1] + (j + 0.497) * CELL
            z, depth, last = low[2] - 1, 0, None
            while True:
                hit, n, _, far = tree.ray_cast(Vector((x, y, z)), Vector((0, 0, 1)))
                if hit is None:
                    break
                k = int(np.ceil((hit.z - low[2]) / CELL - 0.5))
                if depth > 0:
                    grid[i, j, max(last, 0):k] = True
                depth += 1 if n.z < 0 else -1
                last, z = k, hit.z + 1e-4
    return grid


def euler(g):
    g = np.pad(g, 1)
    c = lambda *ax: _or(g, ax).sum()
    return int(c(0, 1, 2)) - int(c(0, 1) + c(0, 2) + c(1, 2)) + int(c(0) + c(1) + c(2)) - int(g.sum())


def _or(g, ax):
    for a in ax:
        g = g | np.roll(g, 1, a)
    return g


def grow(g, reach):
    """Everything within so many cells."""
    out = g.copy()
    ball = np.linalg.norm(np.indices([2 * reach + 1] * 3) - reach, axis=0) <= reach + 0.2
    for i, j, k in np.argwhere(ball) - reach:
        out |= np.roll(g, (i, j, k), (0, 1, 2))
    return out


def gaps(g):
    """Cells that hang together, corners too."""
    left = {tuple(c) for c in np.argwhere(g)}
    steps = [tuple(s) for s in np.argwhere(np.ones((3, 3, 3))) - 1]
    while left:
        todo = [left.pop()]
        for c in todo:
            near = {(c[0] + s[0], c[1] + s[1], c[2] + s[2]) for s in steps} & left
            left -= near
            todo.extend(near)
        yield np.array(todo)


def rooms(g):
    """Rooms inside, that no way leads into: the air, less what the outside reaches."""
    out = np.zeros_like(g)
    out[0], out[-1], out[:, 0], out[:, -1], out[:, :, 0], out[:, :, -1] = [True] * 6
    while True:
        more = out.copy()
        for ax in range(3):
            more |= np.roll(out, 1, ax) | np.roll(out, -1, ax)
        more &= ~g
        if (more == out).all():
            break
        out = more
    return ~g & ~out


def part(cells):
    out = np.zeros(size, bool)
    out[tuple(cells.T)] = True
    return out


solid = inside()
closed = ~grow(~grow(solid, REACH), REACH)
fill = ~grow(~closed, BACK) & ~solid
fill = np.logical_or.reduce([part(c) for c in gaps(fill) if len(c) >= 8] or [fill & False])
after = solid | fill
for name, g in (("BEFORE", solid), ("AFTER", after)):
    shut = rooms(g)
    print(name, "euler with its closed rooms filled", euler(g | shut), "rooms", int(shut.sum()), "cells", int(g.sum()))
if "LOOK" in os.environ:
    raise SystemExit

# The filling as a stone: the outside of its cells, one cell into the rock all round, smoothed and roughened.
body = grow(fill, 1) & ~grow(~closed, BACK - 1)
new = bmesh.new()
known = {}
for c in np.argwhere(body):
    for ax in range(3):
        for side in (0, 1):
            other = c.copy()
            other[ax] += 2 * side - 1
            if body[tuple(other)]:
                continue
            u, v = (ax + 1) % 3, (ax + 2) % 3
            ring = []
            for du, dv in ((0, 0), (1, 0), (1, 1), (0, 1)) if side else ((0, 0), (0, 1), (1, 1), (1, 0)):
                k = c.copy()
                k[ax] += side
                k[u] += du
                k[v] += dv
                k = tuple(int(n) for n in k)
                if k not in known:
                    known[k] = new.verts.new(Vector(low + np.array(k) * CELL))
                ring.append(known[k])
            new.faces.new(ring)
for _ in range(6):
    bmesh.ops.smooth_vert(new, verts=new.verts, factor=0.5, use_axis_x=True, use_axis_y=True, use_axis_z=True)
bmesh.ops.triangulate(new, faces=new.faces)
new.normal_update()
for v in new.verts:
    v.co += v.normal * (0.012 + 0.02 * noise.noise(v.co * 8))
lump = bpy.data.meshes.new("filling")
new.to_mesh(lump)
thing = bpy.data.objects.new("filling", lump)
bpy.context.scene.collection.objects.link(thing)
fewer = thing.modifiers.new("fewer", "DECIMATE")
fewer.ratio = min(1.0, 3000 / max(len(lump.polygons), 1))
lump = bpy.data.meshes.new_from_object(thing.evaluated_get(bpy.context.evaluated_depsgraph_get()))
print("FILLING", len(lump.polygons), "faces")
b.from_mesh(lump)
bpy.data.objects.remove(thing)

# The shade is baked into the corners. What lies 0.4 under the sand nobody sees: the ground stands at zero, and slopes.
for _ in range(6):
    far = [e for e in b.edges if e.calc_length() > LONG and max(v.co.z for v in e.verts) > -0.4]
    if not far:
        break
    bmesh.ops.subdivide_edges(b, edges=far, cuts=1)
    bmesh.ops.triangulate(b, faces=[f for f in b.faces if len(f.verts) > 3])
for f in b.faces:
    f.smooth = True
b.to_mesh(me)
print("NOW", len(me.polygons), "faces, longest edge that shows", round(max(e.calc_length() for e in b.edges if max(v.co.z for v in e.verts) > -0.4), 3))
bpy.ops.wm.save_mainfile(compress=True)
