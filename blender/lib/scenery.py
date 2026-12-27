"""Rocks, trees and driftwood of our own making, planted by blender/make_land.py.

Colour lives on the vertices. In a "Leaf" material alpha is how far the wind
moves that point; in "Rock" it is how open to the sky it is.
"""

import math
import random
import re
from pathlib import Path

import bmesh
import bpy
import numpy as np
from mathutils import Matrix, Vector, noise

from sculpt import Clay, cut, melt, noise3

SHAPES = {"crag": 10, "boulder": 40, "pebble": 3, "pine": 99, "bush": 5, "driftwood": 3, "stick": 6, "slab": 6}


def _finish(name, bm, material, smooth):
    me = bpy.data.meshes.new(name)
    bm.normal_update()
    bm.to_mesh(me)
    bm.free()
    me.validate()
    m = bpy.data.materials.get(material) or bpy.data.materials.new(material)
    me.materials.append(m)
    for p in me.polygons:
        p.use_smooth = smooth
    me.color_attributes.active_color_index = 0
    me.color_attributes.render_color_index = 0
    return me


def _rock(name, rng, cuts, squash, detail):
    """A lump with flat faces sliced off it, as if split by frost."""
    bm = bmesh.new()
    bmesh.ops.create_icosphere(bm, subdivisions=detail, radius=1.0)
    paint = bm.verts.layers.float_color.new("Color")
    planes = []
    for _ in range(cuts):
        n = Vector((rng.gauss(0, 1), rng.gauss(0, 1), rng.gauss(0.15, 0.8))).normalized()
        planes.append((n, rng.uniform(0.52, 0.86)))
    for v in bm.verts:
        for n, d in planes:
            over = v.co.dot(n) - d
            if over > 0:
                v.co -= n * over
        v.co = Vector((v.co.x * squash[0], v.co.y * squash[1], v.co.z * squash[2]))
        v[paint] = (0.5, 0.5, 0.5, 0.45 + 0.55 * max(0.0, min(1.0, v.co.z / squash[2] + 0.55)))
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=0.02)
    return _finish(name, bm, "Rock", True)


def _beds(s, rng, long, deep, low, high, thin, thick, ragged):
    """Rock laid down in beds and broken by frost: every bed has its own
    thickness, its own blocks, and each block has slid or broken off by itself.
    The face looks towards +y; it runs back into the hill."""
    tilt, roll = rng.uniform(-0.17, 0.17), rng.uniform(-0.10, 0.10)
    bend = s.noise(1.7, rng.randint(0, 9999)) * 0.13
    up = s.z + s.x * tilt + s.y * roll + bend
    ends = 1 - np.clip(np.abs(s.x) / long, 0, 1) ** 2.4
    rock = np.full(s.x.shape, 9.0)
    z = low
    while z < high:
        h = rng.choice((rng.uniform(thin, thin * 2), rng.uniform(thin, thick), rng.uniform(thick * 0.7, thick)))
        rise = (z + h / 2 - low) / (high - low)
        # Joints run up through a bed at odd places and never quite straight.
        x, edges = -long * rng.uniform(0.80, 1.0), []
        while x < long * 0.9:
            w = rng.uniform(0.22, 0.75) if rng.random() < 0.6 else rng.uniform(0.75, 1.7)
            edges.append((x, min(x + w, long)))
            x += w
        wob = s.noise(0.7, rng.randint(0, 9999)) * 0.10
        for a, b in edges:
            if rng.random() < 0.10 * ragged and rise > 0.35:
                continue  # fallen out
            out = deep * (0.62 - 0.50 * rise) * rng.uniform(0.45, 1.25) + rng.uniform(-0.16, 0.16) * ragged
            skew, yaw = rng.uniform(-0.25, 0.25), rng.uniform(-0.28, 0.28)
            mid = (a + b) / 2
            front = s.y - (out * (0.35 + 0.65 * ends)) - (s.x - mid) * yaw + wob
            sides = np.maximum(a - s.x, s.x - b) + (up - z) * skew * 0.4 + rng.uniform(0.0, 0.018) + wob * 0.35
            flat = np.maximum(z - up, up - (z + h - rng.uniform(-0.01, 0.02)))
            back = -deep - s.y
            block = np.maximum(np.maximum(front, sides), np.maximum(flat, back))
            rock = np.minimum(rock, block)
        z += h
    # Solid behind its broken face, or every joint would open into a cave.
    rise = np.clip((up - low) / (high - low), 0, 1)
    heart = np.maximum(s.y - deep * (0.62 - 0.50 * rise) * (0.35 + 0.65 * ends) * 0.55 + 0.10, np.maximum(-deep - s.y, np.abs(s.x) - long * 0.86))
    return np.minimum(rock, np.maximum(heart, up - high * 0.93))


def _skyward(me, low, high):
    """Alpha is how open to the sky it is: darker down where it meets the ground."""
    c = np.empty(len(me.vertices) * 4, np.float32)
    at = np.empty(len(me.vertices) * 3, np.float32)
    me.color_attributes[0].data.foreach_get("color", c)
    me.vertices.foreach_get("co", at)
    c[3::4] = np.clip(0.48 + 0.55 * (at[2::3] - low) / (high - low), 0.40, 1)
    me.color_attributes[0].data.foreach_set("color", c)
    return me


def _weathered(field, times):
    """Rub a shape down: whatever is thinner than a step or two goes, corners round off."""
    for _ in range(times):
        for axis in range(3):
            f = np.pad(field, [(1, 1) if a == axis else (0, 0) for a in range(3)], mode="edge")
            take = lambda i: np.take(f, range(i, i + field.shape[axis]), axis)
            field = (take(0) + 2 * take(1) + take(2)) / 4
    return field


def crag(name, rng):
    """Where bedrock breaks out of a slope, after reference/cliff and rock-turf."""
    long, high = rng.uniform(1.5, 2.3), rng.uniform(0.75, 1.35)
    s = Clay((-long - 0.15, -1.35, -1.3), (long + 0.15, 1.15, high + 0.2), 0.05)
    rock = _beds(s, rng, long, 1.2, -1.25, high, 0.11, 0.50, 1.0)
    # A lower and a broken skyline, never a wall of one height.
    seed = rng.randint(0, 9999)
    top = high * (0.62 + 0.38 * noise3(s.x / 0.9, s.y / 1.4, s.x * 0, seed)) - 0.30 * (np.abs(s.x) / long) ** 2 * high
    rock = -melt(-rock, -(s.z - top), 0.05)
    rock = rock + s.noise(0.55, seed + 1) * 0.045 + s.noise(0.21, seed + 2) * 0.022 + s.noise(0.10, seed + 3) * 0.009
    # Frost and rain take off what is thin: no needles or paper edges.
    rock = _weathered(rock, 1)
    me = s.mesh(name, rock, lambda p, n: np.full((len(p), 3), 0.5), "Rock", faces=2400)
    return _skyward(me, -0.6, high)


