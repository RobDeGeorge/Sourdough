"""Twinmoon Cove: a dock in a small bay, a path from the sand past a campfire
up to the lighthouse, which stands on a headland with the sea on two sides."""

import numpy as np
from land import _blur, smooth

TOWER = (17.07, -15.88)
HOUSE = (18.60, -33.60)  # the middle of it, turned 6 degrees: blender/station.py

SIZE = 120
STEP = 0.5
SEED = 21


def build(land):
    land.water = 0.0
    coast = [(-420, 90), (-160, 62), (-70, 38), (-40, 29), (-24, 19), (-13, 8), (-3, 4.2), (6, 4.6), (13, 7),
             (20, 7), (27, 0), (31, -12), (33, -26), (40, -40), (60, -50), (110, -52), (220, -30), (420, 10)]
    d = land.inland(coast, wobble=1.3, size=11)
    land.shore(d, [(-80, -10), (-16, -3.6), (-5, -1.2), (0, 0), (4, 0.95), (9, 1.45), (15, 2.1), (28, 3.6), (70, 7.5), (420, 20)])

    back = smooth(16, 45, d)
    land.add(back * (land.noise(24, 4, 1) * 2.2 + 0.8))
    far = smooth(48, 200, d)
    land.add(far * (22 + land.noise(110, 5, 2, ridged=True) * 34))

    # The lighthouse headland, and a taller wooded bluff across the bay.
    head = land.inside([(10.4, -4.2), (17, -0.5), (23.5, -3), (27, -12), (28, -24), (31, -38), (22, -50),
                        (10, -42), (7.0, -28), (9.0, -19), (9.4, -10)], wobble=0.8, size=6)
    land.bluff(head, 6.5 + land.noise(15, 3, 3) * 0.35, lip=3.2, ledges=2)
    west = land.inside([(-160, 48), (-62, 27), (-34, 19), (-21, 9), (-17, -3), (-21, -18), (-36, -34), (-80, -46), (-160, -40)])
    land.bluff(west, 8.5 + land.noise(18, 3, 4) * 0.6, lip=3.6, ledges=3)

    land.erode(50000)
    land.level((5.6, -7.6), 2.4, 3.17, 2.6)
    land.level(TOWER, 5.8, 6.5, 1.6)
    land.level((13.0, -13.4), 3.6, 6.5, 2.0)  # the porch
    for at in ((14.42, -34.04), HOUSE, (22.78, -33.16)):
        land.level(at, 5.8, 6.5, 1.6)
    way = [(-2, 0.6, 1.0), (-0.7, -1.0, 1.22), (1.2, -2.8, 1.62), (2.5, -5.0, 2.25), (4.0, -6.6, 2.95), (5.5, -9.2, 3.25),
               (5.1, -11.7, 3.95), (5.7, -13.3, 4.45), (7.2, -14.7, 5.0), (8.6, -14.5, 5.6), (9.6, -13.3, 6.1), (10.5, -11.8, 6.45)]
    land.path(way, width=1.4, shoulder=2.3, fade=3.0)
    to_house = [(8.6, -14.5, 5.6), (9.9, -16.2, 6.2), (11.6, -18.6, 6.5), (13.6, -21.8, 6.5), (17.06, -25.62, 6.5), (17.25, -27.4, 6.5)]
    land.path(to_house, width=1.3, shoulder=1.4, fade=0)
    land.bare((5.45, -7.25), 1.45)  # feet wear a ring round a fire
    land.bare((10.2, -12.2), 2.1)
    land.bare((11.3, -10.4), 1.9)  # under the porch
    land.bare(TOWER, 4.5)
    for at in ((11.98, -14.05), (13.13, -12.17)):  # under the oil room in front of it
        land.bare(at, 1.9)
    # Under the house, or grass comes up through its floor.
    for at in ((14.54, -36.14), (14.10, -31.96), (18.82, -35.69), (18.38, -31.51), (23.10, -35.24), (22.66, -31.06)):
        land.bare(at, 3.4)

    if not land.near:
        slope = land.slope()
        land.forest(700, (land.z > 3.0) * smooth(34, 24, land.z) * smooth(0.75, 0.5, slope), clump=0.45, outside=SIZE / 2)
        return
    land.paving(way[2:], every=0.78)
    land.paving(to_house, every=0.78, seed=1)
    sand, grass, rock, path = land.materials().transpose(2, 0, 1)
    at, slope = land.z, land.slope()
    clear = (path < 0.03) * smooth(5, 7, land.along_xy(*TOWER)) * smooth(9, 10.5, land.along_xy(*HOUSE)) * smooth(3.4, 4.6, land.along_xy(5.6, -7.6)) \
        * ((abs(land.x + 2) > 3.2) | (land.y < 0) | (land.y > 18))
    foot = smooth(0.2, 0.5, slope) * (slope < 0.8) * (at < 3.2)
    land.scatter("boulder", 44, clear * foot, (0.5, 1.7), 1.5, 0.25, 1)
    land.scatter("boulder", 34, clear * (at > -1.0) * (at < 0.4), (0.4, 1.5), 1.1, 0.3, 2, clump=0.5)
    land.family("boulder", "boulder", 4, (0.22, 0.55), 11, clear * (slope < 0.6) * (at < 3.0), least=0.7)
    land.skip(200)  # loose pebbles lay here once; without the gap every tree would change its shape
    # Trees stand back from the lighthouse, so it keeps the sky to itself.
    open_sky = smooth(13, 17, land.along_xy(*TOWER)) * smooth(11, 13, land.along_xy(*HOUSE)) * smooth(-12, -16, land.y - 0.15 * land.x)
    woods = clear * (grass > 0.85) * (slope < 0.6)
    land.scatter("pine", 12, woods * (land.x < -15), (0.8, 1.35), 3.6, 0.1, 4, clump=0.4)
    land.scatter("pine", 20, woods * open_sky * (land.x > -16), (0.75, 1.3), 4.5, 0.1, 5, clump=0.5)
    # One hid the hill beside the house; two stood right in one's face where the owner left notes 9 and 10.
    land.shift("pine", (6.0, -26.9), (2.6, -29.1), woods, 0.1)
    land.shift("pine", (-1.8, -43.6), (-4.8, -40.4), woods, 0.1)
    land.shift("pine", (1.0, -36.4), (3.6, -34.6), woods, 0.1)
    land.scatter("bush", 60, clear * (grass > 0.6) * (slope < 0.9) * smooth(5.5, 7, land.along_xy(*TOWER)), (0.8, 1.2), 1.6, 0.02, 8, clump=0.5)
    land.scatter("driftwood", 7, clear * sand * (at > 0.45) * (at < 1.2), (0.7, 1.15), 9.0, 0.05, 6)
    land.scatter("stick", 70, clear * sand * (at > 0.45) * (at < 1.0), (0.6, 1.4), 0.35, 0.0, 7, clump=0.5)
    # Off the path by a body's width, off the hearth and its benches, off the buildings.
    walked = np.clip(_blur((path > 0.02).astype(float), 3) * 6, 0, 1)
    land.crags(170, (1 - walked) * smooth(8, 9, land.along_xy(*TOWER)) * smooth(10.5, 12, land.along_xy(*HOUSE))
               * smooth(4.0, 5.0, land.along_xy(5.6, -7.6)) * (at > -0.8), seed=1)
