"""The small island round the cove: pine wood, stream and pool, meadow, lagoon,
dunes, a bay on the far side, a hill with heath, and a rocky cape. The plan is
docs/island/varied_plan.html. Only the bare ground so far; its size is one number.

    ISLAND=450 python3 blender/bake_tiles.py blender/land/island.py assets/areas/island/tiles
    python3 blender/set_in.py twinmoon_cove island island_cove "The Island"

A recipe for `bake_tiles.py`: it may only use where a point is. y runs towards
the sea (west), x north. The arch off the cape is no ground and comes later."""

import os

import numpy as np
from land import curve, smooth

ACROSS = float(os.environ.get("ISLAND", 450))  # metres, 300 to 600
SIZE = 1024
STEP = 0.5
SEED = 21
WATER = 0.0
START = (-1.0, -1.0)

# Everything beyond the cove's square is stretched by S; the cove never is.
S = (ACROSS - 142) / 304
HILL_TOP = 10 + 32 * S**0.85
HALF = 60.0


def far_off(p):
    x, y = p[:2]
    x = x if abs(x) <= HALF else np.copysign(HALF + (abs(x) - HALF) * S, x)
    return x, -HALF + (y + HALF) * S if y < -HALF else y


def line(points):
    return [far_off(p) for p in points]


COAST = [(-60, 36), (-95, 40), (-130, 52), (-165, 47), (-188, 24), (-172, -5), (-180, -40), (-192, -90), (-182, -140), (-160, -190),
         (-120, -235), (-75, -262), (-45, -250), (-20, -220), (15, -208), (50, -222), (70, -250), (95, -268), (140, -252), (190, -215),
         (225, -165), (232, -115), (205, -75), (160, -57), (110, -53), (60, -50), (33, -26), (27, 0), (13, 7), (6, 4.6), (-3, 4.2),
         (-13, 8), (-24, 19), (-40, 29)]
CAPE = [(-70, 30), (-100, 34), (-132, 45), (-163, 40), (-180, 23), (-164, -6), (-168, -42), (-140, -55), (-95, -40), (-65, -10)]
LEDGE = [(-150, -175), (-110, -228), (-60, -225), (-12, -190), (4, -160), (-4, -128), (-40, -108), (-95, -98), (-140, -120)]
HILL = (-82, -165)
STREAM = [(-62, -158), (-38, -150), (-16, -151), (3, -148), (16, -143), (40, -128), (72, -134), (98, -130), (124, -142)]
POOL = (12, -144)
LAGOON = [(128, -112), (150, -98), (176, -108), (200, -112), (206, -136), (186, -150), (192, -176), (170, -196), (150, -182),
          (140, -160), (112, -152), (108, -132)]
ISLET = (160, -136)
OUTLET = [(186, -176), (204, -190), (216, -206), (232, -222)]
# The cove's own coast and rocks, as in far_shore.py.
OWN_COAST = [(-420, 90), (-160, 62), (-70, 38), (-40, 29), (-24, 19), (-13, 8), (-3, 4.2), (6, 4.6), (13, 7), (20, 7), (27, 0),
             (31, -12), (33, -26), (40, -40), (60, -50), (110, -52), (220, -30), (420, 10)]
OWN_HEAD = [(10.4, -4.2), (17, -0.5), (23.5, -3), (27, -12), (28, -24), (31, -38), (22, -50), (10, -42), (7, -28), (9, -19), (9.4, -10)]
OWN_WEST = [(-160, 48), (-62, 27), (-34, 19), (-21, 9), (-17, -3), (-21, -18), (-36, -34), (-80, -46), (-160, -40)]


def cove(land):
    """What the cove looks like where the island meets it; `set_in.py` then puts the real one there."""
    d = land.inland(OWN_COAST, wobble=1.3, size=11)
    land.shore(d, [(-400, -16), (-80, -10), (-16, -3.6), (-5, -1.2), (0, 0), (4, 0.95), (9, 1.45), (15, 2.1), (28, 3.6), (70, 7.5), (420, 12)])
    land.add(smooth(16, 45, d) * (land.noise(24, 4, 1) * 2.2 + 0.8))
    land.bluff(land.inside(OWN_HEAD, wobble=0.8, size=6), 6.5 + land.noise(15, 3, 3) * 0.35, lip=3.2, ledges=2)
    land.bluff(land.inside(OWN_WEST), 8.5 + land.noise(18, 3, 4) * 0.6, lip=3.6, ledges=3)
    return land.z.copy()


