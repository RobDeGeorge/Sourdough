"""The small island round the cove: pine wood, stream and pool, meadow, lagoon,
dunes, a bay on the far side, a hill with heath, and a rocky cape. The plan is
docs/island/varied_plan.html. Only the bare ground so far. Its size is one number,
and a place can be left out: hill, stream, lagoon, dunes, cape.

    ISLAND=450 LEAVE_OUT=dunes,cape python3 blender/look_land.py blender/land/island.py map.png
    ISLAND=450 python3 blender/bake_tiles.py blender/land/island.py assets/areas/island/tiles
    python3 blender/set_in.py twinmoon_cove island island_cove "The Island"

A recipe for `bake_tiles.py`: it may only use where a point is. y runs towards
the sea (west), x north. The arch off the cape is no ground and comes later."""

import importlib.util
import os
from functools import cache
from pathlib import Path

import numpy as np
from land import Land, curve, mix, smooth

ACROSS = float(os.environ.get("ISLAND", 450))  # metres, 300 to 600
WITHOUT = set(filter(None, os.environ.get("LEAVE_OUT", "").split(",")))
# The laboratory's pit belongs to the island since the 06:30 bus of 28 December. LAND_WITH= (nothing) leaves it out, for a game with the switch `lab` off.
WITH = set(filter(None, os.environ.get("LAND_WITH", "lab").split(",")))
assert WITH <= {"lab"}, WITH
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
# The owner's note 28: a large pond on the hill, and the stream comes out of it. Its middle, half its
# length and width, and how high the water stands; then the way from it to where the stream sprang before.
POND, POND_WIDE, POND_LEVEL = (-86, -166), (16, 9.5), 39.2
BROW = [(-74, -164.4), (-70.5, -163.6), (-60, -161), (-52, -158.5)]
LAGOON = [(128, -112), (150, -98), (176, -108), (200, -112), (206, -136), (186, -150), (192, -176), (170, -196), (150, -182),
          (140, -160), (112, -152), (108, -132)]
ISLET = (160, -136)
BAY = (-15, -214)
# Where one should be able to go on foot: `look_land.py` tries it.
PLACES = {"cove": (0, -12), "wood": (-70, -72), "meadow": (62, -92), "pool": (20, -132), "falls": (-9, -140), "hill": (-66, -152), "bay": (-15, -204),
          "lagoon": (104, -122), "dunes": (214, -150), "cape": (-138, 5), "tide pools": (-183, -20)}
# Open, level ground where things will be built: name, middle, metres from there to
# its edge. No tree, bush or rock grows on it. The game knows the names too (`tp green`).
OPEN = {"workshop": ((62, -104), 13), "green": ((102, -92), 17), "clearing": ((-78, -74), 17), "headland": ((-128, 4), 15),
        "strand": ((36, -196), 13), "eastfield": ((86, -190), 22), "hilltop": ((-66, -152), 5)}
# Kept free as well, but left as uneven as it is: what lies there is set down by `THINGS` in wood.rs.
# The other two keep a view open: from the headland to the sea, and from the hill's far shoulder
# over cove, yard, ford and lagoon, which its round top hides from the middle of it.
KEPT = {"fallenpine": ((-92, -36), 5.5), "seaview": ((-142, 27), 12), "outlook": ((-60, -149), 8), "pond": (POND, 20),
        "cave": ((-16, -194), 9), "cairn": ((-73.5, -155), 2),
        "ledge1": ((-113, -175), 4), "ledge2": ((-54, -172), 4), "ledge3": ((-107.5, -147), 4),
        "steps1": ((-147, -6.5), 6), "steps2": ((-155, -6.5), 6), "steps3": ((-163, -6.5), 6), "steps4": ((-171, -6.5), 5),
        "camp": ((126, -219.8), 7), "giants": ((-148, -158), 15), "pile": ((-147, -182), 10), "monolith": ((-120, -128), 7),
        "well": ((161.0, -135.5), 4.35)}