def _broken(name, rng):
    """A block fallen from the cliff not long ago: flat beds, sharp corners, a split."""
    long, deep, high = rng.uniform(0.62, 1.05), rng.uniform(0.45, 0.72), rng.uniform(0.30, 0.62)
    s = Clay((-1.25, -1.1, -0.62), (1.25, 1.1, 0.95), 0.045)
    lean = rng.uniform(-0.35, 0.35)
    z = s.z + s.x * lean + s.y * rng.uniform(-0.3, 0.3)
    rock = np.maximum(np.maximum(np.abs(s.x) - long, np.abs(s.y) - deep), np.abs(z) - high)
    for _ in range(rng.randint(5, 8)):
        n = Vector((rng.gauss(0, 1), rng.gauss(0, 1), rng.gauss(0, 0.45))).normalized()
        reach = abs(n.x) * long + abs(n.y) * deep + abs(n.z) * high
        rock = np.maximum(rock, s.x * n.x + s.y * n.y + z * n.z - reach * rng.uniform(0.55, 0.84))
    seed = rng.randint(0, 9999)
    # Beds weather at different speeds, so the sides are stepped.
    bed = noise3(z / rng.uniform(0.10, 0.17), s.x * 0.25, s.y * 0.25, seed)
    rock = rock + np.sign(bed) * np.minimum(np.abs(bed) * 3, 1) * 0.048 * np.clip((high - 0.03 - np.abs(z)) / 0.10, 0, 1)
    split = s.x * rng.uniform(0.6, 1) + s.y * rng.uniform(-0.7, 0.7) - rng.uniform(-0.3, 0.3) + s.noise(0.5, seed + 4) * 0.09
    rock = rock + 0.11 * np.exp(-((split / 0.032) ** 2))
    rock = rock + s.noise(0.42, seed + 1) * 0.055 + s.noise(0.17, seed + 2) * 0.030 + s.noise(0.09, seed + 3) * 0.012
    me = s.mesh(name, rock, lambda p, n: np.full((len(p), 3), 0.5), "Rock", faces=1700)
    return _skyward(me, -0.4, 0.6)


def boulder(name, rng):
    """After reference/rock-turf/02 and /03 and reference/cliff: what lies about on a shore came
    there in different ways, and one kind lies beside the other."""
    kinds = (_worn, _broken, _loaf, _leaves, _split, _broken, _wedge, _leaves)
    if name == "boulder_28":  # the biggest on the cove's beach: as it was before there were these kinds, when it was boulder_10
        return _broken(name, random.Random(9 * 71 + len("boulder")))
    return kinds[int(name.split("_")[1]) % len(kinds)](name, rng)


def _skin(s, rock, rng, coarse, fine, pits):
    """What years do to a face: hollows, grain, and pits where softer bits fell out."""
    seed = rng.randint(0, 9999)
    rock = rock + s.noise(0.50, seed) * coarse + s.noise(0.19, seed + 1) * fine + s.noise(0.09, seed + 2) * fine * 0.45
    if pits:
        holes = np.clip(s.noise(0.15, seed + 3) - 0.28, 0, 1) * np.clip(s.noise(0.7, seed + 4) + 0.25, 0, 1)
        rock = rock + holes * pits
    return rock


def _loaf(name, rng):
    """Rolled about by the sea till it was round, then left lying: long, low, one side
    flatter, one end lately broken off."""
    s = Clay((-1.6, -1.25, -0.75), (1.6, 1.25, 0.95), 0.048)
    long, deep, tall = rng.uniform(1.0, 1.35), rng.uniform(0.55, 0.85), rng.uniform(0.36, 0.58)
    power = rng.uniform(2.3, 3.2)  # between an egg and a box
    bend = s.y + 0.16 * rng.uniform(-1, 1) * s.x ** 2
    taper = 1 + s.x * rng.uniform(-0.22, 0.22)
    size = (np.abs(s.x / long) ** power + np.abs(bend / (deep * taper)) ** power + np.abs(s.z / (tall * taper)) ** power) ** (1 / power)
    rock = (size - 1) * tall
    n = Vector((rng.choice((-1, 1)), rng.uniform(-0.6, 0.6), rng.uniform(-0.2, 0.7))).normalized()
    cut = s.x * n.x + s.y * n.y + s.z * n.z - long * rng.uniform(0.60, 0.82) + s.noise(0.45, rng.randint(0, 9999)) * 0.07
    rock = -melt(-rock, -cut, 0.025)
    # One band of harder rock stands out a little all round.
    band = s.z + s.x * rng.uniform(-0.4, 0.4) + s.y * rng.uniform(-0.3, 0.3) - rng.uniform(-0.1, 0.2)
    rock = rock - 0.035 * np.exp(-((band / 0.05) ** 2))
    rock = _skin(s, rock, rng, 0.050, 0.014, 0.10)
    return _skyward(s.mesh(name, rock, lambda p, n: np.full((len(p), 3), 0.5), "Rock", faces=1500), -0.35, 0.5)


def _leaves(name, rng):
    """A piece of layered cliff that fell on its side: the beds stand open like the leaves of a
    wet book, some broken shorter than others."""
    s = Clay((-1.4, -1.25, -0.95), (1.4, 1.25, 1.15), 0.038)
    lean, roll = rng.uniform(0.15, 0.85) * rng.choice((-1, 1)), rng.uniform(-0.3, 0.3)
    over = Vector((-lean, -roll, 1)).normalized()
    z = s.x * over.x + s.y * over.y + s.z * over.z
    along = Vector((1, 0, 0)) - over * over.x
    along.normalize()
    across = over.cross(along)
    x = s.x * along.x + s.y * along.y + s.z * along.z
    y = s.x * across.x + s.y * across.y + s.z * across.z
    wave = s.noise(0.9, rng.randint(0, 9999)) * 0.06
    rock, at, top = np.full(s.x.shape, 9.0), -0.62, rng.uniform(0.32, 0.62)
    long, deep = rng.uniform(0.75, 1.0), rng.uniform(0.50, 0.75)
    while at < top:
        h = rng.uniform(0.09, 0.15) if rng.random() < 0.55 else rng.uniform(0.17, 0.30)
        h = max(h, top - at) if top - at - h < 0.09 else h
        side = np.full(s.x.shape, -9.0)
        start = rng.uniform(0, 6.28)
        corners = rng.randint(5, 7)
        dx, dy = rng.uniform(-0.12, 0.12), rng.uniform(-0.10, 0.10)
        for k in range(corners):
            a = start + k * 6.283 / corners + rng.uniform(-0.3, 0.3)
            reach = math.hypot(math.cos(a) * long, math.sin(a) * deep) * rng.uniform(0.70, 1.0)
            side = np.maximum(side, (x - dx) * math.cos(a) + (y - dy) * math.sin(a) - reach)
        # No corner so long and thin that it would have broken off.
        side = np.maximum(side, (np.hypot(x / long, y / deep) - 1.0) * deep)
        flat = np.maximum(at - 0.035 - z - wave, z + wave - at - h)
        # Edges rounded, so a groove runs between two beds; no hollows further in.
        rock = np.minimum(rock, -melt(-side, -flat, 0.05))
        at += h
    # Held together inside.
    rock = np.minimum(rock, np.maximum((np.hypot(x / long, y / deep) - 0.62) * deep, np.maximum(-0.6 - z - wave, z + wave - top + 0.05)))
    rock = _skin(s, rock, rng, 0.026, 0.013, 0.05)
    return _skyward(s.mesh(name, rock, lambda p, n: np.full((len(p), 3), 0.5), "Rock", faces=2100), -0.4, 0.6)


