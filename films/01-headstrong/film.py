"""HEADSTRONG. The trailer of a very large film about one robot, until something comes loose."""
from kit import *

f = Film(__file__, bpm=120, size="1280x720")
X, Y, Z = -2.0, 1.05, -14.7      # where he stands, on the end of the dock; he looks ashore, the sun goes down behind him
SUN = 19.75
look = dict(bars=1, corners=0.4, warmth=0.08, colour=1.1, exposure=0.35)


def card(name, text, seconds, size=0.105, **k):
    f.shot(name, seconds, [0, 60, -400], [0, 60, -500], hour=23, settle=0.2, fade=1, gain=0, titles=[
        dict(text=text, **{"from": 0.0}, to=seconds, size=size, spaced=0.16, weight=600, soft=0.12, grows=0.07, colour=[1.0, 0.88, 0.70, 1.0], **k)])


# ---- what he does with his hands
HIPS_L, HIPS_R = [-0.335, 1.03, -0.01], [0.335, 1.03, -0.01]
hero = dict(left=[[0, *HIPS_L, 1]], right=[[0, *HIPS_R, 1]])
him = [[0, X, Y, Z, 180]]

# 1. The sea, and three words.
f.shot("sea", 3.5, [[0, -2, 3.0, -64], [3.5, -2, 2.0, -46]], [[0, -2, 3.2, -10], [3.5, -2, 2.6, -10]], hour=SUN - 0.15, fov=38, **look,
       titles=[dict(text="IN A WORLD", **{"from": 0.8}, to=3.2, size=0.105, spaced=0.16, weight=600, soft=0.35, grows=0.06, at=[0.5, 0.70], colour=[1.0, 0.90, 0.74, 1.0])],
       fade=[[0, 1], [1.0, 0]], gain=0.7)
# 2. Feet.
f.shot("feet", 2.5, [[0, -1.15, 1.22, -8.4], [2.5, -1.15, 1.25, -8.9]], [[0, -2.0, 1.35, -9.6], [2.5, -2.0, 1.4, -10.6]], hour=SUN, fov=42, **look,
       robots=[dict(stands=[[-3, X, Y, -6.6, 0], [3.5, X, Y, -12.4, 0]], steps=1.4)], gain=1.0)
card("card1", "WITHOUT HEROES", 1.5)
# 3. The fire in his ribs.
f.shot("fire", 2.0, [[0, -2.25, 2.42, Z + 1.35], [2.0, -2.12, 2.36, Z + 1.0]], [[0, X, 2.32, Z]], hour=SUN + 0.25, fov=34, **look,
       robots=[dict(stands=him, fire=[[0, 0.0], [0.45, 0.05], [0.75, 3.2], [1.3, 1.6], [2.0, 2.2]], bends=dict(Chest=[[0, -0.12, 0, 0], [0.9, 0.06, 0, 0]]))],
       cues=[[0.6, "flare", 1.2, [X, 2.3, Z]]], sparks=[[0.68, X, 2.35, Z + 0.35, 26]], shake=[[0, 0], [0.6, 0], [0.7, 0.8], [1.4, 0]])
card("card2", "ONE MACHINE", 1.5)
# 4. The fist.
f.shot("fist", 2.0, [[0, -1.35, 1.75, Z + 1.7], [2.0, -1.5, 1.8, Z + 1.55]], [[0, -2.3, 2.2, Z], [0.9, -2.3, 2.9, Z], [2.0, -2.3, 2.95, Z]], hour=SUN + 0.1, fov=40, **look,
       robots=[dict(stands=him, left=[[0, *HIPS_L, 1]], right=[[0, 0.36, 0.8, -0.2, 0], [0.25, 0.42, 1.1, -0.35, 1], [0.8, 0.46, 2.12, -0.12, 1], [0.95, 0.46, 2.08, -0.12, 1]])],
       cues=[[0.3, "joint", 1.0, None], [0.85, "clang", 0.5, None]])
