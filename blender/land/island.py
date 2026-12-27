"""The small island round the cove: pine wood, stream and pool, meadow, lagoon,
dunes, a bay on the far side, a hill with heath, and a rocky cape. The plan is
docs/island/varied_plan.html. Only the bare ground so far. Its size is one number,
and a place can be left out: hill, stream, lagoon, dunes, cape.

    ISLAND=450 LEAVE_OUT=dunes,cape python3 blender/look_land.py blender/land/island.py map.png
    ISLAND=450 python3 blender/bake_tiles.py blender/land/island.py assets/areas/island/tiles
    python3 blender/set_in.py twinmoon_cove island island_cove "The Island"

A recipe for `bake_tiles.py`: it may only use where a point is. y runs towards
the sea (west), x north. The arch off the cape is no ground and comes later."""

import os

import numpy as np
from land import curve, smooth

ACROSS = float(os.environ.get("ISLAND", 450))  # metres, 300 to 600
WITHOUT = set(filter(None, os.environ.get("LEAVE_OUT", "").split(",")))
assert WITHOUT <= {"hill", "stream", "lagoon", "dunes", "cape"}, WITHOUT
SIZE = 1024
STEP = 0.5
BY_PLACE = True  # `shape` looks at no neighbours, so `bake_tiles.py` may cut the land up as it likes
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
# Where it springs, runs to the lip, falls into the pool, and goes on to the lagoon.
STREAM = [(-44, -156), (-28, -152), (-11, -149), (-2, -147.5), (-0.6, -147), (13, -144), (24, -138), (44, -128), (72, -134), (98, -130), (124, -142)]
POOL = (12, -144)
LAGOON = [(128, -112), (150, -98), (176, -108), (200, -112), (206, -136), (186, -150), (192, -176), (170, -196), (150, -182),
          (140, -160), (112, -152), (108, -132)]
ISLET = (160, -136)
BAY = (-15, -214)
# Where one should be able to go on foot: `look_land.py` tries it.
PLACES = {"cove": (0, -12), "wood": (-70, -72), "meadow": (62, -92), "pool": (20, -132), "falls": (-9, -140), "hill": HILL, "bay": (-15, -204),
          "lagoon": (104, -122), "dunes": (214, -150), "cape": (-138, 5), "tide pools": (-183, -20)}
OUTLET = [(166, -164), (184, -177), (200, -186), (213, -204), (230, -218), (254, -238)]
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


def rounded(points, times=2):
    """A closed outline with its corners cut, again and again."""
    p = np.array(points, float)
    for _ in range(times):
        q = np.roll(p, -1, 0)
        p = np.stack([p * 0.75 + q * 0.25, p * 0.25 + q * 0.75], 1).reshape(-1, 2)
    return [tuple(v) for v in p]


def inland(land, outline, d, near=7, far=16):
    """Metres from the shore, as `d`, but without the crease where two shores are
    equally far: every bit of shore counts, the near ones by far the most."""
    p = curve(list(outline) + [outline[0]], 10)
    a, b = p[:-1], p[1:]
    total = np.zeros_like(d)
    for (x, y), size in zip((a + b) / 2, np.hypot(*(b - a).T)):
        total += size / np.maximum(np.hypot(land.x - x, land.y - y), 1.0) ** 5
    # Just so many metres where the shore is straight.
    soft = (total * 0.75) ** -0.25
    t = smooth(near, far, d)
    return np.where(d > near, d * (1 - t) + soft * t, d)


def there(name):
    return 0.0 if name in WITHOUT else 1.0


def hill(X, Y):
    """The round of it, 1 at its top."""
    x, y = far_off(HILL)
    return np.exp(-(np.hypot((X - x) / 1.25, Y - y) / (80 * S) * 1.35) ** 2)


LEDGE_UP = 9 * S**0.5 * there("hill")
HILL_UP = (HILL_TOP - 9 * S**0.5 - 7) * there("hill")
POOL_BED = 2.7


