"""THE LIGHT. The great light comes round every few seconds, and shows the dock. What it shows is never where it was."""
from kit import *

f = Film(__file__, bpm=60, size="1280x720")
DECK = 1.05
EYE = [-2.0, 2.62, -14.6]             # on the end of the dock, looking ashore
night = dict(hour=0.9, bars=1, corners=0.7, exposure=0.45, colour=0.75, warmth=-0.12)
dark = {**night, "exposure": -0.85}


def sweep(times, seconds, z=-6.0, much=1.0):
    """The light goes by overhead: a lamp that crosses from the left to the right in half a second."""
    ks, lum = [], []
    for t in times:
        for d, x, l in ((-0.42, 16, 0), (-0.22, 9, 0.35), (0, 1.5, 1), (0.16, -4, 1), (0.34, -10, 0.35), (0.5, -16, 0)):
            ks.append([round(t + d, 3), x, 8.0, z + 7]); lum.append([round(t + d, 3), 6500000 * l * much])
    return [dict(at=ks, colour=[1.0, 0.86, 0.62], range=60, lumens=lum, shadows=True)]


def beam(times, seconds):
    """The beam itself, seen in the air, points at the dock when the lamp does."""
    ks = [[0, 200 - 360 * times[0] / 4.0]] + [[t, 200 + 360 * i] for i, t in enumerate(times)] + [[seconds + 4, 200 + 360 * len(times)]]
    return [[round(a, 3), b] for a, b in ks]


still = lambda z, x=-2.0, faces=0: dict(at=[x, DECK, z], faces=faces)
# 1. Where we are.
f.shot("where", 5.5, [[0, -13, 3.2, -31], [5.5, -11.5, 3.0, -28.5]], [[0, 3, 8.5, 0]], fov=48, **night, fade=[[0, 1], [1.8, 0]], beacon=[[0, 60], [5.5, 330]],
       titles=[dict(text="THE LIGHT", **{"from": 1.4}, to=4.4, size=0.06, spaced=0.5, weight=300, soft=0.7, at=[0.72, 0.30], colour=[0.95, 0.93, 0.86, 0.9])], gain=0.9)
# 2. From the end of the dock. It comes by: nothing. Again: somebody.
A = [2.0, 6.0, 9.6, 12.8]
f.shot("dock", 16.0, [[0, *EYE], [16, EYE[0], EYE[1], EYE[2] - 0.15]], [[0, -2.0, 2.05, -3.0]], fov=[[0, 50], [16, 41]], **dark, shake=[[0, 0.12], [9, 0.18], [13, 0.5], [16, 0.35]],
       lamps=sweep(A, 16), wolf=[[-9, None], [4.0, still(-1.2)], [7.6, still(-6.3)], [11.2, None]],
       cues=[[4.6, "creak", 0.35, [-2, 1, -2]], [7.7, "creak", 0.7, [-2, 1, -6]], [8.1, "wolf_breath", 0.35, [-2, 2, -6]], [10.4, "creak", 0.9, [-2.5, 1, -9]], [10.9, "slide_wood", 0.5, [-2.5, 1, -9]], [14.6, "drip", 0.8, [-2, 1, -17]]], gain=1.2)
# 3. Then it must be behind. We turn round, and there is only the sea.
B = [3.4]
f.shot("round", 5.0, [[0, *EYE], [5.0, -2.0, 2.62, -14.7]], [[0, -2.0, 2.05, -3.0], [0.5, -2.0, 2.1, -3.0], [1.1, 7, 2.2, -12], [1.8, 3, 1.9, -25], [2.6, -2.2, 1.7, -30], [5.0, -2.2, 1.7, -30]], fov=46, **dark, shake=[[0, 0.5], [2.4, 0.8], [4.6, 0.25]],
       lamps=sweep(B, 5.0, z=-22), cues=[[2.7, "wolf_breath", 0.30, [-2, 2, -11]], [4.2, "drip", 0.6, [-2, 1, -17]]], gain=1.2)
