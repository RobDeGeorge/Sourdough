"""TEST 3 for a phone, upright: 06-test-three staged again in a room of 3.6 metres (its room.py, `narrow`). A white room, two portals, and somebody who does as he is told.
Who falls through the floor comes out of the ceiling: he is there twice or three times, one ceiling apart, and the slabs hide the rest."""
from kit import *

f = Film(__file__, bpm=144)
B = f.beat(1)                       # 0.41667 s
O = (-40.0, 60.0, -150.0)           # the middle of the open side of the room, over the sea
H = 3.4
X = 1.8                             # from the middle to a wall
W = lambda x, y, z: [round(O[0] + x, 4), round(O[1] + y, 4), round(O[2] + z, 4)]
Zr = -2.0
WALLS = [[W(-X, 1.07, Zr), [1, 0, 0]], [W(X, 1.07, Zr), [-1, 0, 0]]]
HOLES = [[W(0, 0, Zr), [0, 1, 0]], [W(0, H, Zr), [0, -1, 0]]]
AWAY = [0, -50, 0, 0, 0, 0]
REST = dict(left=[[0, -0.40, 0.84, -0.14, 1]], right=[[0, 0.40, 0.84, -0.14, 1]])


def room(name, seconds, eye, at, robots, white=1.0, lamps=(), **k):
    eye = [[t, *W(*p)] for t, *p in (eye if isinstance(eye[0], list) else [[0, *eye]])]
    at = [[t, *W(*p)] for t, *p in (at if isinstance(at[0], list) else [[0, *at]])]
    own = [dict(at=W(x, 3.05, z), colour=[1.0, 0.97, 0.92], range=13, lumens=[[0, 150000 * white]], shadows=i == 0) for i, (x, z) in enumerate(((-1.1, -1.6), (1.1, -1.6)))]
    own.append(dict(at=W(-1.3, 2.9, 3.2), colour=[1.0, 0.96, 0.9], range=14, lumens=[[0, 330000 * white]], shadows=True))
    own.append(dict(at=W(1.4, 1.6, 3.4), colour=[0.9, 0.95, 1.0], range=14, lumens=[[0, 170000 * white]]))
    f.shot(name, seconds, eye, at, hour=1.0, day=4, settle=1.5, robots=robots, lamps=[dict(l, at=[[0, *l["at"]]]) for l in own] + list(lamps),
           props=[dict(model="things/test_cell/test_cell.glb", place=[[0, *O, 0, 0, 0, 1]])], **{**dict(corners=0.25, exposure=0.5, warmth=0.03), **k})


def sign(text, a, b, small=None, ink=(0.03, 0.035, 0.06, 1), **k):
    out = [dict(text=text, **{"from": a}, to=b, size=0.046, at=[0.5, 0.098], weight=700, spaced=0.12, colour=list(ink), **k)]
    if small:
        out.append(dict(text=small, **{"from": a + 0.7}, to=b, size=0.024, at=[0.5, 0.134], weight=700, spaced=0.10, colour=[0.72, 0.22, 0.01, 1]))
    return out


robot = lambda path, **k: dict(stands=[[t, *W(x, y, z), d] for t, x, y, z, d in path], **{"grounded": False, "steps": 0, "fire": 1.6, **REST, **k})

# ---- 1: he walks out on one side and in on the other
s = 8 * B
def walk(off):
    return [[t, 0.95 - 1.42 * t + off, 0, Zr, 90] for t in (-2, 0, s, s + 1)]
FRONT, AT, TALL = [0, 1.72, 3.2], [0, 1.66, -2], 64
room("one", s, FRONT, AT, [robot(walk(2 * X * n), steps=0.6) for n in range(3)], fov=TALL, portals=[(-9, WALLS)],
     titles=sign("TEST 1", 0.0, s, "WALK"), cues=[[0.05, "portal_open", 0.6, None], [1.9, "portal_through", 0.8, None]], gain=0.9)
