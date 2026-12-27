"""The Far Shore: a kilometre of the cove's own coast, for trying out a large
world. The middle is the cove's shape; the rest is the same rules carried on.

A recipe for `bake_tiles.py`: `shape` is asked for one region at a time, so it
may only use where a point is, never how many points there are or where they end."""

from land import smooth

SIZE = 1024
STEP = 0.5
SEED = 21
WATER = 0.0
START = (-1.0, -1.0)  # on the sand, where the cove has its path

COAST = [(-900, 60), (-640, 128), (-520, 70), (-440, 96), (-330, 40), (-250, 74), (-160, 62), (-70, 38), (-40, 29),
         (-24, 19), (-13, 8), (-3, 4.2), (6, 4.6), (13, 7), (20, 7), (27, 0), (31, -12), (33, -26), (40, -40),
         (60, -50), (110, -52), (170, -20), (235, 30), (300, 18), (350, -46), (430, -70), (520, -10), (640, 40), (900, 0)]


def shape(land):
    land.water = WATER
    d = land.inland(COAST, wobble=1.3, size=11)
    land.shore(d, [(-400, -16), (-80, -10), (-16, -3.6), (-5, -1.2), (0, 0), (4, 0.95), (9, 1.45), (15, 2.1), (28, 3.6), (70, 7.5), (420, 20), (700, 30)])
    land.add(smooth(16, 45, d) * (land.noise(24, 4, 1) * 2.2 + 0.8))
    # Flat country between the hills, so there is somewhere to walk to.
    hills = smooth(-0.25, 0.35, land.noise(240, 2, 12))
    land.add(smooth(48, 200, d) * hills * (22 + land.noise(110, 5, 2, ridged=True) * 34))

    head = land.inside([(10.4, -4.2), (17, -0.5), (23.5, -3), (27, -12), (28, -24), (31, -38), (22, -50),
                        (10, -42), (7.0, -28), (9.0, -19), (9.4, -10)], wobble=0.8, size=6)
    land.bluff(head, 6.5 + land.noise(15, 3, 3) * 0.35, lip=3.2, ledges=2)
    west = land.inside([(-160, 48), (-62, 27), (-34, 19), (-21, 9), (-17, -3), (-21, -18), (-36, -34), (-80, -46), (-160, -40)])
    land.bluff(west, 8.5 + land.noise(18, 3, 4) * 0.6, lip=3.6, ledges=3)
    # Everywhere else, cliffs come and go along the coast by themselves.
    away = smooth(150, 220, abs(land.x))
    cliffs = (smooth(0.05, 0.3, land.noise(170, 2, 14)) * away)
    top = smooth(2.0, 6.5, d) * cliffs * smooth(90, 40, d)
    land.z = land.z + top * (7.5 + land.noise(18, 3, 4) * 1.2)