card("card3", "WILL STAND", 1.5)
# 5. He stands.
f.shot("stands", 4.0, [[0, -2.55, 1.25, Z + 4.9], [4.0, -2.35, 1.28, Z + 3.0]], [[0, X, 2.05, Z], [4.0, X, 2.35, Z]], hour=SUN, fov=[[0, 42], [4, 36]], **look,
       robots=[dict(stands=him, **hero, bends=dict(Chest=[[0, 0.02, 0, 0], [4, 0.10, 0, 0]], Head=[[0, 0.05, 0.35, 0], [1.6, 0.05, 0.35, 0], [2.6, 0.12, 0, 0]]), fire=[[0, 1.2], [4, 2.0]])])
# 6. And nothing can break him.
FALLS = 3.0
drop = bounce(FALLS, 0, 1.505, -0.02, -0.28, 0.9, -0.50, 0.10, (-3.0, 0.8, 5.5), FALLS + 3.0, 0.42)
rest = drop[-1]
f.shot("face", 3.0 + 4.2, [[0, -2.0, 2.50, Z + 1.9], [3.0, -2.0, 2.62, Z + 1.12], [3.3, -2.0, 2.62, Z + 1.12]], [[0, X, 2.55, Z], [3.0, X, 2.63, Z]], hour=SUN, fov=36, cut=False,
       settle=2.0, robots=[dict(stands=him, **hero, bends=dict(Head=[[0, 0.02, 0, 0], [2.3, 0.02, 0, 0], [2.92, 0.0, 0, 0.34]]), fire=[[0, 1.4], [3, 2.4]], free=dict(Head=[*drop, [40, *drop[-1][1:]]]))],
       titles=[dict(text="NOTHING CAN BREAK HIM", **{"from": 0.7}, to=2.75, size=0.085, spaced=0.13, weight=600, soft=0.2, grows=0.05, at=[0.5, 0.80], colour=[1.0, 0.90, 0.74, 1.0])], **look)
f.cut("face", 0, 3.25, [[0, 0.5], [2.9, 0.3], [3.0, 1]])

# From here on nobody plays any music.
plain = dict(bars=1, corners=0.2, exposure=0.25)
head = [round(v, 4) for v in rest[1:]]
wx, wz = X - head[0], Z - head[2]          # where it lies, in the world: he looks to +z
f.shot("drop", 5.0, [-3.0, 1.85, Z + 4.6], [-1.85, 2.0, Z], hour=SUN, fov=40, **plain, gain=1.3, cut=False,
       robots=[dict(stands=him, steps=0, fire=[[0, 1.6], [3.2, 1.6], [3.5, 0.8]],
                    left=[[0, *HIPS_L, 1], [3.3, *HIPS_L, 1], [4.0, -0.42, 0.86, -0.12, 1]], right=[[0, *HIPS_R, 1], [3.6, *HIPS_R, 1], [4.3, 0.42, 0.86, -0.12, 1]],
                    free=dict(Head=[[round(k[0] - FALLS, 4), *k[1:]] for k in drop] + [[40, *head]]))],
       cues=[[0.62, "clang", 1.3, [wx, 1.1, wz]], [0.98, "rung", 1.2, [wx, 1.1, wz]], [1.18, "rung", 0.8, [wx, 1.1, wz]], [1.34, "joint", 0.6, [wx, 1.1, wz]], [3.3, "joint", 0.9, [X, 2, Z]], [3.65, "creak", 0.5, [X, 2, Z]]])