def _split(name, rng):
    """Frost got into it: two halves that still fit, one sunk and leaning away."""
    s = Clay((-1.5, -1.2, -0.75), (1.5, 1.2, 1.1), 0.048)
    long, deep, tall = rng.uniform(0.85, 1.1), rng.uniform(0.60, 0.85), rng.uniform(0.55, 0.85)
    cuts = [(Vector((rng.gauss(0, 1), rng.gauss(0, 1), rng.gauss(0.1, 0.6))).normalized(), rng.uniform(0.62, 0.90)) for _ in range(7)]
    seed, turn, gap = rng.randint(0, 9999), rng.uniform(-0.5, 0.5), rng.uniform(0.05, 0.11)

    def half(sign):
        lean = sign * rng.uniform(0.03, 0.20)
        c, d = math.cos(lean), math.sin(lean)
        x, z = (s.x - sign * gap) * c - s.z * d, (s.x - sign * gap) * d + s.z * c + (rng.uniform(0.05, 0.22) if sign > 0 else 0)
        whole = (np.sqrt((x / long) ** 2 + (s.y / deep) ** 2 + (z / tall) ** 2) - 1) * min(long, deep, tall)
        for n, far in cuts:
            reach = math.sqrt((n.x * long) ** 2 + (n.y * deep) ** 2 + (n.z * tall) ** 2) * far
            whole = -melt(-whole, -(x * n.x + s.y * n.y + z * n.z - reach), 0.045)
        crack = x + s.y * turn + noise3(s.y / 0.5, z / 0.5, x * 0, seed) * 0.10
        return -melt(-whole, sign * crack, 0.014)

    rock = np.minimum(half(-1), half(1))
    # Laid down in beds like the cliff it came from: they weather at different speeds, so ledges run
    # along it. Without them a big one is a smooth lump of clay.
    z = s.z + s.x * rng.uniform(-0.25, 0.25) + s.y * rng.uniform(-0.2, 0.2) + s.noise(0.8, seed + 5) * 0.05
    bed = noise3(z / rng.uniform(0.15, 0.22), s.x * 0.3, s.y * 0.3, seed + 6)
    # Not close under the top: there a ledge leaves a knob on a thin neck.
    crown = s.z[rock < 0].max()
    rock = rock + np.sign(bed) * np.minimum(np.abs(bed) * 3, 1) * 0.036 * np.clip((crown - 0.16 - s.z) / 0.14, 0, 1)
    rock = _skin(s, rock, rng, 0.045, 0.018, 0.0)
    return _skyward(s.mesh(name, rock, lambda p, n: np.full((len(p), 3), 0.5), "Rock", faces=1900), -0.4, 0.7)


def _wedge(name, rng):
    """One big flake that came to stand on its edge: a steep face, a sloping back, a chipped crest."""
    s = Clay((-1.3, -1.1, -0.85), (1.3, 1.1, 1.25), 0.048)
    long, high = rng.uniform(0.70, 1.0), rng.uniform(0.75, 1.05)
    steep, back = rng.uniform(0.05, 0.30), rng.uniform(0.65, 1.0)
    crest = high - np.abs(s.x + rng.uniform(-0.35, 0.35)) * rng.uniform(0.30, 0.65) + noise3(s.x / 0.28, s.x * 0, s.x * 0, rng.randint(0, 9999)) * 0.10
    face = -s.y - rng.uniform(0.28, 0.40) + s.z * steep
    slope = (s.y + s.z * back - rng.uniform(0.48, 0.62)) / math.hypot(1, back)
    ends = np.abs(s.x + s.z * rng.uniform(-0.3, 0.3)) - long + s.y * rng.uniform(-0.25, 0.25)
    rock = -melt(-np.maximum(face, slope), -np.maximum(ends, s.z - crest), 0.05)
    # Scales came off the face, one under the other.
    step = noise3(s.x / 0.75, s.z / 0.32, s.x * 0, rng.randint(0, 9999))
    rock = rock + np.where(face > slope, 0.05 * np.sign(step) * np.minimum(np.abs(step) * 4, 1), 0)
    rock = _skin(s, rock, rng, 0.050, 0.020, 0.05)
    return _skyward(s.mesh(name, rock, lambda p, n: np.full((len(p), 3), 0.5), "Rock", faces=1500), -0.4, 0.8)


def _worn(name, rng):
    """Sea-worn: a few lumps run together, faces rubbed soft, split by a crack."""
    s = Clay((-1.5, -1.4, -0.95), (1.5, 1.4, 1.15), 0.05)
    long, deep, tall = rng.uniform(0.85, 1.2), rng.uniform(0.65, 0.9), rng.uniform(0.55, 0.85)
    rock = s.ball((0, 0, 0), (long, deep, tall))
    for _ in range(rng.randint(1, 3)):
        a = rng.uniform(0, 2 * math.pi)
        r = rng.uniform(0.38, 0.6)
        rock = melt(rock, s.ball((math.cos(a) * long * 0.62, math.sin(a) * deep * 0.6, rng.uniform(-0.3, 0.15)), (r * 1.15, r, r * 0.85)), 0.16)
    # Old breaks, their edges long since rounded off.
    for k in range(rng.randint(5, 7)):
        n = Vector((rng.gauss(0, 1), rng.gauss(0, 1), rng.gauss(0.2, 0.6))).normalized()
        reach = math.sqrt((n.x * long) ** 2 + (n.y * deep) ** 2 + (n.z * tall) ** 2)
        plane = s.x * n.x + s.y * n.y + s.z * n.z - reach * rng.uniform(0.66, 0.88)
        rock = -melt(-rock, -plane, rng.uniform(0.07, 0.16))
    seed = rng.randint(0, 9999)
    rock = rock + s.noise(0.62, seed) * 0.075 + s.noise(0.24, seed + 1) * 0.026 + s.noise(0.11, seed + 2) * 0.010
    for _ in range(rng.randint(1, 2)):
        n = Vector((rng.gauss(0, 1), rng.gauss(0, 1), rng.gauss(0, 0.35))).normalized()
        seam = s.x * n.x + s.y * n.y + s.z * n.z - rng.uniform(-0.25, 0.25) + s.noise(0.5, seed + 5) * 0.12
        rock = rock + 0.085 * np.exp(-((seam / 0.045) ** 2))
    me = s.mesh(name, rock, lambda p, n: np.full((len(p), 3), 0.5), "Rock", faces=1300)
    # Alpha is how open to the sky: darker down where it meets the ground.
    c = np.empty(len(me.vertices) * 4, np.float32)
    at = np.empty(len(me.vertices) * 3, np.float32)
    me.color_attributes[0].data.foreach_get("color", c)
    me.vertices.foreach_get("co", at)
    c[3::4] = np.clip(0.62 + at[2::3] * 0.75, 0.35, 1)
    me.color_attributes[0].data.foreach_set("color", c)
    return me


def pebble(name, rng):
    return _rock(name, rng, 7, (0.17, 0.13, 0.07), 2)


def _tube(bm, paint, points, radii, sides, color, sway):
    rings = []
    for i, (p, r) in enumerate(zip(points, radii)):
        way = (points[min(i + 1, len(points) - 1)] - points[max(i - 1, 0)]).normalized()
        a = way.orthogonal().normalized()
        b = way.cross(a)
        ring = []
        for k in range(sides):
            t = 2 * math.pi * k / sides
            v = bm.verts.new(p + (a * math.cos(t) + b * math.sin(t)) * r)
            light = 0.8 + 0.35 * math.sin(k * 2.4 + i)
            v[paint] = (*[c * light for c in color], sway(p))
            ring.append(v)
        rings.append(ring)
    for r0, r1 in zip(rings, rings[1:]):
        for k in range(sides):
            n = (k + 1) % sides
            bm.faces.new((r0[k], r0[n], r1[n], r1[k]))
    bm.faces.new(rings[-1])