# Notes 58 and 80: a well on the islet in the lagoon, 8 m across with its flags. Level so far round it, above the highest tide (0.52).
WELL_WIDE, WELL_HIGH = 5.8, 0.95
# Note 60: the lane of the course from the clearing down the slope, docs/plans/course.py: from, to, and half as wide as
# is kept free. Many rounds without a name, for nobody is to `tp` to them.
COURSE, COURSE_WIDE = ((-64.0, -60.0), (-120.1, -70.2)), 3.3
# Notes 41 and plan 8: a way into the hill from the bay. The face of the rock, in metres as they are;
# one goes in towards the west. Before it a level landing, cut into the slope, so long.
CAVE, CAVE_FLOOR, CAVE_LANDING = (-16, -190), 4.3, 11.0
# Plan 6: rock steps down the headland, along this y; (x, height) of the gully's two ends and of the steps' foot.
STEPS_Y, STEPS = -6.5, [(-146, 12.2), (-155.2, 9.4), (-166.95, 1.74)]
# Plan 5: boardwalk over the dunes, along this x, from y to y.
BOARDS_X, BOARDS_Y = 150, (-60, -94)
# Note 46: a tent and a camp fire on the knoll over the eastern sea. The knoll is nearly level here; how high,
# how far it is level, where the fire burns, and the tent: its middle and half its size. blender/set_in.py has the fire too.
CAMP, CAMP_HIGH, CAMP_WIDE, CAMP_FIRE, CAMP_TENT = (126.0, -219.8), 7.4, 5.0, (126.2, -221.7), ((126.0, -216.9), (1.15, 1.4))
# Trodden ways from place to place. Where one meets the stream, one wades: `run` comes after.
WAYS = {
    "workshop": [(-1, -58), (-2.6, -62), (12, -74), (30, -88), (48, -98), (62, -104)],
    "lagoon": [(62, -104), (78, -105), (90, -110), (104, -120)],
    "bay": [(12, -74), (17, -92), (21, -112), (24, -130), (33, -139), (37, -152), (36, -174), (36, -196), (18, -201), (0, -205), (-12, -207)],
    "eastfield": [(37, -152), (50, -164), (68, -178), (86, -190)],
    "hill": [(-78, -74), (-104, -92), (-128, -118), (-130, -146), (-114, -150), (-100, -149.5), (-86, -151), (-75, -152), (-66, -152)],
    "cave": [(2, -205), (-6, -204.5), (-12, -202), (-16, -198), (-16, -191)],
    "cape": [(-2, -60), (-22, -66), (-50, -72), (-78, -74), (-100, -58), (-114, -30), (-128, 4)],
}
FORD = (29.4, -135.8, 2.3)  # where that way goes through the stream, and how high it lies there
WELL_TROD = ("workshop", "lagoon")  # the others are narrower, and grass comes back into them
PETERS_OUT = ("lagoon", "bay", "eastfield", "hill", "cape")  # these lead to a place, and end in its grass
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
    brow = BROW if there("hill") else []
    points = brow + STREAM
    high = [POND_LEVEL - FULL, POND_LEVEL - FULL, POND_LEVEL - FULL - 0.7, spring + (POND_LEVEL - spring) * 0.45][:len(brow)] + [spring, lip + (spring - lip) * 0.45, lip + 0.5, lip, POOL_BED, POOL_BED - 0.1, 2.4, 1.8, 1.2, 0.6, -0.1]
    if "lagoon" in WITHOUT:
        points += [(152, -152), *OUTLET]
        high += [-0.15, -0.2, -0.3, -0.4, -0.6]
    p = curve(line(points), 14)
    # The last column is 0 where the old stream sprang and 1 at its end: from there on it stays as it was.
    first, last = 14 * len(brow), len(p) - 1
    return np.column_stack([p, np.interp(np.arange(len(p)), np.arange(len(points)) * 14, high), (np.arange(len(p)) - first) / (last - first)])


FULL = 0.25  # how high the water stands over the line of the stream's course
# The bank: metres from the water's edge, and how high above the water.
BANK = [0, 0.4, 1.3, 5, 13], [0.03, 0.30, 0.55, 1.75, 7.25]


def channel(gone):
    """Half the stream's width and its depth, so far along it, 0 to 1: broad and
    shallow here, narrow and deep there."""
    m = gone * 180
    half = 1.05 + 0.38 * np.sin(m * 0.23 + 1.0) + 0.26 * np.sin(m * 0.61 + 0.4) + 0.14 * np.sin(m * 1.37)
    half = np.clip(half, 0.55, 1.9)
    return half, np.clip(0.40 - 0.17 * (half - 1.05) + 0.10 * np.sin(m * 0.41 + 2.0), 0.14, 0.55)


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


def pond_edge(angle):
    """Metres from the pond's middle to its shore, that way: bays and a blunt point or two."""
    oval = 1 / np.hypot(np.cos(angle) / (POND_WIDE[0] * S), np.sin(angle) / (POND_WIDE[1] * S))
    return oval * (1 + 0.09 * np.sin(2 * angle + 0.9) + 0.08 * np.sin(3 * angle + 2.6) + 0.045 * np.sin(5 * angle + 1.0) + 0.02 * np.sin(9 * angle))