f.cut("drop", 0.2, 5.0, 1.3)
# What the head sees of it.
gone = {"Head": [[-9, 0, -5, 0, 0, 0, 0], [60, 0, -5, 0, 0, 0, 0]]}
pat = [0.0, 1.80, -0.02]
f.shot("pov", 5.0, [wx + 0.1, 1.22, Z + 1.75], [[0, X, 2.2, Z], [5.0, X, 2.2, Z]], hour=SUN, fov=66, roll=[[0, 62], [2, 62], [5, 59]], bars=1, corners=0.8, exposure=0.7, gain=1.3,
       robots=[dict(stands=him, steps=0, free=gone, fire=[[0, 0.8], [2.7, 0.8], [2.8, 2.6], [3.6, 1.3]],
                    left=[[0, -0.42, 0.86, -0.12, 1], [0.5, -0.42, 0.86, -0.12, 1], [1.05, -0.12, 1.86, -0.18, 1], [1.3, -0.08, 1.72, -0.12, 1], [1.55, -0.14, 1.90, -0.18, 1], [1.8, -0.06, 1.70, -0.10, 1], [2.3, -0.10, 1.74, -0.10, 1], [3.9, -0.10, 1.74, -0.10, 1], [4.6, -0.42, 0.86, -0.15, 1]],
                    right=[[0, 0.42, 0.86, -0.12, 1], [1.5, 0.42, 0.86, -0.12, 1], [2.05, 0.12, 1.88, -0.15, 1], [2.25, 0.05, 1.71, -0.10, 1], [2.45, 0.14, 1.88, -0.15, 1], [2.7, 0.07, 1.73, -0.10, 1], [3.8, 0.07, 1.73, -0.10, 1], [4.4, 0.42, 0.86, -0.15, 1]],
                    bends=dict(Chest=[[0, 0, 0, 0], [2.7, 0, 0, 0], [2.85, 0.12, 0, 0], [3.8, 0.12, 0, 0], [4.6, -0.22, 0, 0]]))],
       cues=[[0.6, "joint", 0.8, None], [1.3, "rung", 0.35, None], [1.8, "rung", 0.35, None], [2.25, "rung", 0.35, None], [2.7, "rung", 0.4, None], [2.8, "flare", 0.7, None], [4.0, "joint", 0.7, None]])
# He looks for it.
hx, hy, hz = head[0], head[1], head[2]
low = [0, -0.42, 0.05]
f.shot("grope", 5.5, [[0, -4.9, 1.75, Z + 1.9], [5.5, -4.7, 1.72, Z + 1.75]], [[0, -1.9, 1.72, Z + 0.3]], hour=SUN, fov=40, **plain, gain=1.3,
       robots=[dict(stands=him, steps=0, fire=0.9 and [[0, 0.9]],
                    off=[[0, 0, 0, 0], [0.8, *low], [4.3, *low], [5.3, 0, 0, 0]],
                    bends=dict(Chest=[[0, -0.1, 0, 0], [0.8, -1.0, 0, 0], [1.6, -1.0, 0.35, 0], [2.4, -1.0, -0.35, 0], [3.2, -1.05, 0.1, 0], [4.3, -1.05, 0.1, 0], [5.3, 0, 0, 0]]),
                    right=[[0, 0.42, 0.86, -0.12, 1], [0.8, 0.45, 0.36, -0.50, 1], [1.0, 0.45, 0.28, -0.50, 1], [1.25, 0.55, 0.40, -0.35, 1], [1.45, 0.55, 0.28, -0.35, 1], [1.8, 0.35, 0.42, -0.66, 1], [2.0, 0.35, 0.28, -0.66, 1], [4.3, 0.35, 0.28, -0.66, 1], [5.3, 0.42, 0.86, -0.12, 1]],
                    left=[[0, -0.42, 0.86, -0.12, 1], [0.9, -0.45, 0.36, -0.30, 1], [1.2, -0.50, 0.28, -0.25, 1], [1.7, -0.62, 0.40, -0.30, 1], [2.0, -0.62, 0.28, -0.30, 1], [2.5, hx, 0.62, hz + 0.05, 1], [2.8, hx, hy + 0.32, hz + 0.05, 1], [4.2, hx, hy + 0.32, hz + 0.05, 1], [5.2, -0.20, 1.25, -0.42, 1]],
                    free=dict(Head=[[-9, *head], [2.8, *head], [2.95, hx, hy, hz, head[3], head[4], head[5] + 0.12], [3.3, *head], [4.2, *head], [5.2, -0.20, 0.98, -0.50, 0, 0, 0], [60, -0.20, 0.98, -0.50, 0, 0, 0]]))],
       cues=[[1.0, "knock_light", 0.8, [-2.4, 1.1, Z + 0.5]], [1.45, "knock_light", 0.8, [-2.5, 1.1, Z + 0.4]], [2.0, "knock_light", 0.8, [-2.4, 1.1, Z + 0.6]], [2.8, "rung", 1.0, [wx, 1.2, wz]], [4.25, "joint", 0.9, [X, 1.6, Z]]])
