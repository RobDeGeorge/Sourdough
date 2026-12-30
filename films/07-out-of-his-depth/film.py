"""OUT OF HIS DEPTH. HEADSTRONG goes on: he walked off the dock with his head the wrong way round, and there is a lot of sea."""
import sys
from kit import *

f = Film(__file__, bpm=72, size="1280x720")
B = f.beat(1)                                # 0.8333 s
look = dict(bars=1, corners=0.45)
BACK = [0, 1.505, -0.02, 0, math.pi, 0]
REST = dict(left=[[0, -0.40, 0.84, -0.14, 1]], right=[[0, 0.40, 0.84, -0.14, 1]])


def lamp(path, much=40000, up=1.9):
    """His own fire, thrown on what is round him."""
    return dict(at=[[t, x, y + up, z] for t, x, y, z in path], colour=[1.0, 0.52, 0.18], range=9, lumens=[[0, much]])


# 1. In he goes. The hands last, as before.
s = 9 * B
fall = [[-1, -2.0, 0.2, -17.6], [0, -2.0, -0.1, -17.6], [1.0, -2.0, -1.2, -17.7], [2.4, -2.05, -2.45, -17.8], [2.9, -2.05, -2.72, -17.8], [s, -2.05, -2.72, -17.8]]
turnround = [[-9, *BACK], [4.0, *BACK], [4.35, 0, 1.505, -0.02, 0, math.pi * 0.62, 0], [4.7, 0, 1.505, -0.02, 0, math.pi * 0.62, 0], [5.1, 0, 1.505, -0.02, 0, 0.35, 0], [5.5, 0, 1.505, -0.02, 0, 0, 0], [99, 0, 1.505, -0.02, 0, 0, 0]]
f.shot("in", s, [[0, -4.6, -1.35, -20.6], [s, -3.9, -1.55, -20.4]], [[0, -2.0, -0.4, -17.7], [2.6, -2.05, -1.25, -17.8], [s, -2.05, -1.2, -17.8]], hour=18.4, fov=[[0, 56], [s, 46]], exposure=0.5, **look, fade=[[0, 1], [0.3, 0]],
       robots=[dict(stands=[[t, x, y, z, 24] for t, x, y, z in fall], grounded=False, steps=0, free=dict(Head=turnround), fire=[[0, 2.2], [0.5, 0.4], [1.4, 1.3]],
                    left=[[0, -0.55, 2.0, -0.1, 1], [2.6, -0.55, 1.95, -0.1, 1], [3.3, -0.40, 0.84, -0.14, 1], [3.7, -0.14, 1.55, -0.12, 1], [5.5, -0.14, 1.55, -0.12, 1], [6.2, -0.40, 0.84, -0.14, 1]],
                    right=[[0, 0.55, 2.0, -0.1, 1], [2.6, 0.55, 1.95, -0.1, 1], [3.3, 0.40, 0.84, -0.14, 1], [3.7, 0.14, 1.55, -0.12, 1], [5.5, 0.14, 1.55, -0.12, 1], [6.2, 0.40, 0.84, -0.14, 1]])],
       lamps=[lamp(fall)], splashes=[[0.05, -2, 0, -17.6, 1.6]], dust=[[2.85, -2.05, -2.7, -17.8, 0.8]], cues=[[0.05, "splash", 0.9, None], [2.9, "knock_stone", 0.5, None], [4.05, "creak", 0.6, None], [4.75, "creak", 0.7, None], [5.45, "joint", 0.7, None], [0.4, "hiss", 0.8, None]], gain=0.9)
# 2. Well then: on foot.
s = 7 * B
way = [[-1, -2.9, -4.2, -27.6], [s + 1, -6.6, -4.7, -38.6]]
face = math.degrees(math.atan2(-(way[1][1] - way[0][1]), -(way[1][3] - way[0][3])))
at = lambda t: [way[0][k] + (way[1][k] - way[0][k]) * (t + 1) / (s + 2) for k in (1, 2, 3)]
f.shot("walks", s, [[0, -9.4, -3.3, -33.2], [s, -10.6, -3.4, -37.4]], [[0, at(0)[0], -3.2, at(0)[2] - 0.6], [s, at(s)[0], -3.5, at(s)[2] - 0.6]], hour=17.2, fov=46, exposure=0.45, **look,
       robots=[dict(stands=[[t, x, y, z, face] for t, x, y, z in way], steps=0.25, stride=1.0, fire=1.4, **REST, bends=dict(Head=[[0, 0, 0, 0], [2, 0.1, 0.7, 0], [3, 0.1, 0.7, 0], [4, 0.2, -0.5, 0], [s, 0, 0, 0]]))],
       lamps=[lamp(way)], gain=0.9)