# 4. And back.
f.shot("back", 3.5, [[0, *EYE]], [[0, -2.2, 1.7, -30], [0.3, -2.2, 1.7, -30], [1.0, -8, 2.0, -18], [1.8, -5, 2.4, -8], [2.4, -2.0, 2.45, -4.0], [2.68, -2.0, 2.42, -5.0], [2.78, -2.0, 2.40, -12.8], [3.0, -2.0, 2.50, -12.8], [3.5, -2.0, 2.82, -12.8]], fov=[[0, 46], [2.7, 46], [3.5, 40]], **dark, shake=[[0, 0.3], [2.4, 0.5], [2.66, 0.3], [2.70, 4.5], [3.5, 6]], cut=False,
       lamps=[dict(at=[-1.35, 3.3, -14.9], colour=[1.0, 0.86, 0.62], range=14, lumens=[[0, 0], [2.68, 0], [2.70, 700000], [3.5, 900000]], shadows=False)],
       prowls=[dict(**{"from": 2.3}, to=9, path=[[2.3, -2.0, DECK, -11.9], [2.68, -2.0, DECK, -11.9], [2.95, -2.0, DECK, -12.95], [3.5, -2.0, DECK, -13.12]], faces=[[0, 0]], gait="stalk", lifted=[[2.68, 0], [2.95, 0.22], [3.5, 0.24]])], gain=1.2)
f.cut("back", 0, 3.3, 1.2)
f.black(2.6)
f.shot("words", 5.4, [0, 60, -400], [0, 60, -500], hour=23, settle=0.2, fade=1, gain=0, titles=[
    dict(text="It only shows you", **{"from": 0.2}, to=5.0, size=0.052, spaced=0.06, weight=300, soft=0.6, at=[0.5, 0.45], colour=[0.95, 0.93, 0.86, 0.95]),
    dict(text="where it was.", **{"from": 1.7}, to=5.0, size=0.052, spaced=0.06, weight=300, soft=0.6, at=[0.5, 0.55], colour=[0.95, 0.93, 0.86, 0.95])])

at, t = {}, 0.0
for c in f.cuts:
    at.setdefault(c["shot"] or "black", t)
    t += c["b"] - c["a"]
# ---- music, hardly any: a low string, a heart, and what is left out.
f.note("boss_choir", 0.5, -12, 0.30, 0.5, level=-14, hold=4.5)
f.note("derelict_ship", 0.0, -5, 0.45, at["back"] + 2.4, level=-14)
d = at["dock"]
for i, s in enumerate(A):                       # the light has a breath of its own
    f.note("steel_whoosh", d + s - 0.35, -14, 0.5, level=-9)
f.chord("boss_choir", d + A[1] - 0.05, [-12, -11, -6], 0.55, 0.5, level=-10, hold=1.5)
f.note("boss_strings", d + A[1], -12, 0.8, level=-8)
f.chord("boss_choir", d + A[2] - 0.05, [-5, -4, 1, 2], 0.8, 0.5, level=-8, hold=1.6)
f.note("lightning", d + A[2], -9, 0.6, level=-10); f.note("boss_taiko", d + A[2], -7, 0.9, level=-4)


def heart(a, b, pace, loud):
    t, i = a, 0
    while t < b:
        f.note("boss_taiko", t, -14, loud, level=-3); f.note("boss_taiko", t + 0.24, -16, loud * 0.65, level=-3)
        t += pace
        pace *= 0.965


heart(d + 7.4, d + 12.4, 1.0, 0.5)
heart(d + 13.4, at["round"] + 3.0, 0.8, 0.75)
f.note("ghost_wail", d + 13.6, -12, 0.35, level=-18)
f.note("steel_whoosh", at["round"] + 3.05, -14, 0.5, level=-9)
hit = at["back"] + 2.70
f.note("beast_roar", hit - 0.05, 3, 1.0, level=0)
f.note("lightning", hit, 0, 1.0, level=-2)
f.chord("boss_choir", hit, [0, 1, 6, 7, 13], 1.0, 0.4, level=-3, hold=0.4)
f.note("boss_brass", hit, -12, 1.0, 0.3, level=-3, hold=0.4); f.note("boss_brass", hit, -11, 1.0, 0.3, level=-3, hold=0.4)
f.note("boss_taiko", hit, -5, 1.0, level=2)
f.note("water_drip", at["words"] - 0.9, -5, 0.6, level=0)
f.push = 1.0
f.level = -19.0
f.done()