def shape(land):
    land.water = WATER
    X, Y, wide = land.x, land.y, S**0.5
    own = cove(land)

    d = land.inside(line(COAST), wobble=2.5, size=16)
    land.shore(d, [(-400, -16), (-80, -10), (-16, -3.6), (-5, -1.2), (0, 0), (4, 0.95), (9, 1.45), (15, 2.1), (28, 3.4), (70, 5.5), (400, 8)])
    land.add(smooth(14, 40, d) * land.noise(30, 4, 1) * 1.6)

    # The hill stands on a ledge, so the stream has something to fall from.
    x, y = far_off(HILL)
    up = 9 * wide
    ledge = land.inside(line(LEDGE), wobble=2, size=12) + land.noise(5, 2, 8) * 0.6
    land.add(smooth(0, 14 * wide, d) * up * smooth(-1.0, 2.6, ledge))
    off = np.hypot((X - x) / 1.25, Y - y) / (80 * S) * 1.35
    land.add((HILL_TOP - up - 7) * np.exp(-off**2) * smooth(8, 45 * wide, d) * (1 + 0.12 * land.noise(26, 4, 3)))

    cape = land.inside(line(CAPE), wobble=1.6, size=8)
    land.bluff(cape, 9 + land.noise(16, 3, 4) * 1.1, lip=3.4, ledges=3)
    # Flat rock at its foot, full of pools at low tide.
    foot = smooth(-60 - 12 * S, -60 - 50 * S, X + land.noise(16, 2, 66) * 10) * smooth(-60 - 8 * S, -60 + 38 * S, Y + land.noise(16, 2, 67) * 10)
    foot = foot * smooth(-26, -16, d) * (cape < -1.5)
    land.z = land.z * (1 - foot) + foot * (0.22 + land.noise(5, 3, 71) * 1.5)

    # The lagoon, the low wet ground round it, and its way out to the sea.
    x, y = far_off(ISLET)
    in_it = land.inside(line(LAGOON), wobble=4.5, size=13)
    in_it = np.minimum(in_it, np.hypot(X - x, Y - y) - 7 * wide + land.noise(6, 2, 68) * 2)
    low = smooth(-46, -8, in_it) * 0.72 * (in_it < 0)
    land.z = land.z * (1 - low) + low * np.minimum(land.z, 0.55)
    bed = np.interp(in_it, [-14, -3, 0, 4, 20], [9, 0.7, 0.05, -0.5, -1.3]) + 60 * (in_it < -14)
    land.z = np.minimum(land.z, bed)
    dune = smooth(60 + 20 * S, 60 + 70 * S, X) * smooth(7, 16, d) * smooth(48, 28, d) * smooth(-2, -16, in_it)
    land.add(dune * (1.2 + 3.4 * np.clip(0.55 + land.noise(20, 3, 51, ridged=True), 0, 1.5)))
    out, _, _ = land.along(curve([(*p, 0.0) for p in line(OUTLET)], 10))
    land.z = np.where(d < 60, np.minimum(land.z, -0.5 + np.clip(out + land.noise(6, 2, 69) * 1.2 - 2.2, 0, None) * 0.75), land.z)

    # The bed of the stream, and the pool under the fall. Dry until there is water that runs.
    by, _, _ = land.along(curve([(*p, 0.0) for p in line(STREAM)], 14))
    land.z = land.z - 1.3 * smooth(4.5, 1.2, by) * (in_it < 2)
    x, y = far_off(POOL)
    pool = np.hypot(X - x, Y - y) + land.noise(5, 2, 15) * 1.2
    land.z = np.where(pool < 11, np.minimum(land.z, np.interp(pool, [0, 6, 8.5, 11], [2.6, 3.2, 4.4, 6.5])), land.z)

    # One land runs into the other round the cove.
    away = np.hypot(np.maximum(np.abs(X) - HALF, 0), np.maximum(np.abs(Y) - HALF, 0))
    t = 1 - smooth(0, 34, away * (1 + 0.5 * land.noise(45, 3, 41)))
    land.z = land.z * (1 - t) + own * t