def _limb(bm, paint, uv, points, radii, sides, sway):
    """Bark-covered wood. UVs are metres round it and along it, for the plates."""
    rings, along = [], 0.0
    a = None
    for i, (p, r) in enumerate(zip(points, radii)):
        way = (points[min(i + 1, len(points) - 1)] - points[max(i - 1, 0)]).normalized()
        a = (a - way * a.dot(way)).normalized() if a else way.orthogonal().normalized()
        b = way.cross(a)
        if i:
            along += (p - points[i - 1]).length
        ring = []
        for k in range(sides):
            t = 2 * math.pi * k / sides
            v = bm.verts.new(p + (a * math.cos(t) + b * math.sin(t)) * r * (1 + 0.10 * noise.noise(p * 2.2 + Vector((k * 1.7, 0, 0)))))
            v[paint] = (min(1.0, r / 0.25), 0.0, 0.0, sway(p))
            ring.append(v)
        rings.append((ring, along, r))
    for (r0, l0, w0), (r1, l1, w1) in zip(rings, rings[1:]):
        for k in range(sides):
            n = (k + 1) % sides
            f = bm.faces.new((r0[k], r0[n], r1[n], r1[k]))
            f.material_index = 1
            for loop, (turn, l) in zip(f.loops, ((k, l0), (k + 1, l0), (k + 1, l1), (k, l1))):
                loop[uv].uv = (2 * math.pi * turn / sides * max(radii[0], 0.03), l)
    bm.faces.new(rings[-1][0]).material_index = 1


def _wander(rng, start, way, long, steps, kink, lift, sharpest=3.2):
    """A crooked line that keeps changing its mind, then turns up to the light.
    `sharpest`: how far it may turn in one step; wood bends, it is not a pipe with elbows."""
    points, way = [start], way.normalized()
    for i in range(steps):
        to = (way + Vector((rng.gauss(0, kink), rng.gauss(0, kink), rng.gauss(0, kink * 0.6) + lift * (i / steps)))).normalized()
        turn = way.angle(to, 0.0)
        way = way.slerp(to, min(1.0, sharpest / max(turn, 1e-6))).normalized()
        points.append(points[-1] + way * long / steps)
    return points, way


def _roots(name, bm, paint, uv, trunk, stout):
    """Wind-thrown weight on thin soil: the foot spreads into roots that hump out
    of the ground, wander and dive. Its own dice, so the tree above stays as it is."""
    rng = random.Random(name + " roots")
    t = -trunk[0].z / max(trunk[1].z - trunk[0].z, 0.01)
    foot = trunk[0].lerp(trunk[1], min(max(t, 0.0), 1.0))
    turn = rng.uniform(0, 6.28)
    count = rng.randint(6, 9)
    for i in range(count):
        turn += 6.283 / count * rng.uniform(0.55, 1.45)
        thick = stout * rng.uniform(0.30, 0.66)
        reach = rng.uniform(0.75, 2.1) * (0.6 + stout * 2)
        way = turn
        p = foot + Vector((math.cos(way), math.sin(way), 0)) * stout * 0.30 + Vector((0, 0, rng.uniform(0.16, 0.50)))
        points, radii = [p], [thick * 1.15]
        for k in range(1, 10):
            u = k / 9
            way += rng.gauss(0, 0.30)
            p = p + Vector((math.cos(way), math.sin(way), 0)) * reach / 9 * (0.45 + 1.1 * min(1.0, u * 2.5))
            hump = 0.030 * math.sin(u * 11 + i * 2.1) * (1 - u)
            points.append(Vector((p.x, p.y, points[0].z * (1 - u) ** 5 - thick * 0.25 - 0.42 * u ** 1.7 * (0.6 + stout * 2) + hump)))
            radii.append(thick * (1 - 0.80 * u) * rng.uniform(0.86, 1.12))
        _limb(bm, paint, uv, points, radii, 6, lambda p: 0.0)


# How a pine may have grown: height, how thick for it, lean, how crooked, where the
# crown begins, main limbs, their length, how flat they lie, dead branches below.
HABITS = {
    "crooked": ((4.2, 6.6), 1.00, (0.05, 0.40), 0.18, 0.46, (6, 8), 1.00, 0.00, (1, 4)),
    "swept": ((3.4, 5.4), 1.15, (0.45, 0.85), 0.16, 0.42, (6, 8), 1.20, 0.10, (0, 3)),
    "flat": ((5.6, 7.8), 1.10, (0.00, 0.22), 0.10, 0.66, (7, 9), 1.25, 0.25, (2, 6)),
    "twin": ((4.4, 6.4), 0.95, (0.10, 0.30), 0.15, 0.52, (4, 6), 0.95, 0.00, (0, 3)),
    "young": ((2.6, 3.9), 0.72, (0.00, 0.15), 0.08, 0.24, (8, 10), 0.62, -0.10, (0, 1)),
    "old": ((5.0, 7.4), 1.35, (0.05, 0.45), 0.24, 0.50, (5, 7), 1.10, 0.10, (5, 9)),
}
HABIT_ORDER = ("crooked", "old", "flat", "swept", "twin", "crooked", "young", "flat", "crooked", "swept", "old")