def pond(land):
    """The basin on the hill. Where the top is too low for the water it gets a low bank, but not where the stream runs out."""
    x, y = far_off(POND)
    far = np.hypot(land.x - x, land.y - y) / pond_edge(np.arctan2(land.y - y, land.x - x))
    if far.min() > 2.7:
        return
    edge = pond_edge(np.arctan2(land.y - y, land.x - x))
    # Metres out from the shore. It wanders: as the outline alone draws it, it ran straight for eight metres (note 42).
    out = (far - 1) * edge + (land.noise(6.5, 2, 93) * 1.1 + land.noise(1.8, 2, 94) * 0.5) * smooth(0.55, 0.85, far)
    c = course()
    by = land.along(c[:57])[0]
    # First a wet rim, nearly flat, then the bank, higher here and lower there.
    rim = 1.2 + land.noise(6, 2, 95) * 1.3
    past = np.maximum(out - np.maximum(rim, 0.25), 0)
    rise = np.interp(out, [-3.2, -1.6, -0.6, 0, 1.5], [-0.62, -0.24, -0.07, 0, 0.12]) + np.interp(past, [0, 1.2, 3.0, 5.0], [0, 0.18, 0.75, 1.6])
    bank = POND_LEVEL + np.minimum(rise, 0.36) + land.noise(4, 2, 97) * 0.08 * smooth(0.5, 1.5, out) - 1.9 * smooth(1.25, 2.4, far)
    # Beyond the crest less and less of it, so that it runs out into the hillside however steep that is.
    add = np.maximum(bank - land.z, 0) * smooth(2.4, 1.15, far) * smooth(2.6, 5.5, by)
    land.z = np.where(out > 0, land.z + add, land.z)
    deep = np.interp(far, [0, 0.4, 0.65, 0.84, 1.0], [-1.9, -1.75, -1.1, -0.5, -0.3]) + land.noise(5, 3, 98) * 0.14 * smooth(0.95, 0.7, far)
    bed = POND_LEVEL + mix(deep, rise, smooth(-3.2, -1.6, out))
    land.z = np.minimum(land.z, bed + 30 * smooth(1.35, 1.6, far))
    if land.stone is not None:
        # Here a shelf of stone, there turf down to the water: one width all round looked like a kerb.
        shelf = smooth(1.07, 0.99, far + land.noise(7, 3, 99) * 0.17 + 0.03)
        land.stone = np.maximum(land.stone, np.maximum(shelf * smooth(2.2, 1.0, out), smooth(-0.8, -1.6, out)))
        # Between them wet earth and gravel, and the turf thins out over it.
        # and in places grows down to the water: gravel all round looked like a path.
        here = smooth(-0.30, 0.22, land.noise(9, 2, 103) + land.noise(2.3, 2, 104) * 0.35)
        thin = smooth(0.9, -0.5, out - np.maximum(rim, 0.3) * (0.35 + 0.65 * here) + land.noise(1.4, 3, 96) * 0.9)
        land.path_weight = np.maximum(land.path_weight, thin * (0.25 + 0.6 * here))


SHEET = np.linspace(-2.6, 2.6, 14)  # `REACH` and `MANY` in brook.rs


def waters(ground):
    """The stream's surface for the game, in its own axes: x north, z east. Along the
    middle: x, height, z; and how deep the baked `ground` lies under it, from side to side. Where it falls it leaves the rock and drops as water does."""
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
    spring = {}
    if there("hill"):
        ox, oy = far_off(POND)
        v = np.linspace(0, 2 * np.pi, 72, endpoint=False)
        spot = lambda out: (ox + out * pond_edge(v) * np.cos(v), oy + out * pond_edge(v) * np.sin(v))
        # How deep the baked ground lies under the water, in rings from the middle outwards; below zero it stands out.
        rings = [{"out": out, "deep": [round(float(d), 3) for d in np.clip(POND_LEVEL - ground(*spot(out)), -3, 3)]}
                 for out in (0.0, 0.2, 0.4, 0.55, 0.7, 0.8, 0.88, 0.95, 1.04, 1.2)]
        spring = {"spring": {"middle": three([(ox, POND_LEVEL, -oy)])[0], "edge": three([(x, -y) for x, y in zip(*spot(1.0))]), "rings": rings}}
    p = np.array(points)
    way = np.gradient(p[:, [0, 2]], axis=0)
    way /= np.maximum(np.hypot(*way.T), 1e-6)[:, None]
    # To the right of the way it goes: `flat.cross(Y)` in brook.rs.
    x, z = (p[:, [k]] + side * SHEET for k, side in ((0, -way[:, [1]]), (2, way[:, [0]])))
    deep = np.clip(p[:, [1]] - ground(x, -z), -1, 1)
    return [{"line": three(points), "deep": three(deep), "pool": {"middle": three([(px, POOL_BED + FULL, -py)])[0], "edge": three(edge)}, **spring}]


def run(land):
    """Lay the stream's bed. Again after the rain, which would leave puddles and sills in it."""
    if "stream" in WITHOUT:
        return
    c = course()
    by, _, rest = land.along(c)
    level, gone = rest[..., 0] + FULL, rest[..., 1]
    half, deep = channel(gone)
    # The valley's sides come and go; the bank keeps to the water, but is never straight.
    out = by - half + (land.noise(2.6, 3, 79) * 0.45 + land.noise(9, 2, 80) * 0.5) * smooth(0.2, 0.9, by)
    wild = smooth(1.2, 4.2, out)
    side = np.maximum(out + wild * (land.noise(11, 3, 73) * 4.5 + 0.8), out * 0.35)
    bank = np.interp(side, BANK[0], BANK[1])
    under = -deep * np.sqrt(np.clip(1 - (1 + np.minimum(out, 0) / half) ** 2, 0, 1)) * (1 + land.noise(1.8, 2, 81) * 0.35)
    ground = level + np.where(out < 0, under, bank)
    land.z = np.minimum(land.z, np.where(by < 14, ground + 30 * smooth(9, 14, by), np.inf))
    # Filled up too where the ground is too low; not in the lagoon.
    full = smooth(3.4, 2.4, by) * smooth(0.9, 0.84, gone)
    land.z = land.z * (1 - full) + full * ground
    if there("hill"):
        pond(land)
    # The pool under the fall. After the bed, or that would run through it as a sill.
    edge, way, (x, y) = fall()
    far = np.hypot(land.x - x, land.y - y) / pool_edge(np.arctan2(land.y - y, land.x - x))
    # Only what lies before the edge, or it would eat the cliff the water comes over.
    aside = np.abs((land.x - edge[0]) * -way[1] + (land.y - edge[1]) * way[0])
    before = (land.x - edge[0]) * way[0] + (land.y - edge[1]) * way[1] + land.noise(5, 3, 74) * 1.6 * smooth(1.2, 3.0, aside)
    land.z = np.where((far < 2) & (before > 0.3), np.minimum(land.z, POOL_BED + POOL_DEEP(far) + 30 * smooth(1.7, 2.0, far)), land.z)
    # Pebbles where the water runs; turf comes down to it.
    if land.stone is not None:
        wet = smooth(0.12, -0.12, out + land.noise(1.5, 2, 82) * 0.25) * smooth(0.9, 0.84, gone)
        land.stone = np.maximum(land.stone, np.maximum(wet, smooth(1.14, 1.02, far + land.noise(3, 2, 83) * 0.12)))


