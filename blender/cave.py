#!/usr/bin/env python3
"""The cave in the hill (note 41): python3 blender/cave.py [picture.png]

Writes assets/things/cave.glb, in the game's axes, seen from the middle of the mouth at floor height:
x to the side (north), y up, z out of the hill. `CAVE` and `hole` in blender/land/island.py say where it
is and what the ground leaves open for it; `src/world/cave.rs` sets it down.

The rooms are one hollow, worked out as distances to the rock and drawn round with a net. Everything is
rock and earth in the ground's own paint, so it matches the cliff outside. Alpha is how much of the
daylight at the mouth gets to a place."""

import json, struct, sys
from pathlib import Path

import numpy as np

OUT = Path(__file__).resolve().parent.parent / "assets/things/cave.glb"
CELL = 0.22
# (into the hill, to the side, up): the box all of it lies in.
LOW, HIGH = np.array([-2.6, -13.0, -4.6]), np.array([48.0, 9.5, 9.0])
# The floor, by how far in: level at the mouth and in the first room, then down the passage.
FLOOR = [(-9, 0.03), (0, 0.03), (17.5, 0.0), (29.5, -2.0), (60, -2.0)]
POOL, POOL_WIDE, POOL_LEVEL = (40.5, -5.5), (4.6, 3.6), -2.2  # still water, for `brook.rs` later