def pine(name, rng):
    """A shore pine, after reference/pine: a thick crooked trunk under plates of
    bark, limbs that fork and fork again, and clouds of needles. No two are alike.
    Needles are drawn by painted.wesl on small leaves of nothing, two to a shoot:
    u is 20 + 4 for each kind of shoot, with -1..1 across; v runs from root to tip."""
    habit = HABIT_ORDER[(int(name.rsplit("_", 1)[1]) - 1) % len(HABIT_ORDER)]
    height, girth, leans, kink, crown, count, spread, level, dead = HABITS[habit]
    bm = bmesh.new()
    paint = bm.verts.layers.float_color.new("Color")
    uv = bm.loops.layers.uv.new("UVMap")
    soft = {}  # which way the needles face the light: out of their cloud
    tall = rng.uniform(*height)
    stout = (0.15 + tall * 0.018) * girth * rng.uniform(0.88, 1.15)
    sway = lambda p: max(0.0, p.z / 7.5) ** 2 * 0.45
    tips = []

    def branch(start, way, long, thick, depth, bare=False):
        line, end = _wander(rng, start, way, long, 4, 0.30, 0.10 if bare else 0.50 - level)
        _limb(bm, paint, uv, line, [thick * (1 - (0.85 if bare else 0.55) * i / 4) for i in range(5)], 6 if depth == 0 and not bare else 4, sway)
        if bare:
            if depth < 1 and long > 0.5:
                branch(line[2], Matrix.Rotation(rng.uniform(-1, 1), 3, "Z") @ end, long * 0.45, thick * 0.4, depth + 1, True)
            return
        if depth == 2 or long < 0.55:
            tips.append((line[-1], end))
            if rng.random() < 0.45:
                tips.append((line[2] + Vector((0, 0, 0.12)), end))
            return
        for i in range(3 if depth == 0 else 2):
            turn = rng.uniform(0.45, 0.95) * (1 if i % 2 else -1) if i < 2 else rng.uniform(-0.2, 0.2)
            to = Matrix.Rotation(turn, 3, "Z") @ end
            to.z = to.z * 0.5 + rng.uniform(0.0, 0.35) * (1 - level)
            branch(line[-1 if i < 2 else 3], to, long * rng.uniform(0.55, 0.78), thick * 0.46, depth + 1)

    def stem(start, way, long, thick, begin):
        line, _ = _wander(rng, start, way, long, 9, kink, 0.25, 0.30)
        n = len(line)
        _limb(bm, paint, uv, line, [thick * (1.0 - 0.62 * i / (n - 1)) + (0.10 * girth if i == 0 and begin < 0 else 0) for i in range(n)], 9, sway)
        on = lambda t: line[int(t * (n - 1))].lerp(line[min(int(t * (n - 1)) + 1, n - 1)], t * (n - 1) % 1)
        limbs, turn = rng.randint(*count), rng.uniform(0, 6.28)
        first = max(begin, crown + rng.uniform(-0.08, 0.08))
        for i in range(limbs):
            t = first + (1.0 - first) * (i / (limbs - 1)) ** rng.uniform(0.85, 1.15)
            turn += 2.4 + rng.uniform(-0.6, 0.6)
            out = Vector((math.cos(turn) + 0.42, math.sin(turn), 0.30 - level * 0.6 + 0.75 * max(0, t - 0.7)))  # all leaning downwind
            reach = 1.75 - 1.4 * abs(t - 0.62) if habit == "young" else 1.95 - 0.95 * t
            branch(on(t), out, reach * spread * rng.uniform(0.70, 1.25) * (0.75 + tall / 14), thick * 0.46 * (1.25 - t * 0.5), 0)
        for _ in range(rng.randint(*dead)):
            turn = rng.uniform(0, 6.28)
            branch(on(rng.uniform(0.22, max(0.3, first + 0.1))), Vector((math.cos(turn), math.sin(turn), rng.uniform(-0.25, 0.35))), rng.uniform(0.25, 1.1), thick * rng.uniform(0.12, 0.22), 0, True)
        return line

    lean, about = rng.uniform(*leans), rng.uniform(-0.5, 0.5)
    trunk = stem(Vector((0, 0, -0.35)), Vector((lean, about * (0.15 + lean), 1)), tall, stout, -1)
    if habit == "twin":
        fork = trunk[rng.randint(1, 3)]
        stem(fork, Vector((-0.5 * lean - 0.25, rng.choice((-1, 1)) * rng.uniform(0.35, 0.6), 1)), tall * rng.uniform(0.6, 0.8), stout * 0.68, 0.35)

    def shoot(root, axis, long, tone, out, free):
        """A twig in its needles: two leaves crossed along it."""
        axis = axis.normalized()
        side = axis.cross(Vector((rng.gauss(0, 1), rng.gauss(0, 1), rng.gauss(0, 1))))
        side = side.normalized() if side.length > 1e-3 else axis.orthogonal().normalized()
        for a in (side, axis.cross(side)):
            u = 20.0 + 4.0 * rng.randint(0, 11)
            half = long * 0.46
            vs = [bm.verts.new(p) for p in (root - a * half, root + a * half, root + a * half + axis * long, root - a * half + axis * long)]
            for v, end in zip(vs, (0, 0, 1, 1)):
                v[paint] = (*tone, min(1.0, sway(v.co) + free * (0.3 + 0.7 * end)))
                soft[v] = out
            f = bm.faces.new(vs)
            for loop, at in zip(f.loops, ((u - 1, 1.0), (u + 1, 1.0), (u + 1, 0.0), (u - 1, 0.0))):
                loop[uv].uv = at  # glTF counts from the other end

    dark, light = Vector((0.022, 0.044, 0.026)), Vector((0.105, 0.140, 0.046))
    own = rng.uniform(-1, 1)  # one tree is bluer, the next one yellower
    dark = Vector((dark.x * (1 + 0.15 * own), dark.y, dark.z * (1 - 0.25 * own)))
    light = Vector((light.x * (1 + 0.22 * own), light.y * (1 + 0.05 * own), light.z * (1 - 0.35 * own)))
    low, high = min(p.z for p, _ in tips), max(p.z for p, _ in tips)
    thickness = rng.uniform(0.85, 1.15)
    for tip, way in tips:
        r = rng.uniform(0.38, 0.72) * (0.8 if habit == "young" else 1.0)
        c = tip + Vector((0, 0, r * 0.12))
        roof = (tip.z - low) / max(high - low, 0.1)  # the top of the crown sees the sky
        # Thin twigs out into the cloud, and the sprays keep close to them: none hangs in the air.
        about, twigs = rng.uniform(0, 6.28), []
        for i in range(4):
            a, rise = about + i * 1.571 + rng.uniform(-0.3, 0.3), rng.uniform(-0.12, 0.55)
            to = Vector((math.cos(a) * 1.05, math.sin(a) * 1.05, rise)) * r * rng.uniform(0.72, 0.95)
            twigs.append(to)
            _limb(bm, paint, uv, [tip, tip + to], [0.011, 0.004], 3, sway)
        for k in range(round(34 * thickness * (0.55 + 0.75 * r))):
            deep = k % 4 == 0  # the old ones inside, long and dark, that close the gaps
            u, h = rng.uniform(0, 2 * math.pi), rng.uniform(-0.45, 1.0)
            ring = math.sqrt(max(0.0, 1 - h * h))
            d = Vector((ring * math.cos(u), ring * math.sin(u), h))
            root = c + Vector((d.x * 1.2, d.y * 1.2, d.z * (0.55 if h > 0 else 0.30))) * r * (rng.uniform(0.0, 0.35) if deep else rng.uniform(0.40, 0.95))
            if not deep:
                near = max(twigs, key=lambda t: t.dot(d) / t.length)
                root = root.lerp(tip + near * min(1.0, (root - tip).length / near.length), 0.60)
            axis = Vector((d.x * 0.95 + 0.15, d.y * 0.95, d.z * 0.5 + (0.15 if deep else 0.50))) + Vector((rng.gauss(0, 0.22), rng.gauss(0, 0.22), rng.gauss(0, 0.15)))
            sun = 0.0 if deep else max(0.0, min(1.0, 0.16 + h * 0.40 + roof * 0.30 + rng.uniform(-0.16, 0.20)))
            tone = dark.lerp(light, sun)
            if not deep and rng.random() < 0.012:
                tone = Vector((0.095, 0.060, 0.030))  # a twig that died
            shoot(root, axis, rng.uniform(0.34, 0.44) if deep else rng.uniform(0.22, 0.36), tone, (d + Vector((0, 0, 0.55))).normalized(), 0.05)
    _roots(name, bm, paint, uv, trunk, stout)
    bm.verts.index_update()
    turned = {v.index: n for v, n in soft.items()}
    me = _finish(name, bm, "Leaf_Pine", True)
    me.materials.append(bpy.data.materials.get("Bark") or bpy.data.materials.new("Bark"))
    me.normals_split_custom_set_from_vertices([turned.get(v.index, v.normal) for v in me.vertices])
    me["stout"] = stout * 1.15
    return me