# And puts it on.
BACK = [0, 1.505, -0.02, 0, math.pi, 0]
f.shot("back", 4.5, [-2.35, 1.95, Z + 3.1], [X, 2.38, Z], hour=SUN, fov=42, **plain, gain=1.3,
       robots=[dict(stands=him, steps=0, fire=[[0, 0.9], [1.35, 0.9], [1.45, 2.4], [2.2, 1.2], [3.3, 1.2], [3.5, 2.2]],
                    left=[[0, -0.20, 1.25, -0.42, 1], [0.8, -0.14, 1.98, -0.30, 1], [1.3, -0.13, 1.86, -0.10, 1], [1.7, -0.13, 1.86, -0.10, 1], [2.3, *HIPS_L, 1]],
                    right=[[0, 0.42, 0.86, -0.12, 1], [0.8, 0.14, 1.98, -0.30, 1], [1.3, 0.13, 1.86, -0.10, 1], [1.7, 0.13, 1.86, -0.10, 1], [2.3, *HIPS_R, 1], [3.1, *HIPS_R, 1], [3.45, 0.50, 1.35, -0.48, 1], [3.6, 0.50, 1.38, -0.48, 1]],
                    free=dict(Head=[[-9, -0.20, 0.98, -0.50, 0, 2.2, 0], [0, -0.20, 0.98, -0.50, 0, 2.2, 0], [0.8, 0, 1.78, -0.22, 0, 3.0, 0], [1.3, *BACK], [2.4, *BACK], [2.6, 0, 1.505, -0.02, 0, math.pi + 0.5, 0], [2.85, 0, 1.505, -0.02, 0, math.pi - 0.5, 0], [3.1, *BACK], [60, *BACK]]))],
       cues=[[0.3, "joint", 0.7, None], [1.3, "clang", 0.9, [X, 2.5, Z]], [2.45, "joint", 0.7, None], [2.75, "joint", 0.7, None]])
# He strides off, looking at us.
EDGE = -16.25
off = [[-3, X, Y, -11.6, 0], [0, X, Y, -12.7, 0], [2.9, X, Y, EDGE, 0]]
for i in range(1, 16):
    t = i / 24
    off.append([2.9 + t, X, Y - 4.9 * t * t, EDGE - 0.75 * t, 0])
AWAY = {"Head": [[-9, *BACK], [60, *BACK]]}
f.shot("walk", 5.5, [[0, -2.5, 1.55, -8.9], [2.9, -2.45, 1.6, -9.9], [5.5, -2.45, 1.6, -9.9]], [[0, X, 2.2, -13], [2.9, X, 1.95, -15.6], [5.5, X, 1.75, -16]], hour=SUN, fov=40, **look,
       robots=[dict(stands=off, grounded=False, steps=1.0, free=AWAY, fire=[[0, 2.0]], bends=dict(Chest=[[0, 0.08, 0, 0], [2.9, 0.08, 0, 0], [3.1, -0.3, 0, 0]]),
                    left=[[0, -0.4, 0.8, -0.1, 0], [2.92, -0.4, 0.8, -0.1, 0], [3.1, -0.75, 1.9, -0.1, 1]], right=[[0, 0.4, 0.8, -0.1, 0], [2.92, 0.4, 0.8, -0.1, 0], [3.1, 0.75, 1.95, -0.1, 1]])],
       splashes=[[3.40, X, 0, -16.7, 2.4], [3.46, X - 0.3, 0, -16.9, 2.0], [3.5, X + 0.3, 0, -16.9, 1.6]], cues=[[3.9, "hiss", 1.4, [X, 0, -16.6]], [4.3, "hiss", 0.8, [X, 0, -16.6]]])
name = dict(spaced=0.2, weight=800, colour=[1.0, 0.86, 0.62, 1.0])
f.shot("end", 4.6, [0, 60, -400], [0, 60, -500], hour=23, settle=0.2, fade=1, gain=0, titles=[
    dict(text="HEADSTRONG", **{"from": 0.0}, to=4.4, size=0.16, soft=0.05, grows=0.05, at=[0.5, 0.45], **name),
    dict(text="COMING SOON", **{"from": 1.2}, to=4.4, size=0.045, spaced=0.35, weight=500, soft=0.15, at=[0.5, 0.62], colour=[1, 0.95, 0.88, 0.9]),
    dict(text="(once he is dry)", **{"from": 2.6}, to=4.4, size=0.032, spaced=0.05, weight=400, soft=0.15, at=[0.5, 0.70], colour=[1, 0.95, 0.88, 0.6])])