# ---- 2: he meets somebody he likes
s = 16 * B
hello = [[0, 0.40, 0.84, -0.14, 1], [1.2, 0.40, 0.84, -0.14, 1], [1.6, 0.44, 1.95, -0.2, 1], [1.9, 0.72, 1.9, -0.2, 1], [2.2, 0.42, 1.95, -0.2, 1], [2.5, 0.72, 1.9, -0.2, 1], [2.8, 0.42, 1.95, -0.2, 1], [3.4, 0.40, 0.95, -0.2, 1], [4.6, 0.40, 0.95, -0.2, 1], [5.2, 0.16, 1.80, -0.12, 1], [5.5, 0.19, 1.86, -0.10, 1], [5.8, 0.15, 1.80, -0.12, 1], [6.1, 0.19, 1.86, -0.10, 1]]
room("two", s, [[0, 1.74, 1.72, -1.10], [s, 1.62, 1.72, -1.12]], [-X, 1.42, -2.68], [robot([[0, -0.15, 0, -2.38, 90], [3.5, -0.15, 0, -2.38, 90], [3.85, -0.15, 0, -2.38, 268], [4.35, -0.15, 0, -2.38, 268], [4.75, -0.15, 0, -2.38, 90]], right=hello,
     bends=dict(Head=[[0, 0, 0, 0], [0.7, 0.1, 0, 0.18], [1.4, 0.1, 0, 0], [5.0, 0, 0, 0], [5.4, -0.1, 0, 0.2]]))], fov=68, portals=[(-9, WALLS)],
     titles=sign("TEST 2", 0.0, s, "SAY HELLO"), gain=0.8)
# ---- 3: he stands still
s = 13 * B
FALL = 8 * B
drop = lambda up: [[0, 0, up, Zr, 180], [FALL, 0, up, Zr, 180]] + [[FALL + i / 24, 0, up - 4.9 * (i / 24) ** 2, Zr, 180] for i in range(1, 60)]
still = dict(Head=[[0, 0, 0, 0], [3 * B, 0, 0, 0], [3.6 * B, -0.75, 0, 0], [5.2 * B, -0.75, 0, 0], [5.8 * B, 0.05, 0, 0.12], [FALL, 0.05, 0, 0.12], [FALL + 0.2, 0.5, 0, 0]])
up_ = lambda x: [[0, x * 0.40, 0.84, -0.14, 1], [FALL, x * 0.40, 0.84, -0.14, 1], [FALL + 0.25, x * 0.62, 2.0, -0.1, 1]]
room("three", s, [[0, *FRONT], [s, 0, 1.72, 2.9]], AT, [robot(drop(n * H), bends=still, left=up_(-1), right=up_(1)) for n in range(4)], fov=TALL, portals=[(-9, None), (2.4 * B, HOLES)],
     titles=sign("TEST 3", 0.0, s, "STAND STILL"), cues=[[2.4 * B, "portal_open", 1.2, None], [FALL + 0.1, "portal_through", 1.0, None], [FALL + 0.75, "portal_through", 0.7, None], [FALL + 1.05, "portal_through", 0.5, None]], gain=1.0)

# ---- and falls, once round every two beats
ROUND = 2 * B
V = H / ROUND


def falling(seconds, which, late=0.0, **k):
    """One of the two that take turns: his feet go from over the ceiling to under the floor in two rounds."""
    out, top = [], H + 0.9
    n0 = -2
    start = (which + late) * ROUND
    n = n0
    while start + n * 2 * ROUND < seconds + 1:
        a = start + n * 2 * ROUND
        for i in range(9):
            t = i / 8 * 2 * ROUND * 0.9995
            out.append([round(a + t, 5), 0, top - V * t, Zr, k.get("turn", 180)])
        n += 1
    k.pop("turn", None)
    return robot(out, **k)


def pair(seconds, **k):
    return [falling(seconds, 0, **k), falling(seconds, 1, **k)]