def bush(name, rng):
    """Lantana, after reference/mine/wild-plants/01: thin stems that rise from one
    foot and arch over, broad toothed leaves in pairs, each pair across the last,
    and at the ends round heads of flower, white and gold inside and pink outside.

    painted.wesl draws the veins, the teeth and the flowers' eyes from the uv.
    A leaf: how far across, -1 to 1, and 2 to 3 along it. A flower: -1 to 1
    across, and 4 to 6. Leaves keep one size, so bushes grow by having more."""
    bm = bmesh.new()
    paint = bm.verts.layers.float_color.new("Color")
    uv = bm.loops.layers.uv.new("UVMap")
    dark, light, young = Vector((0.021, 0.058, 0.026)), Vector((0.050, 0.112, 0.036)), Vector((0.098, 0.165, 0.046))
    broad, tall = rng.uniform(0.62, 0.82), rng.uniform(0.52, 0.74)
    up = Vector((0, 0, 1))

    def open_to_sky(p):
        """0 deep inside, 1 at the outside: leaves in there get little light."""
        return max(0.0, min(1.0, (math.sqrt((p.x / broad) ** 2 + (p.y / broad) ** 2 + (max(p.z, 0) / tall) ** 2) - 0.35) / 0.6))

    def sway(p):
        return 0.02 + 0.10 * max(0.0, p.z / tall) ** 1.5

    def face(points, tones, uvs):
        vs = [bm.verts.new(p) for p in points]
        for v, c in zip(vs, tones):
            v[paint] = (*c, sway(v.co))
        return vs, uvs

    def skin(vs, uvs, corners):
        for tri in corners:
            f = bm.faces.new([vs[k] for k in tri])
            for loop, k in zip(f.loops, tri):
                loop[uv].uv = (uvs[k][0], 1.0 - uvs[k][1])  # glTF counts from the other end

    def leaf(root, way, long, tone):
        """Folded a little along its rib, arched, its tip hanging."""
        way = way.normalized()
        side = way.cross(up)
        side = side.normalized() if side.length > 0.05 else way.orthogonal().normalized()
        side = (side + up * rng.uniform(-0.35, 0.35)).normalized()
        top = side.cross(way).normalized()
        wide, fold, hang = long * rng.uniform(0.33, 0.39), rng.uniform(0.10, 0.34), rng.uniform(0.18, 0.42)
        def rib(t):
            return root + way * long * t + top * long * (0.16 * math.sin(t * 2.4) - hang * t * t)
        points, uvs = [], []
        for t, w in ((0.0, 0.0), (0.13, 0.74), (0.36, 1.0), (0.70, 0.66), (1.0, 0.0)):
            m = rib(t)
            if w == 0:
                points.append(m), uvs.append((0.0, 2.0 + t))
            else:
                for k in (-1, 0, 1):
                    points.append(m + side * k * wide * w + top * abs(k) * fold * wide * w)
                    uvs.append((float(k), 2.0 + t))
        vs, uvs = face(points, [tone] * 11, uvs)
        skin(vs, uvs, [(0, 2, 1), (0, 3, 2), (1, 2, 5, 4), (2, 3, 6, 5), (4, 5, 8, 7), (5, 6, 9, 8), (7, 8, 10), (8, 9, 10)])

    def head(at, way):
        """A dome of small flowers. The outer ones opened first and have turned pink."""
        way = way.normalized()
        a = way.orthogonal().normalized()
        b = way.cross(a)
        size = rng.uniform(0.021, 0.028)
        pink, white = Vector((0.62, 0.17, 0.42)), Vector((0.74, 0.66, 0.50))
        for ring, n in ((0.0, 1), (0.52, 6), (1.0, 11)):
            start = rng.uniform(0, 6.28)
            for k in range(n):
                t = start + 6.283 * k / n
                lean = ring * 1.15
                out = way * math.cos(lean) + (a * math.cos(t) + b * math.sin(t)) * math.sin(lean)
                c = at + out * size
                x = out.orthogonal().normalized()
                y = out.cross(x)
                r, turn = size * rng.uniform(0.34, 0.42), rng.uniform(0, 1.57)
                x, y = x * math.cos(turn) + y * math.sin(turn), y * math.cos(turn) - x * math.sin(turn)
                tone = white.lerp(pink, max(0.0, min(1.0, (ring - 0.45) * 2.0 + rng.uniform(-0.25, 0.25))))
                vs, uvs = face([c - x * r - y * r, c + x * r - y * r, c + x * r + y * r, c - x * r + y * r], [tone] * 4, [(-1, 4), (1, 4), (1, 6), (-1, 6)])
                skin(vs, uvs, [(0, 1, 2, 3)])

    def stalk(points, thick, tone):
        """Three-sided, and thin enough that nobody can tell."""
        rings = []
        for k, p in enumerate(points):
            way = (points[min(k + 1, len(points) - 1)] - points[max(k - 1, 0)]).normalized()
            a = way.orthogonal().normalized()
            b = way.cross(a)
            r = thick * (1 - 0.6 * k / max(1, len(points) - 1))
            vs, _ = face([p + (a * math.cos(t) + b * math.sin(t)) * r for t in (0, 2.094, 4.189)], [tone * (0.45 + 0.55 * open_to_sky(p))] * 3, None)
            rings.append(vs)
        for r0, r1 in zip(rings, rings[1:]):
            for k in range(3):
                n = (k + 1) % 3
                bm.faces.new((r0[k], r0[n], r1[n], r1[k]))

    stems = rng.randint(40, 48)
    for i in range(stems):
        # Spread evenly over the dome, from upright in the middle to lying outside.
        turn = i * 2.39996 + rng.uniform(-0.35, 0.35)
        out = math.sqrt((i + 0.5) / stems) * rng.uniform(0.88, 1.08)
        lean = out * 1.42
        aim = Vector((math.cos(turn) * math.sin(lean) * broad + 0.07, math.sin(turn) * math.sin(lean) * broad, math.cos(lean) * tall)) * rng.uniform(0.84, 1.12)
        aim.z = max(aim.z, 0.07)
        foot = Vector((math.cos(turn), math.sin(turn), 0)) * rng.uniform(0.01, 0.10) - up * 0.04
        # Up first, then over: the bend is where the stem grew towards the light.
        bend = foot.lerp(aim, 0.45) + up * (0.10 + 0.13 * out)
        line = [foot * (1 - t) ** 2 + bend * 2 * t * (1 - t) + aim * t * t for t in (0, 0.25, 0.5, 0.75, 1.0)]
        stalk(line, rng.uniform(0.005, 0.008), Vector((0.085, 0.075, 0.040)))
        pairs = rng.randint(5, 6)
        quarter = rng.uniform(0, 3.14)
        for k in range(pairs):
            t = 0.36 + 0.64 * (k / (pairs - 1)) ** 0.85
            at = foot * (1 - t) ** 2 + bend * 2 * t * (1 - t) + aim * t * t
            along = ((bend - foot) * (1 - t) + (aim - bend) * t).normalized()
            a = along.orthogonal().normalized()
            b = along.cross(a)
            last = k / (pairs - 1)
            long = rng.uniform(0.085, 0.118) * (1.0 - 0.42 * max(0.0, last - 0.6) / 0.4)
            for half in (0, 3.1416):
                w = quarter + k * 1.5708 + half + rng.uniform(-0.3, 0.3)
                way = (a * math.cos(w) + b * math.sin(w)) + along * (0.35 + 0.5 * last) + up * 0.22
                sky = open_to_sky(at)
                tone = dark.lerp(light, rng.uniform(0.0, 1.0) * 0.6 + 0.4 * sky).lerp(young, 0.75 * max(0.0, last - 0.72) / 0.28 * rng.uniform(0.4, 1.0))
                if rng.random() < 0.022:
                    tone = Vector((0.20, 0.155, 0.035))  # an old one, gone yellow
                leaf(at, way, long, tone * (0.26 + 0.74 * sky))
        if out > 0.2 and rng.random() < 0.34:
            for _ in range(rng.choice((1, 1, 2))):
                way = (aim.normalized() * 0.6 + up * 0.7 + Vector((rng.gauss(0, 0.3), rng.gauss(0, 0.3), 0))).normalized()
                top = aim + way * rng.uniform(0.055, 0.085)
                stalk([aim, top], 0.003, Vector((0.075, 0.120, 0.045)))
                head(top - way * 0.012, way)
    return _finish(name, bm, "Leaf_Shrub", True)