def before_rain(x, y):
    """How high the land is at these places, without what is built on it."""
    spot = Land(np.atleast_2d(np.asarray(x, float)), np.atleast_2d(np.asarray(y, float)), seed=SEED)
    shape(spot)
    return spot.z[0]


@cache
def floor(name):
    """The height of an open place: the middle one of what is there."""
    (x, y), wide = far_off(OPEN[name][0]), OPEN[name][1]
    a = np.arange(24) * 2.4
    r = wide * np.sqrt((np.arange(24) + 0.5) / 24)
    return max(round(float(np.median(before_rain(x + r * np.cos(a), y + r * np.sin(a)))), 1), 1.6)


@cache
def way(name):
    """A path as [(x, y, height), ...], a point every four metres or so. It follows
    the land, but takes no notice of small bumps."""
    p = curve(line(WAYS[name]), 8)
    gone = np.concatenate([[0], np.cumsum(np.hypot(*np.diff(p, axis=0).T))])
    at = np.linspace(0, gone[-1], max(int(gone[-1] / 4), 3))
    x, y = (np.interp(at, gone, p[:, k]) for k in (0, 1))
    high = before_rain(x, y)
    for who, ((ox, oy), wide) in OPEN.items():
        ox, oy = far_off((ox, oy))
        high = np.where(np.hypot(x - ox, y - oy) < wide + 2, floor(who), high)
    if name == "cave":
        high = np.minimum(high, CAVE_FLOOR)
    # Down to the ford by the valley the stream has made, not over its edge.
    off = np.hypot(x - FORD[0], y - FORD[1])
    high = np.minimum(high, FORD[2] + 0.24 * off + 0.20 * np.maximum(off - 8, 0))
    for _ in range(3):
        high[1:-1] = high[:-2] * 0.25 + high[1:-1] * 0.5 + high[2:] * 0.25
    return tuple(map(tuple, np.column_stack([x, y, high])))


def ways():
    """For the game: points a step and a half apart along the paths, in its axes; no tree stands on them."""
    out = []
    for name in WAYS:
        p = np.array(way(name))[:, :2]
        gone = np.concatenate([[0], np.cumsum(np.hypot(*np.diff(p, axis=0).T))])
        for s in np.arange(0, gone[-1], 1.5):
            out.append([round(float(np.interp(s, gone, p[:, 0])), 1), round(-float(np.interp(s, gone, p[:, 1])), 1)])
    return out + [[BOARDS_X, round(-float(y), 1)] for y in np.arange(BOARDS_Y[1], BOARDS_Y[0] + 0.1, 1.5)]


def near(land, x, y, much):
    """Whether any of this piece of land is that close to a place."""
    return land.x.min() - much < x < land.x.max() + much and land.y.min() - much < y < land.y.max() + much


def cave(land):
    """The landing before the cave, cut level into the slope, and the face of rock at its back.
    The hole itself is left out of the ground by the game: `hole`."""
    if not near(land, *CAVE, 40):
        return
    into, aside = land.y - CAVE[1], np.abs(land.x - CAVE[0])  # metres into the hill, and to the side
    ragged = land.noise(3.2, 3, 101) * 0.55 + land.noise(0.9, 2, 102) * 0.12
    # Wider in front, like the mouth of a small quarry.
    wide = 3.0 + 1.8 * smooth(0, -7, into) + land.noise(4.5, 2, 109) * 0.9 * smooth(-0.8, -3, into)
    beside = np.maximum(aside - wide + ragged * smooth(-0.3, 1.2, aside - wide), 0)
    back = np.maximum(into + ragged * smooth(2.0, 3.4, aside), 0)
    cut = CAVE_FLOOR + 1.9 * beside + 3.0 * back
    before = land.z.copy()
    land.z = np.minimum(land.z, cut + land.noise(2.5, 2, 103) * 0.05)
    # Where the slope falls away in front it is made up, and runs out into the grass.
    out = np.hypot(np.maximum(aside - wide, 0), np.maximum(-into - CAVE_LANDING + land.noise(5, 2, 110) * 1.2, 0)) + 50 * (into > 0)
    land.z = np.maximum(land.z, CAVE_FLOOR - 0.03 - 0.42 * out)
    if land.stone is not None:
        deep = before - land.z
        rock = smooth(0.15, 0.7, deep) * smooth(0.0, 0.5, np.maximum(beside, back))
        # The rock looks out of the grass above the mouth as well.
        rock = np.maximum(rock, smooth(4.6, 2.6, np.hypot(aside * 0.7, into - 1.5) + land.noise(3, 2, 104) * 1.6) * (into > -0.3))
        land.stone = np.maximum(land.stone, rock)
    # Trodden earth and gravel before the mouth; the grass comes back towards the slope.
    trod = smooth(wide + 0.2, wide - 1.6, aside + land.noise(1.8, 3, 111) * 0.8) * smooth(-CAVE_LANDING + 1, -CAVE_LANDING + 5, into + land.noise(3, 2, 112) * 1.5) * (into < 0.3)
    land.path_weight = np.maximum(land.path_weight, trod * 0.9)