# 3. Who goes there overhead.
s = 4 * B
f.shot("pod", s, [[0, -28.4, -7.7, -95.6], [s, -28.6, -7.9, -95.9]], [[0, -30.1, -7.3, -99.0], [s, -30.1, -6.9, -99.0]], hour=17.0, fov=52, exposure=0.7, **look, settle=0.6,
       robots=[dict(stands=[[0, -30.2, -8.9, -99.0, 205]], fire=1.5, steps=0, **REST, bends=dict(Head=[[0, 0, 0, 0], [1.2, 0, 0, 0], [2.2, 0.75, 0.2, 0], [s, 0.7, -0.4, 0]]))],
       lamps=[lamp([[0, -30.2, -8.9, -99.0]], 40000)], gain=1.0)
s = 5 * B
f.shot("over", s, [[0, 4.2, -2.6, 3.0], [s, 3.0, -2.2, 3.6]], [0, 0, 0], eye_on="pod", at_on="pod", hour=17.0, fov=54, exposure=0.6, **look, calls=["pod"], settle=1.2, gain=1.0)
# 4. One does not touch those.
s = 8 * B
f.shot("jelly", s, [[0, -9.6, -3.1, -43.6], [s, -9.1, -3.2, -43.0]], [[0, -7.9, -3.15, -40.2]], hour=21.5, fov=50, exposure=1.0, **look, jellies=[-7.8, -40.6, 2.6, 2069.0], settle=0.6,
       robots=[dict(stands=[[0, -8, -4.72, -40, 26]], fire=[[0, 1.4]], steps=0, left=REST["left"], right=[[0, 0.40, 0.84, -0.14, 1], [1.4, 0.40, 0.84, -0.14, 1], [2.6, 0.26, 1.72, -0.70, 1], [3.6, 0.26, 1.74, -0.74, 1], [3.7, 0.45, 1.35, -0.2, 1], [4.6, 0.40, 0.9, -0.2, 1]],
                    bends=dict(Head=[[0, 0.1, 0.5, 0], [1.2, 0.35, -0.3, 0.12], [3.5, 0.3, 0, 0.12], [3.7, 0.0, 0.5, -0.2], [5.0, 0.0, 0.5, -0.2], [s, 0.4, -0.2, 0.15]]))],
       lamps=[lamp([[0, -8, -4.72, -40]], 40000)], sparks=[[3.62, -8.05, -2.9, -40.78, 18]], cues=[[3.6, "flare", 0.5, None], [3.7, "joint", 0.7, None]], gain=0.8)
