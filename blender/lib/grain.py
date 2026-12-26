"""Wood, painted by the game along the way each board was sawn.

`grain(mesh)` works out, for every separate piece, which way it is long, and
writes that into its UVs in metres. painted.wesl draws the grain from them, so
no texture is needed, nothing stretches, and it moves with the thing.
"""

import zlib

import numpy as np


def islands(me):
    """Which connected piece each vertex belongs to."""
    n = len(me.vertices)
    e = np.empty(len(me.edges) * 2, int)
    me.edges.foreach_get("vertices", e)
    a, b = e.reshape(-1, 2).T
    # Points in the same place count as joined: exported meshes split at seams.
    at = np.empty(n * 3)
    me.vertices.foreach_get("co", at)
    _, same = np.unique(np.round(at.reshape(-1, 3) * 5000).astype(int), axis=0, return_inverse=True)
    label = np.arange(same.max() + 1)
    a, b = same[a], same[b]
    while True:
        low = np.minimum(label[a], label[b])
        new = label.copy()
        np.minimum.at(new, a, low)
        np.minimum.at(new, b, low)
        new = new[new]
        if (new == label).all():
            return label[same]
        label = new


def grain(me, wood):
    """Rewrite the UVs of faces whose material name is in `wood`. The second
    number carries the piece: 8 metres apart, whole pieces never share a board.
    Each mesh counts from a number of its own, or two benches would match."""
    slots = [i for i, m in enumerate(me.materials) if m and m.name in wood]
    if not slots or not me.polygons:
        return 0
    n, loops = len(me.vertices), len(me.loops)
    P, N = np.empty(n * 3), np.empty(len(me.polygons) * 3)
    me.vertices.foreach_get("co", P)
    me.polygons.foreach_get("normal", N)
    P, N = P.reshape(-1, 3), N.reshape(-1, 3)
    slot, first, total = (np.empty(len(me.polygons), int) for _ in range(3))
    me.polygons.foreach_get("material_index", slot)
    me.polygons.foreach_get("loop_start", first)
    me.polygons.foreach_get("loop_total", total)
    corner = np.empty(loops, int)
    me.loops.foreach_get("vertex_index", corner)
    face_of = np.repeat(np.arange(len(me.polygons)), total)
    piece = islands(me)

    layer = me.uv_layers.active or me.uv_layers.new(name="UVMap")
    uv = np.empty(loops * 2)
    layer.data.foreach_get("uv", uv)
    uv = uv.reshape(-1, 2)
    names = np.unique(piece[corner[np.isin(slot[face_of], slots)]])
    first_board = zlib.crc32(me.name.split(".")[0].encode())
    for k, name in enumerate(names):
        mine = np.flatnonzero(piece == name)
        q = P[mine] - P[mine].mean(0)
        _, _, axes = np.linalg.svd(q, full_matrices=False) if len(mine) > 3 else (0, 0, np.eye(3))
        if np.linalg.det(axes) < 0:
            axes[2] *= -1
        here = np.flatnonzero((piece[corner] == name) & np.isin(slot[face_of], slots))
        at = (P[corner[here]] - P[mine].mean(0)) @ axes.T
        way = np.abs(N[face_of[here]] @ axes.T)
        end = way[:, 0] > 0.75
        side = np.where(way[:, 2] >= way[:, 1], at[:, 1], at[:, 2] + 0.7)
        own = ((k * 37 + first_board) % 101) * 8.0
        uv[here, 0] = np.where(end, at[:, 1] + 500.0, at[:, 0] + own * 0.13)
        uv[here, 1] = np.where(end, at[:, 2], side) + own
    layer.data.foreach_set("uv", uv.ravel().astype(np.float32))
    me.uv_layers.active = layer
    layer.active_render = True
    return len(names)