def camp(land):
    """The knoll a little more level, bare earth under the tent and round the fire, thin turf between."""
    if not near(land, *CAMP, 20):
        return
    d = np.hypot(land.x - CAMP[0], land.y - CAMP[1])
    t = smooth(CAMP_WIDE, CAMP_WIDE + 5, d + land.noise(4, 2, 121) * 0.8)
    land.z = mix(CAMP_HIGH + land.noise(3, 2, 122) * 0.02, land.z, t)
    ragged = land.noise(1.6, 3, 123)
    fire = smooth(2.3, 1.0, np.hypot(land.x - CAMP_FIRE[0], land.y - CAMP_FIRE[1]) + ragged * 0.6)
    (x, y), (wide, long) = CAMP_TENT
    out = np.hypot(np.maximum(np.abs(land.x - x) - wide, 0), np.maximum(np.abs(land.y - y) - long, 0))
    tent = smooth(0.5, 0.0, out)
    # From the opening to the fire people go to and fro.
    way = smooth(0.95, 0.3, np.abs(land.x - x) + ragged * 0.3) * (land.y < y) * (land.y > CAMP_FIRE[1])
    land.path_weight = np.maximum(land.path_weight, np.maximum(np.maximum(fire, tent), way * 0.75))
    if land.stone is not None:
        land.stone = land.stone * t


def hole():
    """Where the ground has none: [least x, least z, most x, most z], in the game's axes and on the lines
    of its finest grid. The face rises three metres for each one in, so this mouth is three wide and three high."""
    x, y = CAVE
    return [x - 1.5, -(y + 1.0), x + 1.5, -y]


def back():
    """And where it has none behind the waterfall, for the passage to the same cave (note 67): the cliff is one
    square of the finest grid thick there. `BACK` and `CLIFF` in blender/cave.py fill it."""
    return [-2.5, 147.5, -1.0, 150.0]


SILL = [(2.4, -154.0, 3.45), (1.5, -152.9, 3.25), (0.8, -151.7, 3.2), (0.2, -150.7, 3.18), (-0.4, -149.8, 3.17), (-0.8, -148.9, 3.15), (-0.9, -148.3, 3.13),
        (-0.8, -147.5, 2.95), (-0.6, -146.7, 2.55)]


def sill(land):
    """A shelf of rock a step above the pool, along the foot of the cliff and in behind the water. It leans
    towards the pool and goes under at its end: level to the very edge it lay there like a paving slab."""
    if not near(land, -1, -150, 40):
        return
    dist, _, extra = land.along(curve(SILL, 12))
    # It runs out under the water over two squares of the grid, or its corners stand up as points.
    on = smooth(1.9, 0.65, dist + land.noise(1.6, 2, 113) * 0.38)
    land.z = np.maximum(land.z, mix(land.z, extra[..., 0] + land.noise(1.1, 2, 114) * 0.05 - 0.16 * smooth(0.45, 1.5, dist), on))
    if land.stone is not None:
        land.stone = np.maximum(land.stone, on)


def bar(land):
    """From the green side to the islet: sand just under the water, that falls almost dry at low tide."""
    way_ = [(141, -107, -0.12), (147, -114, -0.30), (150, -122, -0.36), (154, -129, -0.30), (158, -134, 0.05)]
    if not near(land, 150, -121, 40):
        return
    dist, _, extra = land.along(curve(way_, 12))
    on = smooth(3.6, 0.9, dist + land.noise(5, 3, 107) * 1.3)
    land.z = np.maximum(land.z, mix(land.z, extra[..., 0] + land.noise(3, 2, 108) * 0.05, on))
    land.sand_top = mix(land.sand_top, np.maximum(land.sand_top, 0.7), smooth(0.2, 0.7, on) * (land.z < 0.5))


def lab(land):
    """Note 68: the pit, the way down and the flanks for the laboratory on the headland, as `lab_ground.py` has them."""
    if "lab" not in WITH:
        return
    spec = importlib.util.spec_from_file_location("lab_ground", Path(__file__).with_name("lab_ground.py"))
    ground = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(ground)
    if not near(land, ground.MIDDLE[0], -ground.MIDDLE[1], 30):
        return
    before = land.z.copy()
    land.z = ground.shaped(land.x, -land.y, land.z)
    # Bare under the house and on the way down, or grass would stand on the floor; turf on the flanks.
    land.path_weight = np.where(ground.within(land.x, -land.y), 1.0, land.path_weight)
    if land.stone is not None:
        land.stone = np.where(np.abs(land.z - before) > 0.02, 0.0, land.stone)


