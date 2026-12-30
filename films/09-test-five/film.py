"""TEST 5: DO NOT PRESS. The cell of TEST 3 again, a red button, and somebody who holds out for four seconds.
The button opens floor and ceiling behind him, and through them, still, falls the one from TEST 3. The last picture is the first."""
from kit import *

f = Film(__file__, bpm=120)
B = f.beat(1)                       # half a second
O = (-40.0, 60.0, -150.0)
H, X = 3.4, 1.8
W = lambda x, y, z: [round(O[0] + x, 4), round(O[1] + y, 4), round(O[2] + z, 4)]
holes = lambda x, z: [[W(x, 0, z), [0, 1, 0]], [W(x, H, z), [0, -1, 0]]]
LANE, HIS = (0.80, -2.95), (-0.40, -1.5)         # where the one falls, and where the other stands
BACK, UNDER = holes(*LANE), holes(-0.82, HIS[1])
STAND = (0.34, -1.5)
TOP = 1.05                                        # of the button, not pressed
REST = lambda x: [x * 0.40, 0.84, -0.14, 1]


def local(at, turn, p):
    """A place in the room as he has it before him: right, up, back."""
    a = math.radians(turn)
    x, y, z = p[0] - at[0], p[1], p[2] - at[1]
    return [round(x * math.cos(a) - z * math.sin(a), 4), round(y, 4), round(x * math.sin(a) + z * math.cos(a), 4)]


def room(name, seconds, eye, at, robots, presses=(), lamps=(), white=1.0, **k):
    eye = [[t, *W(*p)] for t, *p in (eye if isinstance(eye[0], list) else [[0, *eye]])]
    at = [[t, *W(*p)] for t, *p in (at if isinstance(at[0], list) else [[0, *at]])]
    own = [dict(at=W(x, 3.05, -1.6), colour=[1.0, 0.97, 0.92], range=13, lumens=[[0, 150000 * white]], shadows=i == 0) for i, x in enumerate((-1.1, 1.1))]
    own.append(dict(at=W(-1.3, 2.9, 3.2), colour=[1.0, 0.96, 0.9], range=14, lumens=[[0, 330000 * white]], shadows=True))
    own.append(dict(at=W(1.4, 1.6, 3.4), colour=[0.9, 0.95, 1.0], range=14, lumens=[[0, 170000 * white]]))
    glow, cap = [[-1, 1500]], [[-1, 0]]
    for p in presses:                             # down in a moment, up again, and red all round
        glow += [[p - 0.03, 1500], [p, 60000], [p + 0.35, 1500]]
        cap += [[p - 0.07, 0], [p, -0.04], [p + 0.12, -0.04], [p + 0.25, 0]]
    own.append(dict(at=W(STAND[0], 1.28, STAND[1] + 0.12), colour=[1.0, 0.03, 0.02], range=5, lumens=glow))
    f.shot(name, seconds, eye, at, hour=1.0, day=4, settle=1.5, robots=robots, lamps=[dict(l, at=[[0, *l["at"]]]) for l in own] + list(lamps),
           props=[dict(model="things/test_cell/test_cell.glb", place=[[0, *O, 0, 0, 0, 1]]), dict(model="things/test_button/stand.glb", place=[[0, *W(STAND[0], 0, STAND[1]), 0, 0, 0, 1]]),
                  dict(model="things/test_button/cap.glb", place=[[round(t, 4), *W(STAND[0], 0.965 + y, STAND[1]), 0, 0, 0, 1] for t, y in cap])],
           **{**dict(corners=0.25, exposure=0.5, warmth=0.03), **k})


