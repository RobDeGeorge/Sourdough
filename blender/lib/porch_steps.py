"""Steps up to the lighthouse porch, where the path meets its side: three big
stones off the beach, laid by one person with a bar, worn hollow in the middle.
Photographs: reference/paving/02.jpg.

Called by station.py (`st`). In the porch's own metres: `out` from the old
tower's middle, `aside` towards whoever comes up the path.
"""

import math
import random

import bpy
from mathutils import Matrix, Vector, noise

EDGE = 2.29        # where the porch ends
# out, aside, half its width, half its depth, top, how it lies: turn, tip
STONES = [
    (4.02, 2.50, 0.60, 0.27, 6.335, 0.05, 0.018),
    (4.12, 2.80, 0.68, 0.30, 6.115, -0.07, -0.022),
    (4.05, 3.14, 0.62, 0.33, 5.890, 0.11, 0.030),
]
UNDER = 0.42       # how far a stone goes on down, into the ground
CHOCKS = [(3.40, 2.50, 0.15, 6.20), (4.80, 2.58, 0.19, 5.99), (3.44, 3.00, 0.13, 5.99), (4.83, 2.98, 0.13, 5.80), (4.66, 3.42, 0.11, 5.71), (3.42, 3.36, 0.09, 5.93)]
BARREL = (3.31, 1.50)   # it stood where people step up


def stone(s, r, at, wide, deep, top, turn, tip, sides=22, dome=0.0):
    """One stone: a lumpy outline, a top worn down where feet go, broken edges.
    With `dome` it is a cobble: round on top by that much, and spreading below."""
    seed = Vector((r.uniform(0, 90), r.uniform(0, 90), r.uniform(0, 90)))
    lie = Matrix.Translation((*at, top)) @ Matrix.Rotation(turn, 4, "Z") @ Matrix.Rotation(tip, 4, "Y")
    square = r.uniform(3.2, 4.6)

    def outline(k, grow):
        a = k * math.tau / sides
        c, n = math.cos(a), math.sin(a)
        far = (abs(c) ** square + abs(n) ** square) ** (-1 / square)
        far *= 1 + 0.10 * noise.noise(seed + Vector((c, n, 0)) * 1.4) + 0.05 * noise.noise(seed + Vector((c, n, 3)) * 4.5)
        return Vector((c * far * wide * grow, n * far * deep * grow, 0))

    def height(p):
        worn = math.exp(-((p.x / wide) ** 2 * 3.0 + (p.y / deep) ** 2 * 1.2))
        if dome:
            return -dome * ((p.x / wide) ** 2 + (p.y / deep) ** 2) + 0.012 * noise.noise(seed + p * 7.0)
        return 0.012 - 0.030 * worn + 0.010 * noise.noise(seed + p * 5.0)

    rings = []
    for grow, drop in ((0.30, 0), (0.62, 0), (0.86, 0), (0.955, -0.010), (1.0, -0.040), (1.015, -0.12), (0.97, -0.24), (0.88, -UNDER)):
        ring = []
        for k in range(sides):
            p = outline(k, grow + (0.9 * min(-drop, 0.2) if dome else 0))
            chip = 0.016 * noise.noise(seed + Vector((p.x, p.y, drop)) * 9) if grow > 0.9 else 0
            p.z = height(p) + drop + chip
            if drop < -0.03:
                p.xy *= 1 + 0.05 * noise.noise(seed + Vector((p.x * 3, p.y * 3, drop * 9)))
            ring.append(s.vert(lie @ p))
        rings.append(ring)
    middle = s.vert(lie @ Vector((0, 0, height(Vector()))))
    for k in range(sides):
        n = (k + 1) % sides
        s.face([middle, rings[0][k], rings[0][n]], "PBR_StoneSlates")
        for a, b in zip(rings, rings[1:]):
            s.face([a[k], b[k], b[n], a[n]], "PBR_StoneSlates")


def clear(st):
    """The stones of the path that lay under the boards, and the barrel in the way."""
    home = st.ENTRY.inverted()
    gone = 0
    for o in [o for o in bpy.data.objects if o.name.startswith("slab_")]:
        p = home @ o.matrix_world.translation
        if 1.7 < p.x < 4.75 and -2.4 < p.y < 3.55 and p.z < 6.55:
            bpy.data.objects.remove(o)
            gone += 1
    barrel = bpy.data.objects.get("Porch_Barrel")
    if barrel:
        box = [home @ barrel.matrix_world @ Vector(c) for c in barrel.bound_box]
        now = sum(box, Vector()) / 8
        shift = st.ENTRY.to_3x3() @ Vector((BARREL[0] - now.x, BARREL[1] - now.y, 0))
        barrel.matrix_world = Matrix.Translation(shift) @ barrel.matrix_world
    print(f"steps to the porch: {gone} buried stones of the path taken out, barrel {'moved' if barrel else 'not found'}")


def build(st):
    r = random.Random(61)
    clear(st)
    s = st.Shape()
    for out, aside, wide, deep, top, turn, tip in STONES:
        stone(s, r, (out, aside), wide, deep, top, turn, tip)
    # Smaller ones, wedged in at the ends to keep them from rocking.
    for out, aside, size, top in CHOCKS:
        stone(s, r, (out, aside), size * r.uniform(0.9, 1.25), size * r.uniform(0.7, 0.95), top, r.uniform(0, 3), r.uniform(-0.25, 0.25), 12, size * 0.55)
    s.done("Station_Porch_Steps", st.ENTRY, 38)