def well(land):
    """The top of the islet made level for the well, and turf round it down to the sand."""
    (x, y), _ = KEPT["well"]
    if not near(land, x, y, 15):
        return
    d = np.hypot(land.x - x, land.y - y) + land.noise(4, 2, 109) * 0.5
    land.z = mix(np.maximum(land.z, mix(land.z, WELL_HIGH, smooth(9.6, 6.4, d))), WELL_HIGH + land.noise(3, 2, 110) * 0.02, smooth(WELL_WIDE + 0.8, WELL_WIDE - 0.2, d))


def steps(land):
    """A cleft in the cliff for the rock steps, and a gully that leads down to them. All of it is cut."""
    if not near(land, -158, STEPS_Y, 40):
        return
    x, high = np.array([p[0] for p in STEPS[::-1]]), np.array([p[1] for p in STEPS[::-1]])
    line_ = np.interp(land.x, x, high) - 1.1 * smooth(-155.0, -155.6, land.x) * smooth(-167.6, -166.4, land.x)
    trench = smooth(-154, -156.5, land.x)
    ragged = land.noise(2.8, 3, 105) * 0.5
    beside = np.maximum(np.abs(land.y - STEPS_Y) - (1.25 + 0.25 * trench) + np.minimum(ragged, 0.25) * smooth(0, 1.5, np.abs(land.y - STEPS_Y) - 1.6), 0)
    cut = line_ + beside * (0.62 + 1.1 * trench) + 60 * (land.x < -171) + 0.9 * np.maximum(land.x - STEPS[0][0], 0)
    before = land.z.copy()
    land.z = np.minimum(land.z, cut)
    if land.stone is not None:
        land.stone = np.maximum(land.stone, smooth(0.1, 0.6, before - land.z) * trench)


@cache
def boards():
    """The strip for the boardwalk: how high it lies along its way."""
    y = np.arange(BOARDS_Y[1] - 6, BOARDS_Y[0] + 6.1, 0.5)
    high = before_rain(np.full_like(y, BOARDS_X), y)
    k = np.exp(-((np.arange(-12, 13) * 0.5) / 2.4) ** 2)
    high = np.convolve(np.pad(high, 12, mode="edge"), k / k.sum(), "valid")
    for _ in range(400):  # no steeper than one in three: what is too steep slides
        d = np.diff(high)
        over = np.sign(d) * np.maximum(np.abs(d) - 0.155, 0) * 0.5
        if not over.any():
            break
        high[:-1] += over * 0.5
        high[1:] -= over * 0.5
    return y, high


def boardwalk(land):
    if not near(land, BOARDS_X, sum(BOARDS_Y) / 2, 30):
        return
    y, high = boards()
    aside = np.abs(land.x - BOARDS_X) + land.noise(3, 2, 106) * 0.2
    on = smooth(2.8, 0.95, aside) * smooth(BOARDS_Y[1] - 4, BOARDS_Y[1], land.y) * smooth(BOARDS_Y[0] + 4, BOARDS_Y[0], land.y)
    land.z = mix(land.z, np.interp(land.y, y, high), on)
    land.sand_top = mix(land.sand_top, np.maximum(land.sand_top, land.z + 1.5), smooth(0.3, 0.8, on))


# The giant boulders on the south-west slope (note 45), claude's: x, y, turn from north towards east, half long, half wide.
# Only what lies round their feet is done here; the stones themselves come with the game.
GIANTS = [(-139, -163, 200, 3.7, 3.0), (-146, -149, 60, 6.4, 4.9), (-145, -181, 205, 6.3, 4.2), (-119, -128, 30, 4.4, 3.7)]
SCREE = [([(-124, -168), (-133, -165)], 2.5), ([(-145, -160), (-150, -158), (-157, -157)], 4), ([(-151, -177), (-156, -175)], 3), ([(-124, -125), (-128, -122)], 1.8)]


def giants(land):
    """Bare broken ground round the feet of the great stones, more of it downhill, and tongues of scree."""
    if land.stone is None or not near(land, -140, -155, 45):
        return
    ragged = land.noise(3.2, 3, 101) * 1.7 + land.noise(1.1, 2, 102) * 0.8
    broken = np.zeros_like(land.z)
    for x, y, turn, long, wide in GIANTS:
        a = np.radians(turn)
        dx, dy = land.x - x, land.y - y
        # Towards east is towards less y.
        u, v = dx * np.cos(a) - dy * np.sin(a), dx * np.sin(a) + dy * np.cos(a)
        r = np.hypot(u / long, v / wide)
        out = (r - 1) * np.hypot(u, v) / np.maximum(r, 0.05)
        downhill = smooth(0.2, 0.9, -(dx * 0.93 - dy * 0.0) / np.maximum(np.hypot(dx, dy), 0.1))
        broken = np.maximum(broken, 0.6 * smooth(1.7 + 1.6 * downhill, 0.5, out + ragged))
    for points, half in SCREE:
        away = land.along(np.array(points, float))[0]
        broken = np.maximum(broken, 0.8 * smooth(half + 1.6, half - 0.4, away + ragged))
    # Not one smooth slab: gravel and earth, rock looking through here and there, and turf holding on between.
    lumps = land.noise(1.5, 3, 105) + land.noise(0.6, 2, 106) * 0.5
    land.path_weight = np.maximum(land.path_weight, broken * smooth(-0.42, 0.12, lumps) * 0.95)
    land.stone = np.maximum(land.stone, broken * smooth(0.12, 0.42, land.noise(2.4, 3, 107) + lumps * 0.4))