def course():
    """The stream's bed, [(x, y, height), ...]: it only ever goes down."""
    lip = 5.4 + LEDGE_UP
    spring = max(lip + 2.2, lip + 0.6 + HILL_UP * hill(*far_off(STREAM[0])) * 0.9)
    points = list(STREAM)
    high = [spring, lip + (spring - lip) * 0.45, lip + 0.5, lip, POOL_BED, POOL_BED - 0.1, 2.4, 1.8, 1.2, 0.6, -0.1]
    if "lagoon" in WITHOUT:
        points += [(152, -152), *OUTLET]
        high += [-0.15, -0.2, -0.3, -0.4, -0.6]
    p = curve(line(points), 14)
    return np.column_stack([p, np.interp(np.arange(len(p)), np.arange(len(points)) * 14, high)])


FULL = 0.25  # how high the water stands over the stream's bed
POOL_DEEP = lambda far: np.interp(far, [0, 0.55, 0.9, 1.0, 1.25, 2.0], [-1.1, -0.75, 0.0, FULL, 0.9, 4.5])


def fall():
    """Where the stream goes over the edge, which way, and the middle of the pool below:
    placed from the edge, or at another size the water would miss it."""
    a, b = (np.array(far_off(STREAM[k])) for k in (3, 4))
    way = (b - a) / np.hypot(*(b - a))
    return a, way, a + way * 5.2


def pool_edge(angle):
    """Metres from the pool's middle to its shore, that way."""
    return 6.3 * (1 + 0.10 * np.sin(2 * angle + 0.7) + 0.06 * np.sin(3 * angle + 2.0) + 0.035 * np.sin(5 * angle))


def waters():
    """The stream's surface for the game, in its own axes: x north, z east. Along the
    middle: x, height, z. Where it falls it leaves the rock and drops as water does."""
    if "stream" in WITHOUT:
        return []
    c = course()
    gone = np.concatenate([[0], np.cumsum(np.hypot(*np.diff(c[:, :2], axis=0).T))])
    s = np.arange(0, gone[-1], 0.25)
    x, y, z = (np.interp(s, gone, c[:, k]) for k in range(3))
    z = z + FULL
    steep = np.flatnonzero(-np.diff(z) / 0.25 > 2.5)
    points = [(a, h, -b) for a, b, h in zip(x, y, z)]
    if len(steep):
        a, b = steep[0], steep[-1] + 1
        way = np.array([x[b] - x[a], y[b] - y[a]])
        way /= np.hypot(*way)
        level = POOL_BED + FULL
        t = np.linspace(0, np.sqrt((z[a] - level) / 4.9), 25)
        drop = [(x[a] + way[0] * 1.35 * v, z[a] - 4.9 * v * v, -(y[a] + way[1] * 1.35 * v)) for v in t]
        ahead = [p for p in points[b:] if (p[0] - drop[-1][0]) * way[0] - (p[2] - drop[-1][2]) * way[1] > 0.1]
        points = points[:a] + drop + ahead
    a = np.linspace(0, 2 * np.pi, 48, endpoint=False)
    px, py = fall()[2]
    edge = [(px + e * np.cos(v), -(py + e * np.sin(v))) for v, e in zip(a, pool_edge(a))]
    three = lambda ps: [[round(float(v), 3) for v in p] for p in ps]
    return [{"line": three(points), "pool": {"middle": three([(px, POOL_BED + FULL, -py)])[0], "edge": three(edge)}}]