INK, RED, WHITE = [0.03, 0.035, 0.06, 1], [0.78, 0.03, 0.02, 1], [1, 1, 1, 1]
big = lambda text, a, b, ink=INK, y=0.098: dict(text=text, **{"from": a - 0.02}, to=b, size=0.046, at=[0.5, y], weight=700, spaced=0.12, colour=ink)
small = lambda text, a, b, ink=RED, y=0.142: dict(text=text, **{"from": a - 0.02}, to=b, size=0.036, at=[0.5, y], weight=700, spaced=0.10, colour=ink)
robot = lambda path, **k: dict(stands=[[round(t, 4), *W(x, y, z), d] for t, x, y, z, d in path], **{"steps": 0, "fire": 1.6, **k})
click = lambda t, g=1.0: [[t, "knock_heavy", 0.7 * g, None], [t, "joint", 1.0 * g, None]]

# ---- falling: one way down without end, of which he is in the room a piece at a time
FAST = 3.4                                        # once round in a second


def fall(events, start, until, y0, v0=0.0):
    """events: [(second, open?)], in order. Gives his height at every picture, and when he lands: [(t, y or None if he stands)], [t]."""
    out, lands = [], []
    n, dt = 24 * 10, 1 / 240
    y, v, t, is_open = y0, v0, start, False
    k = 0
    events = list(events)
    while t < until:
        while events and events[0][0] <= t + 1e-6:
            is_open = events.pop(0)[1]
            if not is_open:
                y = y % H                         # the piece of him that is in the room
        if k % 10 == 0:
            out.append((round(t, 4), y, is_open))
        if is_open or y > 0:
            v = min(v + 9.8 * dt, FAST) if is_open else v + 9.8 * dt
            y -= v * dt
            if not is_open and y <= 0:
                y, v = 0.0, 0.0
                lands.append(round(t, 4))
        k += 1
        t = start + k * dt
    return out, lands


def fallers(way, x, z, turn, **k):
    """Two that take turns at being him, while he is in the air."""
    two = [[], []]
    for t, y, is_open in way:
        here = {}
        if is_open:
            n = math.ceil((-2.45 - y) / H)
            while y + n * H < H + 0.95:
                here[n % 2] = y + n * H
                n += 1
        elif y > 0:
            here[0] = y
        for i in (0, 1):
            two[i].append([t, x, here.get(i, -50), z, turn])
    return [robot(p, grounded=False, **k) for p in two]


FOLDED = dict(left=[[0, 0.17, 1.22, -0.36, 1]], right=[[0, -0.15, 1.33, -0.40, 1]])
r = random.Random(5)

# ==== 1: a button, and he
T1 = 225
h1 = local(HIS, T1, (STAND[0], 0, STAND[1]))      # the button, from him
PALM, LIFT = 0.98, 0.13                           # the wrist is short of it and over it, so that the fingers are on it
over = lambda up, back=0.0: [h1[0] * PALM, TOP + LIFT + up, h1[2] * PALM + back, 1]
cam1 = local(HIS, T1, (0.0, 1.5, 1.5))
see = lambda t, p, much=1: [t, *p, much]
btn1 = [h1[0], 0.95, h1[2]]
CLOSE, AT1 = [0.02, 1.62, 1.35], [0.02, 1.42, -1.5]
s = 3.0
first = dict(looks=[see(0, cam1), see(0.75, cam1), see(0.95, btn1), see(1.55, btn1), see(1.75, cam1), see(2.35, cam1), see(2.6, [0.9, 2.6, -1.2])],
             left=[[0, *REST(-1)], [2.2, *REST(-1)], [3.0, h1[0] * 0.9, 1.22, h1[2] * 0.62, 1]], right=[[0, *REST(1)]])
room("one", s, [[0, *CLOSE], [s, 0.02, 1.62, 1.15]], AT1, [robot([[0, HIS[0], 0, HIS[1], T1]], **first)], fov=60,
     titles=[big("TEST 5", 0, 1.0, y=0.158), big("SECOND 1", 1.0, 2.0, y=0.158), big("SECOND 2", 2.0, 3.0, y=0.158), small("DO NOT PRESS", 0, s, y=0.206)], cues=[[0.85, "joint", 0.35, None], [1.65, "joint", 0.35, None], [2.45, "joint", 0.35, None]])