# Pools the tide leaves on the shelf (plan 6), claude-5 fills them: x, y, half long, half wide, depth, turn from north towards west.
TIDE_POOLS = [(-178, -10, 1.4, 0.9, 0.45, 90), (-181, -2, 0.95, 0.7, 0.30, 35), (-184, -15, 1.8, 1.2, 0.60, 0)]


def tide_edge(n, angle):
    """Metres from a pool's middle to its rim, that way."""
    _, _, long, wide, _, turn = TIDE_POOLS[n]
    a = angle - np.radians(turn)
    return (1 + 0.10 * np.sin(2 * a + n) + 0.09 * np.sin(3 * a + 1.7 * n) + 0.05 * np.sin(5 * a + 2.3 * n)) / np.hypot(np.cos(a) / long, np.sin(a) / wide)


@cache
def tide_level(n):
    """How high the water stands: as the rock round it, so that the rim needs little mending."""
    x, y = TIDE_POOLS[n][:2]
    a = np.linspace(0, 2 * np.pi, 16, endpoint=False)
    far = tide_edge(n, a) + 0.4
    return round(float(np.quantile(before_rain(x + far * np.cos(a), y + far * np.sin(a)), 0.4)), 2)


def tide_pools(land):
    for n, (x, y, long, wide, deep, _) in enumerate(TIDE_POOLS):
        if not there("cape") or not near(land, x, y, 6):
            continue
        dx, dy = land.x - x, land.y - y
        edge = tide_edge(n, np.arctan2(dy, dx))
        out = np.hypot(dx, dy) - edge
        level = tide_level(n)
        # A rim all round, nowhere lower than the water, and nothing raised farther off; then steep, a ledge at half its depth, and a flat bottom.
        rim = level + 0.07 + land.noise(1.1, 2, 110 + n) * 0.03
        land.z = np.where(out > -0.05, np.maximum(land.z, rim - 1.2 * smooth(0.7, 1.9, out) - 60 * smooth(1.6, 3.2, out)), land.z)
        r = np.hypot(dx, dy) / edge
        bed = level - deep * np.interp(r, [0, 0.52, 0.66, 0.84, 1.0, 1.05], [1, 0.95, 0.55, 0.48, 0.0, -0.1]) + 40 * smooth(1.0, 1.25, r)
        land.z = np.minimum(land.z, bed)
        if land.stone is not None:
            land.stone = np.maximum(land.stone, smooth(1.2, 0.6, out))


def ring_water(x, y, level, edge, ground, outs, many):
    """Still water for the game (`Still` in brook.rs), in its axes: its middle, its edge, and how deep the
    baked ground lies under it, in rings from the middle outwards; below zero it stands out."""
    v = np.linspace(0, 2 * np.pi, many, endpoint=False)
    spot = lambda out: (x + out * edge(v) * np.cos(v), y + out * edge(v) * np.sin(v))
    three = lambda p: [round(float(c), 3) for c in p]
    return {"middle": three((x, level, -y)), "edge": [three((a, -b)) for a, b in zip(*spot(1.0))],
            "rings": [{"out": o, "deep": three(np.clip(level - ground(*spot(o)), -3, 3))} for o in outs]}


def stills(ground):
    """Water that stands by itself, apart from the stream's."""
    return [ring_water(p[0], p[1], tide_level(n), lambda v: tide_edge(n, v), ground, (0.0, 0.3, 0.55, 0.7, 0.85, 0.95, 1.05, 1.15), 32) for n, p in enumerate(TIDE_POOLS)] if there("cape") else []


def places():
    """For the game: [{name, at, wide}], in its axes; ground with nothing on it."""
    lab = "lab" in WITH
    # The lab stands in the middle of the headland's open spot: that stays free without a name, and one arrives before its door.
    spots = [{"name": "headland", "at": [-142.0, 5.0], "wide": 3, "level": False}] if lab else []
    for n, (p, wide) in OPEN.items():
        x, y = far_off(p)
        spot = {"at": [round(float(x), 1), round(float(-y), 1)], "wide": wide}
        spots.append(spot | {"level": False} if lab and n == "headland" else {"name": n} | spot)
    return spots \
        + [{"name": n, "at": [float(x), float(-y)], "wide": wide, "level": False} for n, ((x, y), wide) in KEPT.items()] \
        + [{"at": [round(float(x), 1), round(float(-y), 1)], "wide": COURSE_WIDE, "level": False} for x, y in np.linspace(*COURSE, 24)]