# ---- music. D minor, 120. Seconds are the film's.
starts, t = {}, 0.0
for c in f.cuts:
    starts[c["shot"]] = t
    t += c["b"] - c["a"]
hit = lambda at, tone=0, loud=1.0: (f.note("boss_taiko", at, tone - 3, loud, level=-3), f.note("dub_boom", at, tone, loud * 0.9, level=-4), f.note("boss_crash", at, 0, loud * 0.7, level=-12))
braam = lambda at, tones, loud=0.95, long=1.2: ([f.note("boss_brass", at, n, loud, 0.25, level=-7, under=0.2, hold=long) for n in tones], f.note("boss_bass", at, tones[0], loud, 0.25, level=-8))
f.chord("boss_choir", 0.4, [0, 3, 7], 0.35, 0.5, level=-13, hold=2.6)
hit(0.8, 0, 0.6)
s = starts["feet"]
for i in range(5):
    f.note("boss_strings", s + i * 0.5, [0, 0, 3, 2, 0][i], 0.5, level=-9)
for key, tones in (("card1", [0, 7, 12]), ("card2", [-4, 3, 8]), ("card3", [-2, 5, 10])):
    hit(starts[key]); braam(starts[key], tones)
for key, base in (("fire", 0), ("fist", -4)):
    s = starts[key]
    for i in range(16):
        f.note("boss_strings", s + i * 0.125, base + [0, 7, 12, 7, 3, 7, 12, 15][i % 8], 0.45 + 0.02 * i, level=-9)
    for i in (0, 3, 6, 8, 11, 14):
        f.note("boss_taiko", s + i * 0.125, 0, 0.55 + 0.02 * i, level=-3)
s = starts["stands"]
end = starts["face"] + FALLS
n = int((end - s) / 0.125)
chords = [(0, [0, 3, 7]), (1, [-4, 3, 8]), (2, [3, 7, 10]), (3, [-2, 2, 5])]
for bar in range(4):
    at = s + bar * 1.75
    tones = chords[bar][1]
    f.chord("boss_choir", at, [x + 12 for x in tones], 0.6 + 0.1 * bar, 0.5, level=-13, hold=1.7)
    braam(at, [tones[0] - 12 + 12, tones[1], tones[2]], 0.7 + 0.08 * bar, 1.5)
    f.note("dub_kick", at, 0, 0.9, level=-2)
for i in range(n):
    at = s + i * 0.125
    tones = chords[min(int(i * 0.125 / 1.75), 3)][1]
    f.note("boss_strings", at, tones[i % 3] + (12 if i % 4 == 2 else 0), 0.45 + 0.4 * i / n, level=-8)
    if i % 2 == 0 or i > n * 0.75:
        f.note("boss_taiko", at, [0, 3, 5, 0][i // 2 % 4], 0.35 + 0.6 * i / n, level=-4)
f.note("dub_riser", end - 3.4, 0, 0.7, level=-7)
# It comes off.
f.note("time_stop", end - 0.02, 0, 0.8, level=-7)
# Back again, as if nothing had happened.
s = starts["back"] + 3.45
hit(s)
s = starts["walk"]
for i in range(24):
    at = s + i * 0.125
    tones = chords[0 if i < 8 else 2 if i < 16 else 3][1]
    f.note("boss_strings", at, tones[i % 3] + (12 if i % 4 == 2 else 0), 0.7, level=-8)
    if i % 2 == 0:
        f.note("boss_taiko", at, [0, 3, 5, 0][i // 2 % 4], 0.7, level=-4)
    if i % 8 == 0:
        braam(at, tones, 0.95, 0.9); f.note("dub_kick", at, 0, 1.0, level=-2); f.chord("boss_choir", at, [x + 12 for x in tones], 0.8, 0.5, level=-13, hold=0.95)
hit(starts["end"]); braam(starts["end"], [0, 7, 12], 1.0, 1.6)
f.note("water_drip", starts["end"] + 2.65, 0, 0.9, level=0)
f.note("water_drip", starts["end"] + 3.3, 3, 0.7, level=0)
music_until = end / 2.0
bars = lambda sec: sec / 2.0
f.ride = [[0, 0.8], [bars(starts["stands"]), 0.85], [bars(end), 1.15], [bars(end) + 0.1, 1.0], [400, 1.0]]
f.done()