def smooth(a, b, x):
    t = np.clip((x - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


def noise(p, size, seed):
    """Smooth, from about -1 to 1."""
    q = p / size
    c = np.floor(q).astype(np.int64)
    t = q - c
    t = t * t * (3 - 2 * t)
    out = 0
    for k in range(8):
        d = np.array([k & 1, k >> 1 & 1, k >> 2 & 1])
        n = (c + d) @ np.array([374761393, 668265263, 2147483647]) + seed * 1274126177
        n = (n ^ (n >> 13)) * 1103515245 & 0xFFFFFFFF
        v = ((n ^ (n >> 16)) & 0xFFFF) / 32767.5 - 1
        out = out + v * np.prod(np.where(d == 1, t, 1 - t), -1)
    return out


def blend(a, b, k):
    """The nearer of two, running into each other over so many metres."""
    h = np.clip(0.5 + 0.5 * (b - a) / k, 0, 1)
    return b * (1 - h) + a * h - k * h * (1 - h)


def egg(p, at, wide):
    q = (p - np.array(at)) / np.array(wide)
    r = np.sqrt((q * q).sum(-1)) + 1e-9
    return (r - 1) * r / (np.sqrt((q * q / np.array(wide) ** 2).sum(-1)) / r + 1e-9) / r


def tunnel(p, points):
    """A way through (into, side, up of its middle, half its width, half its height), ..."""
    best = np.full(p.shape[:-1], 1e9)
    pts = np.array(points, float)
    for a, b in zip(pts, pts[1:]):
        way = b[:2] - a[:2]
        t = np.clip(((p[..., :2] - a[:2]) @ way) / (way @ way), 0, 1)
        m = a + (b - a) * t[..., None]
        aside = np.hypot(p[..., 0] - m[..., 0], p[..., 1] - m[..., 1])
        r = np.hypot(aside / m[..., 3], (p[..., 2] - m[..., 2]) / m[..., 4])
        best = np.minimum(best, (r - 1) * np.minimum(m[..., 3], m[..., 4]))
    return best


def floor(p):
    into = p[..., 0]
    f = np.interp(into, *zip(*FLOOR))
    flat = p * [1, 1, 0]
    f = f + noise(flat, 1.7, 5) * 0.05 * smooth(1, 6, into)
    r = np.hypot((p[..., 0] - POOL[0]) / POOL_WIDE[0], (p[..., 1] - POOL[1]) / POOL_WIDE[1]) + noise(flat, 1.9, 6) * 0.12
    return f - 1.75 * smooth(1.06, 0.35, r)


def hollow(p):
    """Metres to the rock: less than nothing in the air."""
    d = tunnel(p, [(-6, 0, 0.9, 1.5, 2.0), (1.5, 0, 1.0, 1.35, 1.9), (6, 0.4, 1.1, 1.6, 2.1), (9, 0.6, 1.2, 2.0, 2.4)])
    d = blend(d, egg(p, (12.6, 0.6, 0.9), (5.6, 5.0, 4.1)), 1.6)
    d = blend(d, tunnel(p, [(15, 3.0, 0.9, 1.3, 1.7), (19.5, 4.4, 0.7, 0.95, 1.65), (23.5, 3.2, 0.1, 0.9, 1.7), (27, 0.2, -0.6, 1.0, 1.75), (31, -2.4, -0.9, 1.4, 2.1)]), 0.9)
    d = blend(d, egg(p, (37.6, -4.2, -0.6), (7.6, 6.2, 6.6)), 1.4)
    # Beds of rock, thick and thin, that stand out; then what broke off, and what water rounded.
    bed = p[..., 2] + 0.16 * p[..., 0] + noise(p, 5.0, 1) * 0.5
    ledge = 0.13 * np.sin(bed * 5.2 + 1.5 * np.sin(bed * 1.7))
    rough = noise(p, 2.6, 2) * 0.42 + noise(p, 1.0, 3) * 0.17 + noise(p, 0.5, 4) * 0.05 + ledge
    calm = 0.45 + 0.55 * smooth(4, 9, p[..., 0])  # nobody may knock his head in the passage by the mouth
    d = d + rough * calm
    return np.maximum(d, floor(p) - p[..., 2])


def gate(p):
    """The wall round the mouth, a little thicker than the ground draws it (`cave` in island.py: three
    metres up for each one in). Its edge runs back into that wall, so the rock of both is one; it hides
    where the ground is left open."""
    into, side, up = p[..., 0], p[..., 1], p[..., 2]
    ragged = noise(p, 1.9, 7) * 0.8 + noise(p, 0.8, 8) * 0.3
    # Lower on the south side, with a foot that reaches out on the north one.
    far = np.hypot(np.maximum(np.abs(side - 0.25) - 1.9, 0) / 2.3, np.maximum(up - 3.3 - 0.35 * side, 0) / 1.9) + ragged * 0.28
    thick = 0.62 * smooth(1.0, 0.25, far) - 0.22
    thick = thick + 0.55 * smooth(1.6, 0.0, up) * smooth(1.2, 2.2, side) * smooth(4.4, 2.6, side) + 0.25 * smooth(0.9, 0.0, up) * smooth(-1.2, -2.0, side) * smooth(-3.8, -2.6, side)
    bed = up + 0.16 * into + noise(p, 5.0, 1) * 0.5
    crag = 0.10 * np.sin(bed * 5.2 + 1.5 * np.sin(bed * 1.7)) + noise(p, 0.9, 9) * 0.10 + noise(p, 0.4, 10) * 0.04
    return (up - 3.0 * (into + thick + crag * smooth(1.1, 0.5, far))) / 10**0.5


def rock(p):
    """Below nothing where there is rock. By the mouth a block with a hole in it, further in all but the hollow."""
    inside = -hollow(p)
    near = np.maximum(inside, gate(p))
    return np.where(p[..., 0] < 1.8, near, inside)


def net(f):
    """Faces round where `f` is below nothing: a point in each cell the surface goes through."""
    n = np.array(f.shape)
    low = f < 0
    corners = [(i, j, k) for i in (0, 1) for j in (0, 1) for k in (0, 1)]
    cut = lambda a, c: a[c[0]:n[0] - 1 + c[0], c[1]:n[1] - 1 + c[1], c[2]:n[2] - 1 + c[2]]
    many = sum(cut(low, c).astype(int) for c in corners)
    has = (many > 0) & (many < 8)
    number = np.full(has.shape, -1)
    number[has] = np.arange(has.sum())
    total, weight = np.zeros((has.sum(), 3)), np.zeros(has.sum())
    for a in corners:
        for axis in range(3):
            if a[axis]:
                continue
            b = list(a); b[axis] = 1
            fa, fb = cut(f, a)[has], cut(f, b)[has]
            on = (fa < 0) != (fb < 0)
            t = np.where(on, fa / np.where(on, fa - fb, 1), 0)
            at = np.array(a, float)[None] + np.eye(3)[axis] * t[:, None]
            total[on] += at[on]; weight[on] += 1
    at = np.argwhere(has) + total / weight[:, None]
    quads = []
    for axis in range(3):
        u, v = (axis + 1) % 3, (axis + 2) % 3
        s = [slice(1, -1)] * 3; s[axis] = slice(0, -1)
        e = [slice(1, -1)] * 3; e[axis] = slice(1, None)
        a, b = low[tuple(s)], low[tuple(e)]
        for turn, which in ((False, a & ~b), (True, ~a & b)):
            c = np.argwhere(which) + [int(k != axis) for k in range(3)]
            def cell(du, dv):
                q = c.copy(); q[:, u] -= du; q[:, v] -= dv
                return number[tuple(q.T)]
            q = np.stack([cell(1, 1), cell(0, 1), cell(0, 0), cell(1, 0)], 1)
            quads.append(q[:, ::-1] if turn else q)
    q = np.vstack(quads)
    q = q[(q >= 0).all(1)]
    # Along the shorter diagonal.
    d = np.linalg.norm(at[q[:, 0]] - at[q[:, 2]], axis=1) < np.linalg.norm(at[q[:, 1]] - at[q[:, 3]], axis=1)
    return at, np.vstack([q[d][:, [0, 1, 2]], q[d][:, [0, 2, 3]], q[~d][:, [0, 1, 3]], q[~d][:, [1, 2, 3]]])


def daylight(at, up, f):
    """How much of the light at the mouth gets there: straight from it, and by way of the walls."""
    def deep(p):
        i = np.clip(np.round((p - LOW) / CELL).astype(int), 0, np.array(f.shape) - 1)
        return f[tuple(i.T)]
    rng = np.random.default_rng(4)
    got = np.zeros(len(at))
    many = 40
    for k in range(many):
        a, r = 2.4 * k, np.sqrt((k + 0.5) / many)
        to = np.array([-0.6, 1.3 * r * np.cos(a), 1.35 + 1.25 * r * np.sin(a)])
        way = to - at
        far = np.linalg.norm(way, axis=1)
        free = np.ones(len(at), bool)
        start = at + up * 0.35
        for t in np.linspace(0.02, 0.97, 60):
            free &= deep(start + (to - start) * t) > 0
        c = np.clip((way * up).sum(1) / np.maximum(far, 0.1), 0, 1) * 0.8 + 0.2
        got += free * c * np.clip(-way[:, 0] / np.maximum(far, 0.1), 0.05, 1) / (1 + (far / 2.3) ** 2)
    got /= many
    # What the walls hand on dies away along the way in.
    into = np.maximum(at[:, 0], 0)
    handed = 0.50 * np.exp(-into / 9.5) + 0.02
    open_ = np.clip(got * 1.9 + handed, 0, 1)
    return np.where(at[:, 0] < 1.0, np.maximum(open_, 0.85 * smooth(1.0, -0.6, at[:, 0])), open_)


def main():
    axes = [np.arange(LOW[k], HIGH[k], CELL) for k in range(3)]
    grid = np.stack(np.meshgrid(*axes, indexing="ij"), -1)
    f = np.stack([rock(slab) for slab in grid]).astype(np.float32)
    at, faces = net(f)
    at = at * CELL + LOW
    # Not the sides of the box, and nothing that hangs loose in the air.
    edge = (at <= LOW + CELL * 1.5) | (at >= HIGH - CELL * 2.5)
    faces = faces[~edge.any(1)[faces].any(1)]
    # Where the block by the mouth ends inside the hill it has a back, which nobody sees.
    middle = at[faces].mean(1)
    faces = faces[(np.abs(middle[:, 0] - 1.8) > 0.4) | (gate(middle) < -0.25)]
    e = 0.12
    up = np.stack([(rock(at + np.eye(3)[k] * e) - rock(at - np.eye(3)[k] * e)) for k in range(3)], -1)
    flat = np.linalg.norm(up, axis=1, keepdims=True)
    up = up / np.maximum(flat, 1e-6)
    n = np.cross(at[faces[:, 1]] - at[faces[:, 0]], at[faces[:, 2]] - at[faces[:, 0]])
    turned = (n * up[faces].sum(1)).sum(1) < 0
    assert min(turned.mean(), 1 - turned.mean()) < 0.03, f"faces both ways round: {turned.mean():.2f}"
    if turned.mean() > 0.5:
        faces = faces[:, ::-1]
    group = np.arange(len(at))  # the pieces that hang together
    while True:
        least = group.copy()
        for a, b in ((0, 1), (1, 2), (2, 0)):
            np.minimum.at(least, faces[:, a], group[faces[:, b]]); np.minimum.at(least, faces[:, b], group[faces[:, a]])
        least = least[least]
        if (least == group).all():
            break
        group = least
    names, count = np.unique(group[faces[:, 0]], return_counts=True)
    print("pieces:", sorted(((int(c), at[group == n][:, 0].min().round(1), at[group == n][:, 0].max().round(1)) for n, c in zip(names, count)), reverse=True)[:5])
    faces = faces[np.isin(group[faces[:, 0]], names[count > 400])]
    if len(sys.argv) > 1:
        picture(sys.argv[1], axes, f)
    light = daylight(at, up, f)
    # Sand and earth lie where it is level; the rest is rock.
    level = smooth(0.80, 0.93, up[:, 2]) * smooth(0.5, 0.15, at[:, 2] - floor(at))
    wet = smooth(POOL_LEVEL + 0.25, POOL_LEVEL - 0.1, at[:, 2])
    # The two always add up to one: where they do not, the paint puts a path, or turf.
    sand = level * (0.72 + 0.45 * noise(at, 1.4, 11)).clip(0, 1) * (1 - wet)
    cover = np.stack([sand, np.zeros_like(sand), 1 - sand, light], 1)
    # Three lengths, so that not all of it is drawn from everywhere.
    where = at[faces].mean(1)[:, 0]
    game = lambda v: np.stack([v[:, 1], v[:, 2], -v[:, 0]], 1)
    parts = {f"Cave_{k}": faces[(where >= a) & (where < b)] for k, (a, b) in enumerate([(-9, 18), (18, 30), (30, 99)])}
    # The game's axes are the mirror image of these, so the faces turn round.
    write(OUT, {n: (game(at), game(up), cover, t[:, ::-1]) for n, t in parts.items()})
    print({n: len(t) for n, t in parts.items()}, "triangles;", round(OUT.stat().st_size / 1e6, 2), "MB")


def write(path, shapes):
    data, views, accessors, meshes, nodes = bytearray(), [], [], [], []

    def put(x, kind, target, edges=False):
        while len(data) % 4:
            data.append(0)
        views.append({"buffer": 0, "byteOffset": len(data), "byteLength": x.nbytes, "target": target})
        data.extend(x.tobytes())
        a = {"bufferView": len(views) - 1, "componentType": {"f4": 5126, "u2": 5123}[x.dtype.str[1:]], "count": len(x), "type": kind}
        if x.dtype.kind == "u" and kind != "SCALAR":
            a["normalized"] = True
        if edges:
            a["min"], a["max"] = x.min(0).tolist(), x.max(0).tolist()
        accessors.append(a)
        return len(accessors) - 1

    for name, (at, up, color, faces) in shapes.items():
        used, faces = np.unique(faces, return_inverse=True)
        assert len(used) < 65536, name
        a = {"POSITION": put(at[used].astype("<f4"), "VEC3", 34962, True), "NORMAL": put(up[used].astype("<f4"), "VEC3", 34962),
             "COLOR_0": put((color[used].clip(0, 1) * 65535).round().astype("<u2"), "VEC4", 34962)}
        nodes.append({"name": name, "mesh": len(meshes)})
        meshes.append({"name": name, "primitives": [{"attributes": a, "indices": put(faces.ravel().astype("<u2"), "SCALAR", 34963)}]})
    while len(data) % 4:
        data.append(0)
    g = {"asset": {"version": "2.0"}, "scene": 0, "scenes": [{"nodes": list(range(len(nodes)))}], "nodes": nodes,
         "buffers": [{"byteLength": len(data)}], "bufferViews": views, "accessors": accessors, "meshes": meshes}
    text = json.dumps(g, separators=(",", ":")).encode()
    text += b" " * (-len(text) % 4)
    path.write_bytes(b"glTF" + struct.pack("<II", 2, 28 + len(text) + len(data)) + struct.pack("<II", len(text), 0x4E4F534A) + text + struct.pack("<II", len(data), 0x004E4942) + data)


def picture(path, axes, f):
    """Seen from above at eye height over the floor, and cut lengthwise through the middle of the air."""
    from PIL import Image
    fl = np.interp(axes[0], *zip(*FLOOR))
    k = np.clip(((fl + 1.5 - LOW[2]) / CELL).astype(int), 0, f.shape[2] - 1)
    above = np.stack([f[i, :, k[i]] for i in range(len(k))])
    high = ((f > 0).sum(2) * CELL)
    a = np.where(above > 0, 230, 60).astype(np.uint8)
    b = np.clip(high * 28, 0, 255).astype(np.uint8)
    c = np.where((f > 0).any(1), 230, 60).astype(np.uint8)
    ims = [Image.fromarray(m.T[::-1]).resize((m.shape[0] * 5, m.shape[1] * 5), 0) for m in (a, b, c)]
    out = Image.new("L", (ims[0].width, sum(i.height + 6 for i in ims)))
    y = 0
    for i in ims:
        out.paste(i, (0, y)); y += i.height + 6
    out.save(path)


main()