# ---- the hand
s = 1.9
P1 = 1.0
creep = [[0, *over(0.30, 0.22)], [0.45, *over(0.17, 0.05)], [0.6, *over(0.17, 0.05)], [0.8, *over(0.20, 0.0)], [0.92, *over(0.26, 0.0)], [P1, *over(0.03)], [P1 + 0.25, *over(0.01)], [s, *over(0.01)]]
room("near", s, [[0, 0.80, 1.44, -0.42], [s, 0.74, 1.40, -0.50]], [0.16, 1.40, -1.5], [robot([[0, HIS[0], 0, HIS[1], T1]], left=creep, right=[[0, *REST(1)]], looks=[see(0, [0.9, 2.6, -1.2]), see(0.55, [0.9, 2.6, -1.2]), see(0.75, btn1)])], presses=[P1], fov=64,
     titles=[big("SECOND 3", 0, P1, y=0.158), big("SECOND 4", P1, s, y=0.158), small("DO NOT PRESS", 0, P1, y=0.206)], cues=click(P1, 1.4) + [[P1 + 0.12, "portal_no", 0.8, None]])

# ==== 2: what it does
T2 = 245
h2 = local(HIS, T2, (STAND[0], 0, STAND[1]))
over2 = lambda up, back=0.0: [h2[0] * PALM, TOP + LIFT + up, h2[2] * PALM + back, 1]
cam2 = local(HIS, T2, (0.0, 1.7, 3.2))
btn2 = [h2[0], 0.95, h2[2]]
lane = lambda y: local(HIS, T2, (LANE[0], y, LANE[1]))
FRONT, AT = [0.35, 1.72, 3.0], [0.14, 1.66, -2]
s = 10.0
SHUT, AGAIN = 4.08, 8.5
way, lands = fall([(0.25, True), (SHUT, False), (AGAIN, True)], 0.25, s + 0.2, H + 0.9, FAST)
LAND = lands[0]
print("lands", lands)
lift_his = [[0, *over2(0.01)], [0.35, *over2(0.01)], [0.8, *REST(-1)], [3.4, *REST(-1)], [3.95, *over2(0.24)], [SHUT, *over2(0.03)], [SHUT + 0.3, *over2(0.02)], [SHUT + 0.9, *REST(-1)], [7.6, *REST(-1)], [8.3, *over2(0.25)], [AGAIN, *over2(0.03)], [s, *over2(0.02)]]
nods = [see(0, btn2), see(0.4, lane(3.0))]
for i in range(4):                                # up, and down with him
    nods += [see(0.62 + i, lane(2.9)), see(1.18 + i, lane(0.5))]
nods = [n for n in nods if n[0] < 2.9] + [see(3.0, cam2), see(3.45, cam2), see(3.7, btn2), see(SHUT + 0.1, btn2), see(LAND + 0.15, lane(1.4)), see(6.6, lane(1.5)), see(6.85, cam2), see(7.65, cam2), see(8.0, lane(1.5)), see(9.0, lane(1.2)), see(9.4, cam2), see(s, cam2)]
presser = lambda left, looks, turn=T2, **k: robot([[0, HIS[0], 0, HIS[1], turn]], left=left, looks=looks, **{"right": [[0, *REST(1)]], **k})
FACE = 200                                        # the way he stands who has landed
to = lambda p, turn=FACE: local(LANE, turn, p)
CH_ = lambda x: [x * 0.52, 2.0, -0.05, 1]
glad = []
for i in range(5):
    glad += [[6.35 + i * 0.25, 0, 0.0 if i % 2 else -0.07, 0]]