def _drift(me, limbs, open_at):
    """What painted.wesl needs to draw weathered grain: where each point lies
    across its limb (red, green) and along it (blue). Alpha: open to the sky."""
    n = len(me.vertices)
    P = np.empty(n * 3)
    me.vertices.foreach_get("co", P)
    P = P.reshape(-1, 3)
    best, out = np.full(n, 1e9), np.zeros((n, 3))
    up = np.array((0.13, 0.31, 0.94))
    for k, (points, radii) in enumerate(limbs):
        gone = (k * 1.37) % 5
        for a, b, ra, rb in zip(points, points[1:], radii, radii[1:]):
            a, d = np.array(a, float), np.array(b, float) - np.array(a, float)
            long = max(np.linalg.norm(d), 1e-6)
            w = d / long
            t = np.clip((P - a) @ w / long, 0, 1)
            off = P - a - np.outer(t, d)
            far = np.linalg.norm(off, axis=1) - (ra + (rb - ra) * t)
            u = np.cross(up, w)
            u /= max(np.linalg.norm(u), 1e-6)
            v = np.cross(w, u)
            here = far < best
            best[here] = far[here]
            out[here] = np.stack([off @ u + 0.5, off @ v + 0.5, (gone + t * long) / 8], -1)[here]
            gone += long
    c = np.concatenate([np.clip(out, 0, 1), open_at(P)[:, None]], 1).astype(np.float32)
    layer = me.color_attributes.get("Color") or me.color_attributes.new("Color", "FLOAT_COLOR", "POINT")
    layer.data.foreach_set("color", c.ravel())
    me.color_attributes.active_color_index = me.color_attributes.render_color_index = 0
    me.materials.clear()
    me.materials.append(bpy.data.materials.get("Drift") or bpy.data.materials.new("Drift"))
    return me


def driftwood(name, rng):
    """A bleached trunk that came ashore with its roots still on: reference/driftwood."""
    long = rng.uniform(2.6, 3.8)
    n = 9
    s = Clay((-long / 2 - 0.25, -0.95, -0.12), (long / 2 + 1.05, 0.95, 1.25), 0.026)
    pts = [(long * (i / n - 0.5), 0.14 * math.sin(i * 0.9 + long), 0.11 + 0.10 * (i / n) + 0.05 * math.sin(i * 0.8)) for i in range(n + 1)]
    radii = [0.055 + 0.125 * (i / n) ** 1.3 + 0.012 * math.sin(i * 2.6) for i in range(n + 1)]
    limbs = [(pts, radii)]
    wood = s.limb(pts, radii)
    # Stubs where boughs broke off, all pointing the way it grew.
    for i in (2, 3, 4, 6, 7):
        a = Vector(pts[i])
        turn = rng.uniform(-0.3, math.pi + 0.3)
        reach = rng.uniform(0.16, 0.42)
        way = Vector((-0.55, math.cos(turn) * 0.8, max(0.15, math.sin(turn)))).normalized() * reach
        line = [tuple(a), tuple(a + way * 0.6), tuple(a + way + Vector((0, 0, 0.02)))]
        r = [radii[i] * 0.62, radii[i] * 0.42, radii[i] * 0.22]
        limbs.append((line, r))
        wood = melt(wood, s.limb(line, r), 0.05)
    # The root plate: thick arms that fork, flatten and fray.
    hub = Vector(pts[-1])
    for k in range(9):
        t = 2 * math.pi * k / 9 + rng.uniform(-0.2, 0.2)
        reach = rng.uniform(0.45, 0.80)
        out = Vector((rng.uniform(0.45, 1.1), math.cos(t), math.sin(t) * 0.9 + 0.25)).normalized()
        bend = Vector((rng.gauss(0.05, 0.08), rng.gauss(0, 0.10), rng.gauss(0.04, 0.10)))
        line = [hub - out * 0.05, hub + out * reach * 0.4, hub + out * reach * 0.75 + bend, hub + out * reach + bend * 2.2]
        for p in line:
            p.z = max(p.z, 0.03)
        r = [0.105, 0.075, 0.046, 0.020]
        limbs.append(([tuple(p) for p in line], r))
        wood = melt(wood, s.limb(line, r), 0.07)
        if k % 2:
            side = [line[1], line[1].lerp(line[2], 0.8) + Vector((0.10, rng.uniform(-0.2, 0.2), 0.12)), line[2] + Vector((0.16, rng.uniform(-0.25, 0.25), 0.22))]
            r = [0.06, 0.036, 0.014]
            limbs.append(([tuple(p) for p in side], r))
            wood = melt(wood, s.limb(side, r), 0.04)
    seed = rng.randint(0, 9999)
    # Fluted along the grain, and hollowed where the heart rotted out.
    wood = wood + noise3(s.x / 1.1, s.y / 0.075, s.z / 0.075, seed) * 0.015 + s.noise(0.35, seed + 1) * 0.018
    rot = s.ball((pts[6][0], pts[6][1] - 0.15, pts[6][2] + 0.10), (0.34, 0.07, 0.05))
    wood = cut(wood, rot, 0.03)
    me = s.mesh(name, wood, lambda p, n: np.full((len(p), 3), 0.5), "Drift", faces=5200)
    return _drift(me, limbs, lambda P: np.clip(0.40 + P[:, 2] * 1.5, 0.3, 1.0))


def stick(name, rng):
    """What the tide leaves in lines along the beach."""
    bm = bmesh.new()
    paint = bm.verts.layers.float_color.new("Color")
    grey = (0.36, 0.31, 0.285)
    long = rng.uniform(0.35, 1.0)
    pts = [Vector((long * (i / 7 - 0.5), 0.05 * math.sin(i * 1.0 + long * 9), 0.018 + 0.012 * math.sin(i * 2.1))) for i in range(8)]
    radii = [0.008, 0.016, 0.020, 0.022, 0.019, 0.018, 0.012, 0.005]
    _tube(bm, paint, pts, radii, 7, grey, lambda p: 0.0)
    a = pts[5]
    twig = [a, a + Vector((0.09, 0.08, 0.03)), a + Vector((0.2, 0.15, 0.03))]
    _tube(bm, paint, twig, [0.012, 0.009, 0.004], 5, grey, lambda p: 0.0)
    me = _finish(name, bm, "Drift", True)
    return _drift(me, [(pts, radii), (twig, [0.012, 0.009, 0.004])], lambda P: np.full(len(P), 0.9))


