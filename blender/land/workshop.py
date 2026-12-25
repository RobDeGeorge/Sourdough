"""The Workshop: a stretch of shore for trying out ideas."""

from land import smooth

SIZE = 100  # metres across
STEP = 0.5
SEED = 7


def build(land):
    land.water = 0.0
    coast = [(-400, 60), (-150, 50), (-70, 34), (-45, 27), (-28, 13), (-12, 4), (4, 2), (17, 6),
             (28, 20), (40, 31), (70, 36), (150, 60), (400, 90)]
    d = land.inland(coast)
    land.shore(d, [(-60, -9), (-14, -3.2), (-4, -0.9), (0, 0), (6, 0.9), (12, 1.9), (24, 3.6), (60, 7), (400, 16)])

    # Rolling ground behind the beach, and real hills far beyond it.
    back = smooth(10, 40, d)
    land.add(back * (land.noise(26, 4, 1) * 2.4 + 0.8))
    far = smooth(55, 190, d)
    land.add(far * (26 + land.noise(120, 5, 2, ridged=True) * 30))

    # East: a tall headland, the lighthouse kind. West: a lower bluff.
    east = land.inside([(17, -34), (15, -14), (21, 2), (31, 14), (46, 25), (75, 28), (150, 20), (150, -70), (40, -60)])
    land.bluff(east, 11.5 + land.noise(20, 3, 3) * 1.2, lip=5.5, ledges=3)
    west = land.inside([(-150, 36), (-70, 25), (-46, 19), (-33, 6), (-29, -12), (-38, -34), (-70, -50), (-150, -40)])
    land.bluff(west, 6.8 + land.noise(16, 3, 4) * 1.0, lip=4.5, ledges=2)

    land.erode()
    land.path([(0, -4, 1.0), (4, -12, 1.9), (9, -21, 3.6), (13, -30, 5.9), (20, -35, 8.3), (27, -30, 10.4), (32, -20, 11.6), (34, -8, 11.9)])
    land.level((34, -6), 5.0, 11.9)

    if not land.near:
        return
    sand, grass, rock, path = land.materials().transpose(2, 0, 1)
    clear = (path < 0.05) * smooth(6, 9, land.along_xy(34, -6))
    at = land.z
    foot = smooth(0.25, 0.7, land.slope()) * (at < 7)  # broken stone below cliffs
    land.scatter("boulder", 46, clear * foot, (0.5, 1.9), 1.6, 0.25, 1)
    land.scatter("boulder", 26, clear * (at > -0.9) * (at < 0.5), (0.4, 1.5), 1.2, 0.3, 2, clump=0.55)
    land.scatter("pebble", 160, clear * sand * (at > 0.1), (0.5, 1.6), 0.35, 0.1, 3, clump=0.5)
    land.scatter("pine", 30, clear * (grass > 0.9) * (at > 3.2) * (land.slope() < 0.6), (0.75, 1.3), 4.0, 0.1, 4, clump=0.5)
    land.scatter("driftwood", 7, clear * sand * (at > 0.45) * (at < 1.3), (0.7, 1.3), 5.0, 0.0, 5)