# 5. Up for a look round, in the wrong place, or the right one.
HX, HZ = -222.0, -72.0
ux, uz = 0.73, 0.684
wx, wz = 0.684, -0.73
spot = lambda u, w: (round(HX + ux * u + wx * w, 3), round(HZ + uz * u + wz * w, 3))
cx, cz = spot(27.0, 1.2)
rx, rz = spot(3.4, 0.85)
lx, lz = spot(7.0, -0.6)                     # the light on her face, on this side of her wherever she drifts
away = math.degrees(math.atan2(ux, uz))      # looking at her: from the camera to where she is
night = dict(hour=21.2, **look, exposure=1.1)
s = 11 * B
rise = [[-1, -2.9], [1.2, -2.9], [2.6, -1.15], [3.3, -0.92], [5.0, -0.98], [6.4, -0.92], [s, -0.96]]
f.shot("her", s, [[0, cx, 1.15, cz], [s, cx, 1.1, cz]], [HX + 0.55, 0.62, HZ - 0.35], fov=[[0, 7.5], [s, 6.2]], **night, calls=["mermaid"], settle=1.5,
       robots=[dict(stands=[[t, rx, y, rz, away] for t, y in rise], grounded=False, steps=0, fire=1.5, left=REST["left"], right=[[0, 0.40, 0.84, -0.14, 1], [5.2, 0.40, 0.84, -0.14, 1], [5.9, 0.52, 1.95, -0.15, 1], [6.3, 0.70, 1.9, -0.15, 1], [6.7, 0.50, 1.95, -0.15, 1], [7.1, 0.70, 1.9, -0.15, 1], [7.6, 0.50, 1.95, -0.15, 1]],
                    bends=dict(Head=[[0, 0.1, 0, 0], [3.4, 0.0, 0.6, 0], [4.0, 0, 0.6, 0], [4.5, 0.1, 0, 0], [7.4, 0.1, 0, 0.2]]))],
       lamps=[dict(at=[[0, lx, 1.5, lz]], colour=[1.0, 0.68, 0.40], range=16, lumens=[[0, 0], [2.4, 0], [3.3, 600000]])],
       splashes=[[2.3, rx, 0, rz, 0.3]], cues=[[2.3, "splash", 0.35, None], [5.8, "rig", 0.5, None]], gain=0.9)
# 6. Too forward.
s = 7 * B
nx, nz = spot(17.0, 0.9)
f.shot("dives", s, [[0, nx, 1.0, nz]], [HX + 0.55, 0.62, HZ - 0.35], fov=10.5, **night, calls=["mermaid"], settle=0.25,
       robots=[dict(stands=[[0, rx, -0.95, rz, away], [2.8, rx, -0.95, rz, away], [3.3, rx, -0.95, rz, away - 178], [4.4, rx, -0.95, rz, away - 178], [s, rx, -1.3, rz, away - 178]], grounded=False, steps=0, fire=[[0, 1.5], [3.2, 1.5], [5, 0.7]], left=REST["left"],
                    right=[[0, 0.50, 1.95, -0.15, 1], [0.4, 0.70, 1.9, -0.15, 1], [0.8, 0.50, 1.95, -0.15, 1], [2.4, 0.52, 1.95, -0.15, 1], [3.4, 0.42, 0.9, -0.2, 1]], bends=dict(Head=[[0, 0.1, 0, 0.2], [1.8, 0.1, 0, 0], [3.3, 0, 0, 0], [4.2, -0.45, 0, 0]]))],
       lamps=[dict(at=[[0, lx, 1.5, lz]], colour=[1.0, 0.68, 0.40], range=16, lumens=[[0, 600000], [3.3, 600000], [5, 150000]])], gain=0.9)
# 7. But then.
s = 12 * B
qx, qz = spot(0.4, 1.35)
f.shot("both", s, [[0, cx, 1.3, cz], [s, cx + 3.5, 2.2, cz + 3.3]], [[0, HX + 0.5, 0.75, HZ - 0.4], [s, HX + 0.5, 1.6, HZ - 0.4]], fov=[[0, 6.4], [6, 7.6], [s, 30]], hour=22.4, **look, exposure=1.4, calls=["mermaid"], settle=1.5,
       robots=[dict(stands=[[0, qx, -0.85, qz, away - 180]], grounded=False, steps=0, **REST, fire=[[0, 0.6], [2.4, 0.6], [2.9, 3.6], [4.2, 2.4]],
                    bends=dict(Head=[[0, -0.40, 0, 0], [1.2, -0.40, 0, 0], [2.0, 0.0, -1.0, 0], [2.9, 0, -1.0, 0], [3.8, 0.05, 0, 0], [5.2, 0.05, 0, 0], [6.4, 0.05, -0.1, -0.28]]))],
       lamps=[dict(at=[[0, qx + 0.9 * ux, 0.9, qz + 0.9 * uz]], colour=[1.0, 0.6, 0.28], range=7, lumens=[[0, 14000], [2.4, 14000], [2.9, 90000], [4.2, 60000]])], sparks=[[2.9, qx, 1.1, qz, 14]], cues=[[2.85, "flare", 0.6, None]], fade=[[0, 0], [s - 1.4, 0], [s, 1]], gain=0.9)