def after(land):
    """Called by `bake_tiles.py` when the rain has been."""
    land.paths_fade_straight = True
    for name, (at, wide) in OPEN.items():
        x, y = far_off(at)
        d = land.along_xy(x, y)
        if d.min() < wide + 14:
            t = smooth(wide, wide + 11, d + land.noise(9, 2, 90) * 1.5)
            land.z = mix(floor(name) + land.noise(7, 2, 91) * 0.06, land.z, t)
            if land.stone is not None:
                land.stone = land.stone * smooth(wide - 1, wide + 4, d)
            # Turf, not sand, unless it lies low by the sea.
            land.sand_top = mix(np.minimum(land.sand_top, floor(name) - 1.4), land.sand_top, smooth(wide, wide + 5, d + land.noise(5, 2, 92) * 2))
    for name in WAYS:
        p = np.array(way(name))
        if ((p[:, 0] > land.x.min() - 8) & (p[:, 0] < land.x.max() + 8) & (p[:, 1] > land.y.min() - 8) & (p[:, 1] < land.y.max() + 8)).any():
            before, land.path_weight = land.path_weight, np.zeros_like(land.z)
            trod = name in WELL_TROD
            land.path([tuple(q) for q in p], width=1.25 if trod else 0.95, shoulder=2.6, fade=0)
            worn = land.path_weight
            if not trod:
                worn = worn * (1 - 0.4 * smooth(0.1, 0.6, land.noise(6, 3, 94)))
            if name in PETERS_OUT:
                # People go on from there every way, so it is lost in the grass bit by bit.
                left = land.along_xy(*p[-1][:2]) + land.noise(3.5, 2, 95) * 3
                worn = worn * smooth(1, 13, left)
            # On sand no way is worn: the wind and the sea take it.
            worn = worn * smooth(land.sand_top - 0.1, land.sand_top + 0.9, land.z + land.noise(4, 2, 96) * 0.3)
            land.path_weight = np.maximum(before, worn)
    run(land)
    for built in (cave, sill, steps, boardwalk, bar, well, camp, giants, tide_pools, lab):
        built(land)


SHELF = {"dip": 28, "bed": 5.2, "step": 0.85, "rib": 0.2, "joint": 11, "above": -0.18}  # degrees, metres


def luck(n, salt):
    """The same number from 0 to 1 for the same whole number, always."""
    return np.modf(np.abs(np.sin(n * 12.9898 + salt * 78.233)) * 43758.5453)[0]


def shelf(land):
    """Rock the sea has planed off: beds that dip, so each rises slowly and breaks off
    at an edge; the edges run side by side, and water stands behind them."""
    a = np.radians(SHELF["dip"])
    over = land.x * np.sin(a) + land.y * np.cos(a) + land.noise(24, 2, 84) * 5 + land.noise(5, 3, 85) * 0.9
    along = land.x * np.cos(a) - land.y * np.sin(a) + land.noise(8, 2, 86) * 1.6
    # Thick beds and thin ones.
    over = over / SHELF["bed"]
    over = over + 0.30 * np.sin(over * 2.1) + 0.12 * np.sin(over * 5.3 + 1)
    bed = np.floor(over)
    up = over - bed
    step = SHELF["step"] * (0.35 + 1.1 * luck(bed, 1))
    high = step * np.where(up < 0.88, (up / 0.88) ** 1.4, (1 - up) / 0.12)
    # Thinner layers within a bed stand out as ribs.
    rib = over * 3 + land.noise(6, 2, 89) * 0.3
    rib = rib - np.floor(rib)
    high = high + SHELF["rib"] * np.where(rib < 0.7, rib / 0.7, (1 - rib) / 0.3) * (0.3 + luck(bed, 4))
    # Cracks across the beds, not in every place, where blocks have come out.
    crack = along / SHELF["joint"] + luck(bed, 2)
    gap = np.abs(crack - np.round(crack)) * SHELF["joint"]
    high = high - 0.22 * smooth(0.7, 0.2, gap + land.noise(3, 2, 88) * 0.3) * (luck(bed * 31 + np.round(crack), 3) > 0.7)
    return SHELF["above"] + high + land.noise(26, 2, 71) * 0.45 + land.noise(1.7, 2, 87) * 0.05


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
        # It rose towards the cliff, and from the open spot one saw grass and no sea. So towards the
        # south-west a wide shallow dip runs out to the edge, lower the farther one looks.
        (x, y), (u, v) = far_off(OPEN["headland"][0]), (-0.6, 0.8)
        along, across = (X - x) * u + (Y - y) * v, np.abs((Y - y) * u - (X - x) * v)
        dip = smooth(0, 12, along) * smooth(1.0, 0.55, across / (9 + 0.55 * np.maximum(along, 0)))
        land.z = land.z * (1 - dip) + dip * np.minimum(land.z, 10.0 - 0.028 * along + land.noise(11, 2, 91) * 0.25)
        # Flat rock at its foot, full of pools at low tide.
        foot = smooth(-60 - 12 * S, -60 - 50 * S, X + land.noise(16, 2, 66) * 10) * smooth(-60 - 8 * S, -60 + 38 * S, Y + land.noise(16, 2, 67) * 10)
        foot = foot * smooth(-26, -16, d) * (cape < -1.5)
        land.z = land.z * (1 - foot) + foot * shelf(land)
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
        bed = np.interp(in_it, [-14, -7, -3, 0, 6, 13, 20, 28], [9, 1.3, 0.4, 0.04, -0.28, -0.9, -1.7, -2.2]) + 60 * (in_it < -14)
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