falls = dict(portals=[(-9, HOLES)], fov=TALL)
front = (FRONT, AT)
swish = lambda s, g=0.35: [[round(i * ROUND + 0.2, 3), "portal_through", g, None] for i in range(int(s / ROUND))]
# arms and legs everywhere
s = 8 * B
r = random.Random(3)
arm = lambda x: [[i * 0.14, x * r.uniform(0.35, 0.85), r.uniform(1.2, 2.1), r.uniform(-0.5, 0.2), 1] for i in range(40)]
leg = lambda: [[i * 0.17, r.uniform(-0.7, 0.9), 0, r.uniform(-0.2, 0.2)] for i in range(32)]
flail = dict(left=arm(-1), right=arm(1), fire=3.0, bends=dict(Thigh_L=leg(), Thigh_R=leg(), Head=[[i * 0.2, r.uniform(-0.5, 0.6), r.uniform(-0.6, 0.6), 0] for i in range(28)]))
room("minute", s, *front, pair(s, **flail), titles=sign("MINUTE 1", 0, s), cues=swish(s, 0.7), gain=0.9, **falls)
# arms folded
folded = dict(left=[[0, 0.17, 1.22, -0.36, 1]], right=[[0, -0.15, 1.33, -0.40, 1]], bends=dict(Head=[[0, 0, 0, 0.1], [1.0, 0, 0, 0.1], [1.5, -0.1, 0.9, 0], [2.3, -0.1, 0.9, 0], [2.8, 0, 0, 0.1]], Thigh_L=[[0, 0.12, 0, 0]], Foot_R=[[i * B / 2, 0.35 * (i % 2), 0, 0] for i in range(20)]))
room("hour", s, *front, pair(s, **folded), titles=sign("HOUR 2", 0, s), cues=swish(s), gain=0.8, **falls)
# hands behind his head, feet up
lazy = dict(left=[[0, -0.30, 1.70, 0.14, 1]], right=[[0, 0.30, 1.70, 0.14, 1]], turn=130, fire=1.0, bends=dict(Hips=[[0, 0.7, 0, 0]], Head=[[0, 0.25, 0, 0]], Thigh_L=[[0, 0.9, 0, 0]], Thigh_R=[[0, 0.45, 0, 0]], Shin_L=[[0, -0.9, 0, 0]], Shin_R=[[0, -0.3, 0, 0]]))
room("day", s, *front, pair(s, **lazy), titles=sign("DAY 3", 0, s), cues=swish(s), gain=0.8, **falls)
# he has made it his own
s = 16 * B
L, R, chest, head, legs = [], [], [], [], [[], []]
for i in range(-1, 18):
    t, h, q = i * B, i * B + B / 2, 1 if i % 2 else -1
    hi, lo, across = [0.62 * q, 2.05, -0.15, 1], [-0.34 * q, 1.03, -0.02, 1], [-0.25 * q, 0.95, -0.42, 1]
    a, b = (R, L) if q > 0 else (L, R)
    a += [[t, *hi], [h, *across]]; b += [[t, *lo]]
    chest += [[t, 0, -0.25 * q, 0.16 * q], [h, 0, 0.2 * q, 0]]; head += [[t, 0.2, -0.5 * q, 0], [h, 0, 0.2 * q, 0]]
    legs[0].append([t, 0.5 if q > 0 else -0.2, 0, -0.2]); legs[1].append([t, -0.2 if q > 0 else 0.5, 0, 0.2])