def run(land):
    """Lay the stream's bed. Again after the rain, which would leave puddles and sills in it."""
    if "stream" in WITHOUT:
        return
    c = course()
    by, _, rest = land.along(np.column_stack([c, np.linspace(0, 1, len(c))]))
    bed, gone = rest[..., 0], rest[..., 1]
    # The valley's sides come and go; at the water itself they keep to the bed.
    wild = smooth(2.0, 5.0, by)
    side = np.maximum(by + wild * (land.noise(11, 3, 73) * 4.5 + 0.8), by * 0.35)
    land.z = np.minimum(land.z, np.where(by < 14, bed + np.interp(side, [0, 1.0, 2.2, 6, 14], [0, 0.1, 0.8, 2.0, 7.5]) + 30 * smooth(9, 14, by), np.inf))
    # Filled up too where the ground is too low; not in the lagoon.
    full = smooth(3.0, 1.6, by) * smooth(0.9, 0.84, gone)
    land.z = land.z * (1 - full) + full * (bed + np.interp(by, [0, 1.0, 3], [0, 0.1, 0.9]))
    # The pool under the fall. After the bed, or that would run through it as a sill.
    edge, way, (x, y) = fall()
    far = np.hypot(land.x - x, land.y - y) / pool_edge(np.arctan2(land.y - y, land.x - x))
    # Only what lies before the edge, or it would eat the cliff the water comes over.
    aside = np.abs((land.x - edge[0]) * -way[1] + (land.y - edge[1]) * way[0])
    before = (land.x - edge[0]) * way[0] + (land.y - edge[1]) * way[1] + land.noise(5, 3, 74) * 1.6 * smooth(1.2, 3.0, aside)
    land.z = np.where((far < 2) & (before > 0.3), np.minimum(land.z, POOL_BED + POOL_DEEP(far) + 30 * smooth(1.7, 2.0, far)), land.z)
    # Pebbles and bare rock, where nothing takes root.
    if land.stone is not None:
        land.stone = np.maximum(land.stone, np.maximum(smooth(1.75, 1.25, by + land.noise(3, 3, 78) * 0.9) * smooth(0.9, 0.84, gone), smooth(1.35, 1.1, far)))


def after(land):
    """Called by `bake_tiles.py` when the rain has been."""
    run(land)