landed = robot([[LAND - 0.05, LANE[0], -50, LANE[1], 180], [LAND, LANE[0], 0, LANE[1], 180], [5.5, LANE[0], 0, LANE[1], 180], [5.8, LANE[0], 0, LANE[1], FACE], [AGAIN - 0.03, LANE[0], 0, LANE[1], FACE], [AGAIN, LANE[0], -50, LANE[1], FACE]],
     off=[[LAND, 0, 0, 0], [LAND + 0.10, 0, -0.26, 0], [LAND + 0.45, 0, -0.02, 0], [6.2, 0, 0, 0], *glad, [7.7, 0, 0, 0]],
     left=[[0, *FOLDED["left"][0][1:]], [LAND, *FOLDED["left"][0][1:]], [LAND + 0.12, -0.55, 1.15, -0.25, 1], [LAND + 0.7, -0.45, 0.9, -0.2, 1], [6.0, -0.45, 0.9, -0.2, 1], [6.4, *CH_(-1)], [7.6, *CH_(-1)], [8.3, *REST(-1)]],
     right=[[0, *FOLDED["right"][0][1:]], [LAND, *FOLDED["right"][0][1:]], [LAND + 0.12, 0.55, 1.15, -0.25, 1], [LAND + 0.7, 0.45, 0.9, -0.2, 1], [6.0, 0.45, 0.9, -0.2, 1], [6.4, *CH_(1)], [7.6, *CH_(1)], [8.3, *REST(1)]],
     looks=[see(LAND, [0, 1.6, -2]), see(LAND + 0.5, [0, 1.6, -2]), see(4.95, [0, 0.0, -0.7]), see(5.45, [0, 0.0, -0.7]), see(5.8, [0, 1.6, -2]), see(6.3, [0, 2.2, -2]), see(7.6, [0, 2.0, -2]), see(8.0, to((STAND[0], 1.0, STAND[1]))), see(AGAIN, to((STAND[0], 1.0, STAND[1])))])
rounds = [0.55 + i for i in range(4)]
room("opens", s, FRONT, AT, [presser(lift_his, nods), landed, *fallers(way, *LANE, 180, **FOLDED)], presses=[SHUT, AGAIN], fov=64, portals=[(-9, None), (0.2, BACK), (SHUT, None), (AGAIN, BACK)],
     titles=[big("DAY 31", 0.9, SHUT), big("DAY 32", LAND, AGAIN)], cues=[[0.2, "portal_open", 1.2, None], *[[t, "portal_through", 0.55, None] for t in rounds], *click(SHUT), [SHUT, "portal_no", 0.6, None], [LAND, "clang", 1.3, None], [LAND, "knock_heavy", 1.0, None], *click(AGAIN), [AGAIN, "portal_open", 1.0, None], [AGAIN + 0.12, "portal_through", 1.0, None], [9.1, "portal_through", 0.5, None]])