def slab(name, rng):
    """A flat paving stone with an uneven outline and worn edges."""
    bm = bmesh.new()
    paint = bm.verts.layers.float_color.new("Color")
    sides = rng.randint(7, 9)
    turn = rng.uniform(0, 6)
    line = [(turn + 2 * math.pi * (k + rng.uniform(-0.28, 0.28)) / sides, rng.uniform(0.84, 1.0)) for k in range(sides)]
    rings = []
    # Down from the middle of the top, over a worn edge, to below the ground.
    for shrink, z, light in ((0.45, 0.047, 1.0), (0.80, 0.045, 1.0), (0.94, 0.034, 1.0), (1.0, 0.008, 0.8), (0.98, -0.16, 0.4)):
        ring = []
        for (t0, r0), (t1, r1) in zip(line, line[1:] + [(line[0][0] + 2 * math.pi, line[0][1])]):
            for j in range(3):
                a = Vector((math.cos(t0) * r0, math.sin(t0) * r0))
                b = Vector((math.cos(t1) * r1, math.sin(t1) * r1))
                q = a.lerp(b, (j + 0.15) / 3.0)
                v = bm.verts.new((q.x * 0.42 * shrink, q.y * 0.33 * shrink, z + 0.006 * noise.noise(Vector((q.x * 2, q.y * 2, turn)))))
                v[paint] = (0.0, 0.5, 0.5, light)  # no red: walked on, so no moss
                ring.append(v)
        rings.append(ring)
    for r0, r1 in zip(rings, rings[1:]):
        for k in range(len(r0)):
            n = (k + 1) % len(r0)
            bm.faces.new((r0[k], r1[k], r1[n], r0[n]))
    bm.faces.new(rings[0])
    return _finish(name, bm, "Rock", True)


SOLID = {
    "crag": {},
    "boulder": {"solid": "hull"},
    "pebble": {"solid": "none"},
    "pine": {"solid": "trunk", "trunk_radius": 0.24, "trunk_height": 4.0},
    "bush": {"solid": "none"},
    "driftwood": {"solid": "hull"},
    "stick": {"solid": "loose", "density": 500},
    "slab": {"solid": "hull"},
}


def great_boulder():
    """The big stone on the cove's beach, modelled by itself after reference/mine/lake-shore/02. In metres;
    its zero is where the sand is."""
    # The one from the last build is not taken again: the model may have changed since.
    if old := bpy.data.meshes.get("Boulder_Great"):
        old.name = "Boulder_Great_old"
        if not old.users:
            bpy.data.meshes.remove(old)
    file = Path(__file__).resolve().parents[1] / "models/great_boulder.blend"
    with bpy.data.libraries.load(str(file)) as (inside, wanted):
        wanted.objects = [n for n in inside.objects if n == "Boulder_Great"]
    o, = wanted.objects
    me = o.data
    me.name = "Boulder_Great"
    me.materials.clear()
    me.materials.append(bpy.data.materials.get("Rock") or bpy.data.materials.new("Rock"))
    bpy.data.objects.remove(o)
    return me


def plant(things):
    """Replace everything planted last time. Each shape is one mesh, used many times."""
    col = bpy.data.collections.get("Scatter")
    if col is None:
        col = bpy.data.collections.new("Scatter")
        bpy.data.collections["World"].children.link(col)
    for o in list(col.objects):
        bpy.data.objects.remove(o)
    makers = {"crag": crag, "boulder": boulder, "pebble": pebble, "pine": pine, "bush": bush, "driftwood": driftwood, "stick": stick, "slab": slab}
    count = pines = 0
    shapes = {}
    for group in things:
        if group.kind == "gap":
            count += len(group.spots)
            continue
        for x, y, z, turn, size in group.spots:
            which = count % SHAPES[group.kind]
            if group.kind == "pine":  # every one its own
                which, pines = pines, pines + 1
            key = f"{group.kind}_{which + 1}"
            if key not in shapes:
                old = bpy.data.meshes.get(key)
                if old:
                    old.name = key + "_old"
                shapes[key] = makers[group.kind](key, random.Random(which * 71 + len(group.kind)))
            o = bpy.data.objects.new(f"{key}_{count:03d}", shapes[key])
            # Trees keep to the wind; stones lie any way up they like.
            spin = (turn - math.pi) * 0.13 if group.kind == "pine" else turn
            tip = 0.0 if group.kind in ("crag", "pine", "bush", "driftwood", "stick", "slab") else (turn % 0.5) - 0.25
            if group.kind == "boulder" and (which + 1) % 8 == 4:
                # A split stone whose top hardly shows is a thin pale tip in the sand, like a piece of glass.
                # 0.3 of its size is under the ground (`scatter`).
                top = (max(v.co.z for v in shapes[key].vertices) - 0.3) * size
                z += max(0.0, min(0.55 * size, 0.30) - top)
            o.matrix_world = Matrix.LocRotScale(Vector((x, y, z)), Matrix.Rotation(spin, 3, "Z") @ Matrix.Rotation(tip, 3, "X"), Vector((size,) * 3))
            if group.kind == "boulder" and which == 27 and size > 1.0:  # the one that lies in the middle of the beach
                o.name, o.data = f"boulder_great_{count:03d}", great_boulder()
                o.matrix_world = Matrix.LocRotScale(Vector((x, y, z + 0.3 * size)), Matrix.Rotation(turn, 3, "Z"), Vector((1, 1, 1)))
                col.objects.link(o)  # solid as it is: a hull would close the notches between its blocks
                count += 1
                continue
            for k, v in SOLID[group.kind].items():
                o[k] = v
            if group.kind == "pine":
                # The height stays: lower than 2.5 m the game puts an upright post there (collision.rs), and a
                # trunk that leans would be air. Mara is such a post.
                o["trunk_radius"] = shapes[key]["stout"] * size
            col.objects.link(o)
            count += 1
    return count


def lay_roots(*grounds):
    """The roots of a pine are made for level ground. On a slope they stood out over it, so bend them down to
    the ground as it is drawn, and let the foot of a trunk sink where there was air under it. After `plant`."""
    count = 0
    for o in bpy.data.objects:
        if o.type != "MESH" or not re.fullmatch(r"pine_\d+_\d+", o.name):
            continue
        if o.data.users > 1:
            o.data = o.data.copy()
        put, back = o.matrix_world.copy(), o.matrix_world.inverted()
        size, foot = put.to_scale().z, put.translation

        def below(p):
            hits = [spot.z for hit, spot, *_ in (g.ray_cast((p.x, p.y, 200), (0, 0, -1)) for g in grounds) if hit]
            return max(hits) - foot.z if hits else None

        bark = [i for i, m in enumerate(o.data.materials) if m and "ark" in m.name]
        mine = {v for f in o.data.polygons if f.material_index in bark for v in f.vertices}
        for i in mine:
            v = o.data.vertices[i]
            if v.co.z > 0.7:
                continue
            p = put @ v.co
            here = below(p)
            if here is None:
                continue
            # Level ground would lie 0.1 of its size above the foot: `plant` sets it that deep.
            drop = min(0.0, here - 0.1 * size)
            low = 1 - min(max((v.co.z - 0.25) / 0.45, 0.0), 1.0)
            p.z += drop * low * low * (3 - 2 * low)
            v.co = back @ p
        o.data.update()
        count += 1
    return count