def shape(land):
    land.water = WATER
    X, Y, wide = land.x, land.y, S**0.5
    own = cove(land)
    stone = np.zeros_like(X)
    sandy = np.full_like(X, 1.7)

    # The beach: broad in the bay, elsewhere now narrow, now broad.
    d = inland(land, line(COAST), land.inside(line(COAST), wobble=2.5, size=16))
    x, y = far_off(BAY)
    calm = np.exp(-(np.hypot(X - x, Y - y) / (48 * wide)) ** 2)
    narrow = (1 + 1.7 * smooth(-0.15, 0.35, land.noise(75 * wide, 2, 12))) * (1 - calm) + 0.75 * calm
    land.shore(np.where(d > 0, d * narrow, d), [(-400, -16), (-80, -10), (-16, -3.6), (-5, -1.2), (0, 0), (4, 0.95), (9, 1.45), (15, 2.1), (28, 3.4), (70, 5.5), (400, 8)])
    land.add(smooth(14, 40, d) * land.noise(30, 4, 1) * 1.6)

    # The hill stands on a ledge, so the stream has something to fall from: a cliff
    # there only, elsewhere one walks up. All round, it looked like a cake.
    x, y = far_off(HILL)
    px, py = far_off(POOL)
    ledge = land.inside(line(LEDGE), wobble=2, size=12) + land.noise(5, 2, 8) * 0.6
    facing = ((X - x) * (px - x) + (Y - y) * (py - y)) / (np.hypot(X - x, Y - y) * np.hypot(px - x, py - y) + 1)
    sheer = smooth(0.80, 0.95, facing + land.noise(28, 3, 9) * 0.06) * there("stream")
    land.add(smooth(0, 14 * wide, d) * LEDGE_UP * smooth(-1.0, 2.6 + (1 - sheer) * 42 * wide, ledge))
    round_ = hill(X, Y) * smooth(8, 45 * wide, d)
    land.add(HILL_UP * round_ * (1 + 0.12 * land.noise(26, 4, 3)))
    # Thin soil up there: the rock looks through, and stands up in places.
    tor = smooth(0.22, 0.42, land.noise(17, 3, 77)) * smooth(0.45, 0.8, round_) * there("hill")
    land.add(tor * 1.1)
    stone = np.maximum(stone, tor)

    # The cape: cliffs to the sea, a slope to the land.
    cape = land.inside(line(CAPE), wobble=1.6, size=8)
    east = lambda v: far_off((v, 0))[0]
    lip = 3.4 + 24 * wide * smooth(15, -25 * wide, Y) * smooth(east(-165), east(-125), X)
    if there("cape"):
        # A low bench here and there, then the cliff, higher towards the open sea; uneven on top.
        bench = cape + 9 * wide * smooth(-0.15, 0.3, land.noise(38, 2, 13))
        land.bluff(bench, 3.4 + land.noise(13, 3, 14) * 0.9, lip=lip * 0.8, ledges=2)
        high = 7.2 + 5.0 * smooth(east(-85), east(-160), X) + land.noise(32, 3, 4) * 1.9 + land.noise(9, 2, 15) * 0.4
        land.bluff(cape, high, lip=lip, ledges=3)
        # Flat rock at its foot, full of pools at low tide.
        foot = smooth(-60 - 12 * S, -60 - 50 * S, X + land.noise(16, 2, 66) * 10) * smooth(-60 - 8 * S, -60 + 38 * S, Y + land.noise(16, 2, 67) * 10)
        foot = foot * smooth(-26, -16, d) * (cape < -1.5)
        land.z = land.z * (1 - foot) + foot * (0.22 + land.noise(5, 3, 71) * 1.5)
        stone = np.maximum(stone, foot * smooth(-1.5, -4, cape))

    # The lagoon, the low wet ground round it, and its way out to the sea.
    in_it = np.full_like(X, -1e3)
    if there("lagoon"):
        x, y = far_off(ISLET)
        shore = rounded(line(LAGOON))
        in_it = inland(land, shore, land.inside(shore, wobble=5.5, size=24) + land.noise(7, 3, 70) * 1.3, 3, 9)
        in_it = np.minimum(in_it, np.hypot(X - x, Y - y) - 7 * wide + land.noise(6, 2, 68) * 2)
        low = smooth(-46, -8, in_it) * 0.72 * (in_it < 0)
        land.z = land.z * (1 - low) + low * np.minimum(land.z, 0.55)
        bed = np.interp(in_it, [-14, -7, -3, 0, 6, 13, 28], [9, 1.3, 0.4, 0.04, -0.28, -0.7, -1.4]) + 60 * (in_it < -14)
        land.z = np.minimum(land.z, bed)
    # Dunes on the bar towards the open sea; on the land side green down to the water, for reeds.
    outer = smooth(60 + 20 * S, 60 + 70 * S, X) * smooth(52, 30, d)
    landward = smooth(14 * S, -14 * S, X - far_off(ISLET)[0] + (Y - far_off(ISLET)[1]) * 0.5)
    outer = outer * (1 - landward * smooth(-40, -22, in_it))
    marsh = smooth(-34, -20, in_it) * (1 - outer) * smooth(10, 22, d)
    sandy = sandy * (1 - marsh) + -0.4 * marsh
    dune = outer * smooth(7, 16, d) * smooth(-2, -16, in_it) * there("dunes")
    land.add(dune * (1.2 + 3.4 * np.clip(0.55 + land.noise(20, 3, 51, ridged=True), 0, 1.5)))
    sandy = sandy + dune * (4.2 + 2.2 * land.noise(9, 2, 52))
    if there("lagoon"):
        # After the dunes, or they would fill it.
        # It winds, and opens to the lagoon and to the sea; its banks are low.
        ways = line(OUTLET)
        out, _, gone = land.along(curve([(*p, k) for p, k in zip(ways, np.linspace(-1, 1, len(ways)))], 10))
        out = out + land.noise(15, 2, 69) * 2.4 + land.noise(4, 2, 72) * 0.7
        land.z = np.where(d < 60, np.minimum(land.z, -0.45 + np.clip(out - 2.0 - 4.5 * gone[..., 0] ** 2, 0, None) ** 1.25 * 0.26), land.z)

    if there("stream"):
        land.stone = np.zeros_like(X)
        run(land)
        stone = np.maximum(stone, land.stone)

    # One land runs into the other round the cove.
    away = np.hypot(np.maximum(np.abs(X) - HALF, 0), np.maximum(np.abs(Y) - HALF, 0))
    t = 1 - smooth(0, 34, away * (1 + 0.5 * land.noise(45, 3, 41)))
    land.z = land.z * (1 - t) + own * t
    land.stone, land.sand_top = stone * (1 - t), sandy * (1 - t) + 1.7 * t