# ==== 3: and again
s = 8.0
HITS = [float(i) for i in range(8)]
way, lands = fall([(t, i % 2 == 0) for i, t in enumerate(HITS)], 0.0, s + 0.2, 0.0)
print("lands", lands)
slam, bob, sway, other = [[-0.5, *over2(0.4)]], [], [], []
for i in range(-1, 17):
    t, q = i * B, 1 if i % 2 else -1
    bob += [[t, 0.035 * q, -0.10, 0], [t + B / 2, 0, 0.0, 0]]
    sway += [[t, 0.12, 0, 0.13 * q], [t + B / 2, -0.05, 0, 0]]
    other += [[t, 0.62, 2.0, -0.15, 1], [t + B / 2, 0.42, 1.45, -0.35, 1]] if (i // 2) % 2 else [[t, 0.30, 1.0, -0.35, 1], [t + B / 2, 0.5, 1.2, -0.25, 1]]
for t in HITS + [8.0]:
    slam += [[t - 0.12, *over2(0.42)], [t, *over2(0.03)], [t + 0.12, *over2(0.02)], [t + 0.55, *over2(0.45, 0.1)]]
flail = lambda x: [[i * 0.13, x * r.uniform(0.35, 0.8), r.uniform(1.3, 2.1), r.uniform(-0.4, 0.1), 1] for i in range(64)]
kick = lambda: [[i * 0.16, r.uniform(-0.5, 0.7), 0, r.uniform(-0.15, 0.15)] for i in range(52)]
squash = [[-1, 0, 0, 0]]
for t in lands:
    squash += [[t, 0, 0, 0], [t + 0.09, 0, -0.28, 0], [t + 0.4, 0, 0, 0]]
up = []
for t, y, is_open in way:
    up.append([t, LANE[0], 0 if (not is_open and y <= 0) else -50, LANE[1], 180])
upset = lambda x: [[i * B / 2, x * (0.55 if i % 2 else 0.30), 1.75 if i % 2 else 2.0, -0.15, 1] for i in range(36)]
fell = robot(up, off=squash, left=upset(-1), right=upset(1), looks=[[0, *to((HIS[0], 1.5, HIS[1]), 180), 1]])
disco = []
for i, (p, c) in enumerate((((-1.5, 2.9, -0.4), [1.0, 0.05, 0.35]), ((1.5, 2.9, -0.4), [0.05, 0.35, 1.0]), ((-1.4, 2.6, -3.4), [0.15, 1.0, 0.3]), ((1.4, 2.6, -3.4), [1.0, 0.5, 0.05]))):
    ks = []
    for h in range(34):
        on = (h // 2) % 4 == i or h % 8 == 2 * i + 1
        ks += [[round(h * B / 2, 4), 260000 if on else 25000], [round(h * B / 2 + B * 0.42, 4), 110000 if on else 20000]]
    disco.append(dict(at=[[0, *W(*p)]], colour=c, range=10, lumens=ks))
COUNT = [3, 4, 5, 6, 48, 99, 211, 212]
room("again", s, [[0, *FRONT], [s, 0.35, 1.70, 2.8]], [[0, *AT], [s, 0.16, 1.6, -2]], [presser(slam, [see(0, cam2), see(2, cam2), see(2.4, lane(1.4)), see(3.6, lane(1.4)), see(4, cam2), see(s, cam2)], off=bob, right=other, bends=dict(Chest=sway), fire=[[i * B / 2, 3.2 if i % 2 == 0 else 1.0] for i in range(36)]), fell,
     *fallers(way, *LANE, 180, left=flail(-1), right=flail(1), bends=dict(Thigh_L=kick(), Thigh_R=kick()), fire=3.0)], presses=HITS, white=0.16, lamps=disco, fov=64,
     portals=[(-9, None)] + [(t, BACK if i % 2 == 0 else None) for i, t in enumerate(HITS)], titles=[big(f"PRESS {n}", t, t + 1.0, WHITE, y=0.085) for n, t in zip(COUNT, HITS)],
     cues=[c for i, t in enumerate(HITS) for c in click(t, 0.8) + ([[t + 0.08, "portal_through", 0.8, None]] if i % 2 == 0 else [])] + [[t, "clang", 0.9, None] for t in lands], gain=0.8)

# ==== 4: somebody has had enough
s = 8.5
JUST = 4.2
T4, BESIDE = 135, (1.04, -1.5)                      # they come round to the other side of it
way, _ = fall([(JUST, True)], JUST, s + 0.2, 0.0)
way = [(JUST - 0.002, 0.0, False), *way]     # not there before
hb = local(BESIDE, T4, (STAND[0], 0, STAND[1]))
hover = [[0, *over2(0.06)], [0.4, *over2(0.40)], [0.9, *over2(0.34)], [2.5, *over2(0.34)], [3.3, *REST(-1)], [JUST, *REST(-1)]]
theirs = lambda y: local(HIS, T2, (BESIDE[0], y, BESIDE[1]))
stands = [[0, HIS[0], 0, HIS[1], T2], [JUST - 0.03, HIS[0], 0, HIS[1], T2], [JUST, HIS[0], -50, HIS[1], T2]]
guilty = robot(stands, left=hover, right=[[0, *REST(1)]], looks=[see(0, btn2), see(0.5, lane(1.4)), see(1.1, lane(1.4)), see(2.0, theirs(1.6)), see(3.0, theirs(1.6)), see(3.2, cam2), see(3.65, cam2), see(3.85, btn2), see(JUST, btn2)])
panic = lambda x: [[JUST, *REST(x)], [JUST + 0.22, x * 0.45, 2.1, -0.1, 1]] + [[JUST + 0.22 + i * 0.13, x * r.uniform(0.3, 0.75), r.uniform(1.4, 2.1), r.uniform(-0.4, 0.1), 1] for i in range(1, 36)]
nod4 = []
eyes = lambda p: local(BESIDE, T4, p)
i = 0
while JUST + 0.75 + i < 7.2:
    nod4 += [see(JUST + 0.75 + i, eyes((HIS[0], 2.9, HIS[1]))), see(JUST + 1.35 + i, eyes((HIS[0], 0.4, HIS[1])))]
    i += 1
cam4 = eyes((0, 1.7, 3.0))
walker = robot([[0, LANE[0], 0, LANE[1], 180], [0.8, LANE[0], 0, LANE[1], 180], [1.3, 0.92, 0, -2.6, 195], [2.1, BESIDE[0], 0, BESIDE[1] - 0.05, 160], [2.4, BESIDE[0], 0, BESIDE[1], T4]], steps=0.6,
     off=[[-0.1, 0, -0.1, 0], [0.05, 0, -0.26, 0], [0.5, 0, 0, 0]],
     left=[[0, -0.5, 1.2, -0.2, 1], [0.6, *REST(-1)], [5.6, *REST(-1)], [6.1, 0.17, 1.22, -0.36, 1]],
     right=[[0, 0.5, 1.2, -0.2, 1], [0.6, *REST(1)], [3.3, *REST(1)], [3.9, hb[0] * PALM, TOP + LIFT + 0.24, hb[2] * PALM, 1], [JUST - 0.1, hb[0] * PALM, TOP + LIFT + 0.28, hb[2] * PALM, 1], [JUST, hb[0] * PALM, TOP + LIFT + 0.03, hb[2] * PALM, 1], [JUST + 0.4, hb[0] * PALM, TOP + LIFT + 0.02, hb[2] * PALM, 1], [5.6, *REST(1)], [6.1, -0.15, 1.33, -0.40, 1]],
     looks=[see(0, local(LANE, 180, (HIS[0], 1.5, HIS[1]))), see(1.2, local(LANE, 180, (HIS[0], 1.5, HIS[1]))), see(2.2, eyes((HIS[0], 1.6, HIS[1]))), see(3.0, eyes((HIS[0], 1.6, HIS[1]))), see(3.3, eyes((STAND[0], 0.95, STAND[1]))), see(3.7, eyes((STAND[0], 0.95, STAND[1]))), see(3.95, eyes((HIS[0], 1.6, HIS[1]))), *nod4, see(7.6, cam4), see(s, cam4)])
room("enough", s, [[0, *FRONT], [3.4, 0.35, 1.64, 2.55], [JUST, 0.35, 1.64, 2.55], [JUST + 0.5, *FRONT]], [[0, *AT], [3.4, 0.17, 1.52, -2], [JUST, 0.17, 1.52, -2], [JUST + 0.5, *AT]],
     [guilty, walker, *fallers(way, *HIS, T2, left=panic(-1), right=panic(1), bends=dict(Thigh_L=kick(), Thigh_R=kick()), fire=3.0)], presses=[JUST], fov=64, portals=[(-9, None), (JUST, UNDER)],
     titles=[big("PRESS 213", 0, 3.0), big("DAY 1", JUST + 0.7, s)],
     cues=[[0.0, "clang", 1.0, None], *click(JUST, 1.4), [JUST, "portal_open", 1.2, None], [JUST + 0.12, "portal_through", 1.0, None], *[[JUST + 0.85 + i, "portal_through", 0.6, None] for i in range(4)], [7.5, "joint", 0.4, None]])

# ==== and it begins again
s = 2.0
room("next", s, CLOSE, AT1, [robot([[0, HIS[0], 0, HIS[1], T1]], left=[[0, *REST(-1)]], right=[[0, *REST(1)]], looks=[see(0, btn1), see(1.3, btn1), see(1.55, cam1), see(s, cam1)])], fov=60,
     titles=[big("TEST 6", 0, s, y=0.158), small("DO NOT PRESS", 0.5, s, y=0.206)], cues=[[1.4, "joint", 0.35, None]])

# ---- music: a lift that waits, and a party
at, t = {}, 0.0
for c in f.cuts:
    at[c["shot"]] = t
    t += c["b"] - c["a"]
CH = [([4, 9, 11, 14], 0), ([2, 5, 9, 12], -3), ([2, 7, 9, 13], 2), ([1, 4, 7, 11], -5)]
TUNE = [(0, 16), (1.5, 14), (2, 11), (3.5, 9), (4, 11), (5.5, 14), (6, 16), (8, 18), (9.5, 16), (10, 14), (11.5, 11), (12, 13), (13.5, 16), (14, 13)]


def lift(a, beats, tune=True, loud=1.0):
    for i in range(0, beats, 4):
        tones, bass = CH[(i // 4) % 4]
        for off in (0, 1.5, 3):
            if i + off < beats:
                f.chord("calm_keys", a + (i + off) * B, [x - 12 for x in tones], 0.40 * loud, None, spread=0.006, level=-2)
        for off, tone in ((0, bass), (1.5, bass + 7), (2, bass + 7), (3.5, bass)):
            if i + off < beats:
                f.note("calm_bass", a + (i + off) * B, tone, 0.75 * loud, B * 0.8, level=-3)
    for h in range(beats * 2):
        f.note("dub_hat", a + h * B / 2, 6, 0.20 if h % 2 else 0.11, level=-12)
        if h % 8 in (0, 3, 6):
            f.note("calm_brush", a + h * B / 2, 0, 0.5 * loud, level=2)
    if tune:
        for off in range(0, beats, 16):
            for b, tone in TUNE:
                if off + b < beats:
                    f.note("calm_glass", a + (off + b) * B, tone, 0.62 * loud, level=8)


lift(0.0, 6)                                                      # and holds its breath with him
for i in range(4):
    f.note("dub_hat", at["near"] + i * B / 2, 6, 0.3, level=-8)
lift(at["opens"] + 0.5, 7)                                        # until he lands
for i, tone in enumerate((4, 9, 11, 16)):                         # hurrah
    f.note("calm_glass", at["opens"] + 6.4 + i * 0.09, tone, 0.6, level=8)
f.chord("calm_keys", at["opens"] + 6.4, [-8, -3, 2, 4], 0.5, None, level=-2)
f.note("dub_riser", at["opens"] + AGAIN, -5, 0.35, 1.5, level=-14)
a = at["again"]
for h in range(32):
    f.note("dub_hat" if h % 2 == 0 else "dub_open_hat", a + h * B / 2, 0, 0.35, level=-2)
for b in range(16):
    f.note("dub_kick", a + b * B, 0, 0.9, level=2)
    if b % 2:
        f.note("dub_snare", a + b * B, 0, 0.6, level=-2)
    tones, bass = CH[(b // 4) % 4]
    f.note("boss_bass", a + b * B, bass, 0.7, B * 0.4, level=-1); f.note("boss_bass", a + (b + 0.5) * B, bass + 12, 0.6, B * 0.4, level=-1)
    f.chord("boss_strings", a + (b + 0.5) * B, tones, 0.5, 0.12, level=-4)
for b, tone in TUNE:
    f.note("dub_lead", a + b * B, tone, 0.6, B * 0.8, level=-4)
a = at["enough"]                                                  # nothing at all, but for one low note
f.note("calm_bass", a + 2.2, -5, 0.6, 1.6, level=-3)
lift(a + JUST + 0.3, 8)
lift(at["next"], 3, tune=False)
f.push = 0.9
f.level = -15.0
f.done()