f.shot("name", 6 * B, [0, 60, -400], [0, 60, -500], hour=23, settle=0.2, fade=1, gain=0, titles=[
    dict(text="OUT OF HIS DEPTH", **{"from": 0.2}, to=4.7, size=0.07, spaced=0.35, weight=300, soft=0.7, colour=[0.8, 0.95, 1, 1])])

# ---- music: a slow waltz in D, all glass and keys.
A, t = {}, 0.0
for c in f.cuts:
    A[c["shot"]] = t
    t += c["b"] - c["a"]
PROG = [([0, 4, 7], 0), ([-3, 0, 4], -3), ([-5, -1, 2], -5), ([-7, -3, 0], -7)]
G = B / 2


def waltz(a, bars, loud=1.0, first=0, choir=False):
    for i in range(bars):
        tones, bass = PROG[(i + first) % 4]
        b = a + i * 3 * B
        f.chord("calm_pad", b, tones, 0.42 * loud, 3 * B, level=-7)
        f.note("calm_bass", b, bass, 0.6 * loud, 2.4 * B, level=-7)
        for k, tone in enumerate((0, 1, 2, 3, 2, 1)):
            x = (tones + [tones[0] + 12])[tone]
            f.note("calm_glass", b + k * G, x + 12, (0.45 if k else 0.6) * loud, level=6)
        if choir:
            f.chord("boss_choir", b, [x + 12 for x in tones], 0.34 * loud, 0.6, level=-19, hold=2.6 * B)


def sing(a, notes, loud=0.6, up=12):
    for b, tone in notes:
        f.note("calm_keys", a + b * B, tone + up, loud, level=2)


T1 = [(0, 7), (2, 9), (3, 12), (5, 9), (6, 7), (8, 4), (9, 2)]
f.note("calm_keys", A["in"] + 5.5, -5, 0.4, level=2); f.note("calm_glass", A["in"] + 5.6, 19, 0.5, level=6)
waltz(A["in"] + 6 * B + 1 * B, 2, 0.8); sing(A["walks"], T1[:4], 0.5)
waltz(A["pod"], 3, 0.9, 0, True); sing(A["pod"], T1, 0.6)
waltz(A["jelly"], 1, 0.8, 1); f.chord("calm_pad", A["jelly"] + 3 * B, [-5, -1, 2, 5], 0.35, 1.0, level=-7)
f.note("calm_glass", A["jelly"] + 5.0 * B, 19, 0.5, level=6); f.note("calm_glass", A["jelly"] + 5.6 * B, 14, 0.5, level=6); f.note("calm_glass", A["jelly"] + 6.2 * B, 11, 0.5, level=6)
f.chord("calm_pad", A["her"] + 0.2, [0, 7, 14], 0.4, 3.0 * B, level=-7)
f.chord("boss_choir", A["her"] + 3.9, [12, 16, 19, 24], 0.5, 0.5, level=-16, hold=2.0); f.note("treasure", A["her"] + 3.9, 0, 0.35, level=-16)
sing(A["her"] + 7 * B, [(0, 7), (1, 9), (2, 12), (3, 16)], 0.55)
f.chord("calm_pad", A["dives"] + 0.1, [-3, 0, 4], 0.32, 2.4, level=-7)
f.note("calm_keys", A["dives"] + 3.6, 0, 0.45, level=2); f.note("calm_keys", A["dives"] + 4.6, -5, 0.4, level=2)
b = A["both"]
f.note("calm_glass", b + 1.6, 19, 0.5, level=6); f.note("calm_glass", b + 2.0, 21, 0.5, level=6)
waltz(b + 3 * B + 0.4, 3, 1.15, 0, True); sing(b + 3 * B + 0.4, T1, 0.8)
f.chord("calm_keys", A["name"] + 1.4 * B, [0, 7, 12, 16], 0.5, None, spread=0.09, level=2); f.chord("calm_pad", A["name"] + 1.0 * B, [0, 4, 7], 0.45, 3.5 * B, level=-7)
f.push = 0.6
f.level = -17.0
f.done()