disco = []
for i, (p, c) in enumerate((((-1.5, 2.9, -0.6), [1.0, 0.05, 0.35]), ((1.5, 2.9, -0.6), [0.05, 0.35, 1.0]), ((-1.4, 2.6, -3.4), [0.15, 1.0, 0.3]), ((1.4, 2.6, -3.4), [1.0, 0.5, 0.05]))):
    ks = []
    for h in range(34):
        on = (h // 2) % 4 == i or h % 8 == 2 * i + 1
        ks += [[round(h * B / 2, 4), 260000 if on else 9000], [round(h * B / 2 + B * 0.42, 4), 90000 if on else 7000]]
    disco.append(dict(at=[[0, *W(*p)]], colour=c, range=10, lumens=ks))
room("disco", s, [[0, *FRONT], [s, 0, 1.7, 2.3]], front[1], pair(s, left=L, right=R, fire=[[i * B / 2, 3.4 if i % 2 == 0 else 1.0] for i in range(36)], bends=dict(Chest=chest, Head=head, Thigh_L=legs[0], Thigh_R=legs[1])),
     white=0.05, lamps=disco, titles=sign("DAY 9", 0, s, ink=(1, 1, 1, 1)), cues=swish(s), gain=0.8, **falls)

# ---- two come to look: their heads go up and down with him
def nod(seconds, late=0.0):
    ks = []
    i = -1
    while i * ROUND < seconds + 1:
        a = i * ROUND + late
        ks += [[round(a, 3), 0.50], [round(a + ROUND * 0.62, 3), -0.70], [round(a + ROUND * 0.72, 3), -0.70]]
        i += 1
    return ks


def watcher(side, seconds, late, **k):
    turn = 90 * side + 28 * side
    return robot([[0, 1.28 * side, 0, Zr - 0.25, turn]], bends=dict(Head=[[t, a, -0.35 * side, 0] for t, a in nod(seconds, late)]), **k)


lazy2 = {**folded, "bends": dict(Head=[[0, 0, 0, 0.1]])}
s = 12 * B
room("month", s, FRONT, AT, [*pair(s, **lazy2), watcher(-1, s, 0.10), watcher(1, s, 0.14)], titles=sign("DAY 30", 0, s), cues=swish(s), gain=0.8, **falls)

# ---- 4: catching
s = 27 * B
CATCH = 8 * B
gone = lambda t: dict(Head=[[-9, 0, 1.505, -0.02, 0, 0, 0], [t, 0, 1.505, -0.02, 0, 0, 0], [t + 0.001, *AWAY], [99, *AWAY]])
grope = lambda x: [[0, 0.17 if x < 0 else -0.15, 1.22 if x < 0 else 1.33, -0.38, 1], [CATCH, 0.17 if x < 0 else -0.15, 1.22 if x < 0 else 1.33, -0.38, 1], [CATCH + 0.7, x * 0.30, 1.75, -0.2, 1]] + [[CATCH + 0.7 + i * 0.22, x * r.uniform(0.05, 0.3), r.uniform(1.6, 1.95), r.uniform(-0.3, 0.05), 1] for i in range(1, 40)]
# In the hands of the one on the left: his x, and the head in front of him.
hold = lambda t: None
hx, hy, hz = -0.72, 1.30, Zr - 0.05
THROW = 21 * B
held = [[-9, *AWAY], [CATCH - 0.001, *AWAY], [CATCH, hx + 0.5, hy + 0.1, hz + 0, 0, -1.4, 0], [CATCH + 0.15, hx, hy - 0.12, hz, 0, -0.6, 0], [CATCH + 0.5, hx, hy, hz, 0, 0.4, 0], [12 * B, hx, hy, hz, 0, 1.75, 0], [15 * B, hx, hy, hz, 0, 1.75, 0], [16 * B, hx, hy, hz, 0, 3.1, 0], [THROW, hx, hy, hz, 0, 3.1, 0]]
for i in range(1, 60):          # let go over the hole: down, and round and round with the rest of him
    t = i / 24
    x = hx + min(0.72, 1.9 * t)
    y = hy + 1.2 * t - 4.9 * t * t
    held.append([round(THROW + t, 4), x, y, hz, 4 * t, 3.1 + 3 * t, 0])
heads = lambda up: [[t, a, b + 2.55 + (up if t >= THROW else 0), c - Zr, *w] for t, a, b, c, *w in held]
keeper = [robot([[0, 0, -2.55, Zr, 0]], free=dict(Head=heads(0)), fire=0)] + [robot([[0, 0, -2.55, Zr, 0]], free=dict(Head=[[-9, *AWAY], [THROW, *AWAY]] + [k for k in heads(n * H) if k[0] > THROW + 0.04]), fire=0) for n in (1, 2)]
catcher = watcher(-1, s, 0.10)
ks = nod(5.5 * B, 0.10)
look = [k for k in ks if k[0] < 6 * B]
catcher["bends"] = dict(Head=[[t, a, 0.35, 0] for t, a in look] + [[6.6 * B, -0.2, 0.3, 0], [CATCH, -0.35, 0.1, 0], [CATCH + 0.4, -0.55, 0, 0], [15 * B, -0.55, 0, 0], [16 * B, 0.05, -1.05, 0.1], [18.5 * B, 0.05, -1.05, 0.1], [19.2 * B, -0.5, 0, 0], [THROW + 0.5, -0.8, 0, 0], [s, -0.8, 0, 0]])
reach = lambda x: [[0, x * 0.40, 0.84, -0.14, 1], [6 * B, x * 0.40, 0.84, -0.14, 1], [7.2 * B, x * 0.24, 1.42, -0.62, 1], [CATCH, x * 0.17, 1.42, -0.60, 1], [CATCH + 0.15, x * 0.15, 1.18, -0.56, 1], [CATCH + 0.5, x * 0.15, 1.30, -0.54, 1], [THROW - 0.1, x * 0.15, 1.30, -0.54, 1], [THROW + 0.25, x * 0.34, 1.42, -0.66, 1], [THROW + 1.0, x * 0.40, 0.84, -0.14, 1]]
catcher["left"], catcher["right"] = reach(-1), reach(1)
catcher["stands"] = [[0, *W(-1.28, 0, Zr - 0.05), -92]]
other = watcher(1, s, 0.14)
other["bends"] = dict(Head=[[t, a, -0.35, 0] for t, a in nod(7.6 * B, 0.14) if t < CATCH] + [[CATCH + 0.6, 0.0, 0, 0], [12 * B, 0.0, 0, 0], [12.6 * B, 0, -1.05, 0], [15 * B, 0, -1.05, 0], [16 * B, 0, 0, 0], [THROW, 0, 0, 0], [THROW + 0.5, -0.7, 0, 0]])
room("catch", s, [[0, *FRONT], [6 * B, *FRONT], [10 * B, -0.18, 1.66, 2.2], [19 * B, -0.18, 1.66, 2.0], [s, *FRONT]], [[0, *AT], [6 * B, *AT], [10 * B, -0.18, 1.56, -2], [19 * B, -0.18, 1.56, -2], [s, *AT]],
     [*[falling(s, w, left=grope(-1), right=grope(1), fire=1.6, free=gone(CATCH), bends=dict(Thigh_L=[[0, 0.12, 0, 0]])) for w in (0, 1)], catcher, other, *keeper],
     titles=sign("TEST 4", 0, 7 * B, "CATCH"), cues=swish(s) + [[CATCH, "clang", 1.6, None], [CATCH + 0.02, "joint", 1.2, None], [THROW, "whoosh", 0.7, None], [THROW + 0.45, "portal_through", 1.0, None], [THROW + 0.9, "clang", 0.6, None], [THROW + 1.3, "knock_heavy", 0.7, None]], gain=1.0, **falls)
f.shot("name", 12 * B, [0, 60, -400], [0, 60, -500], hour=1, settle=0.2, fade=1, gain=0, titles=[
    dict(text="TEST 5", **{"from": 0.05}, to=12 * B, size=0.075, at=[0.5, 0.45], weight=700, spaced=0.12),
    dict(text="WE NEED ANOTHER\nVOLUNTEER", **{"from": 4 * B}, to=12 * B, size=0.030, at=[0.5, 0.55], weight=400, spaced=0.12, colour=[1.0, 0.62, 0.15, 1])])

# ---- music for a lift. D major, easy.
at, t = {}, 0.0
for c in f.cuts:
    at[c["shot"]] = t
    t += c["b"] - c["a"]
CH = [([4, 9, 11, 14], 0), ([2, 5, 9, 12], -3), ([2, 7, 9, 13], 2), ([1, 4, 7, 11], -5)]     # Dmaj9, Bm-ish, Em, A7
TUNE = [(0, 16), (1.5, 14), (2, 11), (3.5, 9), (4, 11), (5.5, 14), (6, 16), (8, 18), (9.5, 16), (10, 14), (11.5, 11), (12, 13), (13.5, 16), (14, 13)]


def lift(a, beats, loud=1.0, tune=True):
    for i in range(0, beats, 4):
        tones, bass = CH[(i // 4) % 4]
        for off in (0, 1.5, 3):
            if i + off < beats:
                f.chord("calm_keys", a + (i + off) * B, [x - 12 for x in tones], 0.40 * loud, None, spread=0.006, level=-2)
        for off, tone in ((0, bass), (1.5, bass + 7), (2, bass + 7), (3.5, bass)):
            if i + off < beats:
                f.note("calm_bass", a + (i + off) * B, tone, 0.75 * loud, B * 0.8, level=-3)
    for h in range(beats * 2):
        f.note("dub_hat", a + h * B / 2, 6, (0.20 if h % 2 else 0.11) * loud, level=-12)
        if h % 8 in (0, 3, 6):
            f.note("calm_brush", a + h * B / 2, 0, 0.5 * loud, level=2)
    if tune:
        for off in range(0, beats, 16):
            for b, tone in TUNE:
                if off + b < beats:
                    f.note("calm_glass", a + (off + b) * B, tone, 0.62 * loud, level=8)


lift(at["one"], 8 + 16 + 8)                                      # until the floor goes
f.note("dub_riser", at["three"] + 4 * B, -5, 0.35, 4 * B, level=-18)
lift(at["minute"], 24 + 0)
n = 16
for h in range(n * 2):                                            # the disco has a drum of its own
    f.note("dub_hat" if h % 2 == 0 else "dub_open_hat", at["disco"] + h * B / 2, 0, 0.35, level=-2)
for b in range(n):
    f.note("dub_kick", at["disco"] + b * B, 0, 0.9, level=2)
    if b % 2:
        f.note("dub_snare", at["disco"] + b * B, 0, 0.6, level=-2)
    tones, bass = CH[(b // 4) % 4]
    f.note("boss_bass", at["disco"] + b * B, bass, 0.7, B * 0.4, level=-1); f.note("boss_bass", at["disco"] + (b + 0.5) * B, bass + 12, 0.6, B * 0.4, level=-1)
    f.chord("boss_strings", at["disco"] + (b + 0.5) * B, [x for x in tones], 0.5, 0.12, level=-4)
for b, tone in TUNE:
    f.note("dub_lead", at["disco"] + b * B, tone, 0.6, B * 0.8, level=-4)
lift(at["month"], 12 + 8)                                         # stops dead at the clang
f.note("calm_glass", at["catch"] + 16 * B, 13, 0.4, level=8)
lift(at["catch"] + THROW + 1 * B, 5 + 12)
f.chord("calm_keys", at["name"] + 12 * B - 0.9, [-8, -3, 2, 4], 0.4, None, level=-2)
f.push = 0.9
f.level = -16.0
f.done()
