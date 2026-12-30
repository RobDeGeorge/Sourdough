"""FULL MOON. Somebody alone in the wood at night. He is not. And then the bass comes in.
The music is the owner's own dubstep (sound/bench/songs/dubstep.json) from its fourth bar on: the drop falls on DROP."""
from kit import *

SONG = json.loads((Path(__file__).resolve().parents[2] / "sound/bench/songs/dubstep.json").read_text())
f = Film(__file__, bpm=140, size="1280x720")
B = f.beat(1)                    # 0.4286 s
BAR = 4 * B
DROP = 9 * BAR                   # 15.43 s
WX, WY, WZ = -105.9, 8.75, -16.1   # where he dances
FACE = -114.0 + 90               # set below: towards the eye
EX, EY, EZ = -100.8, 9.9, -13.8


def way(fx, fz, tx, tz):
    """Degrees to look from here to there; 0 is -z."""
    return math.degrees(math.atan2(-(tx - fx), -(tz - fz)))


night = dict(hour=22.6, bars=1)
face = way(WX, WZ, EX, EZ)
# ---- alone
lantern = lambda t0, keys: dict(at=[[t0, *k] for k in [keys]] if not isinstance(keys[0], list) else keys, colour=[1.0, 0.55, 0.22], range=16, lumens=[[0, 60000]])
f.shot("walks", 5 * B + 2 * BAR, [[0, -88.5, 9.75, -8.3], [4.8, -92.6, 9.62, -10.3], [5.6, -92.9, 9.6, -10.4]], [[0, -100, 9.5, -13.5], [3.0, -103, 9.3, -12.0], [4.6, -104, 9.4, -19.0], [5.6, -106, 9.4, -17]],
       fov=52, shake=[[0, 0.9], [4.6, 0.7], [5.6, 0.25]], **night, corners=0.7, exposure=1.1,
       fade=[[0, 1], [1.2, 0]],
       lamps=[dict(at=[[0, -89.3, 9.35, -8.9], [4.8, -93.3, 9.2, -10.9], [5.6, -93.6, 9.2, -11.0]], colour=[1.0, 0.55, 0.22], range=15, lumens=[[0, 52000], [0.9, 60000], [1.7, 47000], [2.6, 61000], [3.4, 50000], [4.4, 60000], [5.0, 30000], [5.1, 58000], [5.6, 52000]], shadows=True)],
       titles=[dict(text="FULL MOON", **{"from": 1.2}, to=4.0, size=0.075, spaced=0.35, weight=300, soft=0.6, at=[0.5, 0.5], colour=[0.9, 0.95, 1, 0.9])],
       cues=[[t * 0.62 + 0.3, "step_dirt", 0.5, None] for t in range(8)] + [[5.25, "branch", 1.3, [-108, 9, -20]]], gain=1.3)
# A pair of eyes that was not there.
f.shot("eyes", 2 * BAR + 3 * B, [[0, -92.9, 9.6, -10.4], [4.7, -93.3, 9.6, -10.6]], [[0, -108.5, 9.35, -17.2]], fov=[[0, 40], [4.7, 24]], **night, corners=0.8, exposure=1.2, shake=0.3,
       lamps=[dict(at=[-93.6, 9.0, -11.0], colour=[1.0, 0.55, 0.22], range=15, lumens=[[0, 50000], [1.6, 50000], [1.65, 6000], [1.8, 42000], [2.4, 40000], [2.45, 3000], [2.6, 26000], [3.1, 22000], [3.16, 0], [4.7, 0]])],
       wolf=[[-9, None], [1.7, dict(at=[-108.3, 8.5, -17.2], faces=way(-108.3, -17.2, -93, -10.5))]],
       cues=[[2.0, "wolf_breath", 0.9, [-108, 9.6, -17]], [3.3, "growl", 1.3, [-108, 9.6, -17]]], gain=1.4)
# Nearer.
f.shot("near", 2 * BAR, [[0, -97.6, 9.7, -12.6], [3.4, -97.3, 9.7, -12.4]], [[0, -104, 9.9, -15.3]], fov=[[0, 44], [3.4, 38]], **night, corners=0.85, exposure=1.3, shake=[[0, 0.5], [3.4, 1.2]],
       lamps=[dict(at=[-98.2, 8.9, -12.9], colour=[1.0, 0.45, 0.16], range=12, lumens=[[0, 0], [0.5, 0], [0.55, 16000], [0.62, 0], [1.3, 0], [1.35, 20000], [1.45, 2000], [1.5, 16000], [1.62, 0], [2.4, 0], [2.42, 26000], [2.6, 0], [3.4, 0]])],
       prowls=[dict(**{"from": -9}, to=99, path=[[0, -106.3, 8.7, -16.2], [3.4, -100.3, 8.85, -13.7]], gait="stalk")],
       cues=[[0.2, "wolf_step", 1.0, [-105, 9, -15]], [0.9, "wolf_step", 1.1, [-104, 9, -15]], [1.6, "wolf_step", 1.2, [-103, 9, -15]], [2.2, "wolf_step", 1.3, [-102, 9, -14]], [2.5, "growl", 1.8, [-101, 9.6, -14]]], gain=1.4)
f.black(DROP - f.now)
print("the drop at", f.now)

# ---- not alone
def lights(seconds, off=0):
    """Red, blue, green and gold by turns on the beat, from both sides and from behind."""
    out = []
    spots = [([WX + 2.6, WY + 3.2, WZ - 1.6], [1.0, 0.05, 0.25]), ([WX + 0.6, WY + 3.2, WZ + 3.6], [0.05, 0.35, 1.0]), ([WX + 1.8, WY + 3.0, WZ + 1.2], [0.1, 1.0, 0.35]), ([WX + 3.6, WY + 2.4, WZ + 0.4], [1.0, 0.5, 0.1])]
    for i, (at, colour) in enumerate(spots):
        ks, n = [], int(seconds / B * 2) + 2
        for h in range(n):
            t = h * B / 2
            on = (h // 2 + off) % 4 == i or (h + off) % 8 == 2 * i + 1
            ks += [[round(t, 4), 1500000 if on else 130000], [round(t + B * 0.42, 4), 650000 if on else 100000]]
        out.append(dict(at=[[0, *at]], colour=colour, range=17, lumens=ks, shadows=i == 0))
    out.append(dict(at=[-101.2, 11.4, -13.4], colour=[1.0, 0.86, 0.75], range=18, lumens=[[0, 700000]]))
    return out


def dance(move, seconds, side=1, late=0.0):
    """One robot's bars: arms, hips, head on the beat."""
    L, R, off, chest, head = [], [], [], [], []
    n = int(seconds / B) + 3
    for i in range(-1, n):
        t = i * B + late
        up = i % 2 == 0
        s = side if up else -side
        h = t + B * 0.5
        if move == "pump":        # both fists to the sky and down again
            for ks, x in ((L, -1), (R, 1)):
                ks += [[t, x * 0.42, 2.02, -0.22, 1], [h, x * 0.52, 1.35, -0.42, 1]]
            off += [[t, 0.0, -0.02, 0], [h, 0.0, -0.17, 0]]
            chest += [[t, 0.12, 0, 0], [h, -0.18, 0, 0]]
            head += [[t, 0.25, 0, 0], [h, -0.4, 0, 0]]
        elif move == "disco":     # one arm to the stars, the other on the hip, and over
            hi, lo = [0.62 * s, 2.05, -0.15, 1], [-0.34 * s, 1.03, -0.02, 1]
            across = [-0.25 * s, 0.95, -0.42, 1]
            (R if s > 0 else L).append([t, *hi]); (L if s > 0 else R).append([t, *lo])
            (R if s > 0 else L).append([h, *across])
            off += [[t, 0.10 * s, -0.03, 0], [h, 0.0, -0.10, 0]]
            chest += [[t, 0, -0.25 * s, 0.16 * s], [h, 0, 0.2 * s, 0]]
            head += [[t, 0.2, -0.5 * s, 0], [h, 0, 0.2 * s, 0]]
        elif move == "robot":     # of course
            L.append([t, -0.45 if s > 0 else -0.62, 1.75 if s > 0 else 1.0, -0.35 if s > 0 else -0.2, 1]); L.append([t + B * 0.8, *L[-1][1:]])
            R.append([t, 0.62 if s > 0 else 0.45, 1.0 if s > 0 else 1.75, -0.2 if s > 0 else -0.35, 1]); R.append([t + B * 0.8, *R[-1][1:]])
            off += [[t, 0.09 * s, -0.09, 0], [t + B * 0.8, 0.09 * s, -0.09, 0]]
            chest += [[t, 0, 0.35 * s, 0], [t + B * 0.8, 0, 0.35 * s, 0]]
            head += [[t, 0, -0.7 * s, 0], [t + B * 0.8, 0, -0.7 * s, 0]]
        elif move == "wave":      # through both arms from one side to the other
            p = 2 * math.pi * i / 4
            for k, tt in ((0, t), (1, h)):
                q = p + k * math.pi / 4
                L.append([tt, -0.80, 1.52 + 0.34 * math.sin(q * 2), -0.12, 1]); R.append([tt, 0.80, 1.52 + 0.34 * math.sin(q * 2 + math.pi), -0.12, 1])
                off.append([tt, 0.08 * math.sin(q * 2 + 1), -0.08, 0]); chest.append([tt, 0, 0, 0.18 * math.sin(q * 2 + 0.7)]); head.append([tt, 0.1, 0, -0.25 * math.sin(q * 2 + 0.7)])
    r = lambda ks: [[round(float(v), 4) for v in k] for k in ks]
    return dict(left=r(L), right=r(R), off=r(off), bends=dict(Chest=r(chest), Head=r(head)))


SPOTS = [(-107.6, -12.7), (-105.2, -18.3), (-109.0, -15.2)]


def crew(move, seconds, turn=0, fire=None):
    out = []
    for i, (x, z) in enumerate(SPOTS):
        d = dance(move, seconds, 1 if i % 2 == 0 else -1, 0.0)
        beat = []
        for k in range(int(seconds / B) + 2):
            beat += [[round(k * B, 4), 3.4], [round(k * B + 0.3, 4), 1.0]]
        out.append(dict(stands=[[0, x, WY + 0.2, z, round(way(x, z, EX, EZ) + turn, 2)]], fire=beat, steps=0, **d))
    return out


def wolf(seconds, kind, x=WX, z=WZ, base=None):
    """He hops, he turns, he works his shoulders: a gait gone to and fro on the spot."""
    base = face if base is None else base
    rounds, faces, lift = [], [], []
    for i in range(-1, int(seconds / B) + 3):
        t, h = i * B, i * B + B / 2
        s = 1 if i % 2 == 0 else -1
        if kind == "hop":
            rounds += [[t, 0.15 if s > 0 else 0.65], [h, 0.4 if s > 0 else 0.9]]
            faces += [[t, base + 28 * s], [h, base + 6 * s]]
            lift += [[t, 0.0], [h, 0.30]]
        elif kind == "spin":
            rounds += [[t, i * 0.5], [h, i * 0.5 + 0.25]]
            faces += [[t, base + i * 90], [h, base + i * 90 + 45]]
            lift += [[t, 0.0], [h, 0.12]]
        else:
            rounds += [[t, 0.02 if s > 0 else 0.5], [h, 0.26 if s > 0 else 0.76]]
            faces += [[t, base + 16 * s], [t + B * 0.7, base + 16 * s]]
            lift += [[t, 0.0], [h, 0.05]]
    # A round never runs backwards over nought.
    return [dict(**{"from": -9}, to=99, path=[[0, x, WY, z]], gait="stalk", rounds=[[round(a, 4), round(b + 4, 4)] for a, b in rounds], faces=[[round(a, 4), round(b, 2)] for a, b in faces], lifted=[[round(a, 4), b] for a, b in lift])]


club = dict(hour=22.6, bars=1, exposure=0.4, colour=1.25, corners=0.45)


def party(name, bars, eye, at, move, kind, fov=42, off=0, **k):
    s = bars * BAR
    f.shot(name, s, eye, at, fov=fov, robots=crew(move, s), prowls=wolf(s, kind), lamps=lights(s, off), gain=0.12, **{**club, **k})


s2 = 2 * BAR
kick = lambda s, much=0.7: [k for i in range(int(s / BAR) + 1) for k in ([i * BAR, much], [i * BAR + 0.25, 0.05], [i * BAR + BAR - 0.02, 0.05])]
party("drop1", 2, [[0, -101.6, 9.9, -14.0], [0.35, -100.6, 9.95, -13.7], [s2, -100.0, 9.9, -13.5]], [[0, WX - 1.0, 9.95, WZ + 0.9]], "pump", "hop", fov=[[0, 30], [0.3, 52], [s2, 48]], shake=kick(s2, 1.4),
      fade=[[0, 0.9], [0.25, 0]], fade_to=[1, 1, 1])
party("drop2", 1, [[0, -103.0, 9.3, -14.6], [BAR, -103.3, 9.5, -15.0]], [[0, WX, 9.85, WZ]], "pump", "hop", fov=50, off=1, shake=kick(BAR))
party("drop3", 1, [[0, -104.8, 10.4, -11.2], [BAR, -104.4, 10.3, -11.8]], [[0, -107.7, 10.0, -12.8]], "disco", "step", fov=44, off=2)
party("drop4", 2, [[0, -101.4, 10.9, -12.4], [s2, -101.0, 9.6, -15.4]], [[0, WX - 0.8, 9.8, WZ + 0.6]], "disco", "step", fov=52, off=3)
party("drop5", 1, [[0, -102.9, 9.7, -14.5], [BAR, -103.2, 9.8, -14.8]], [[0, WX, 9.8, WZ]], "robot", "spin", fov=46, off=0, shake=kick(BAR))
party("drop6", 1, [[0, -100.6, 9.6, -13.7], [BAR, -101.6, 9.7, -14.1]], [[0, WX - 1.0, 9.9, WZ + 0.6]], "robot", "hop", fov=50, off=1)
party("drop7", 2, [[0, -101.6, 9.5, -15.8], [s2, -101.8, 9.7, -12.6]], [[0, WX - 0.9, 9.95, WZ + 0.5]], "wave", "hop", fov=54, off=2, shake=kick(s2, 0.8))
# He sees that somebody has been standing there all along.
stop = 4.6
frozen = [dict(stands=[[0, x, WY + 0.2, z, round(way(x, z, EX, EZ), 2)]], steps=0, fire=[[0, 1.2]],
               left=[[0, -0.80, 1.7, -0.12, 1]] if i != 1 else [[0, -0.62, 2.05, -0.15, 1], [2.9, -0.62, 2.05, -0.15, 1], [3.3, -0.4, 0.8, -0.1, 1]],
               right=[[0, 0.80, 1.4, -0.12, 1]] if i != 1 else [[0, 0.34, 1.03, 0, 1]],
               looks=[[0, x + 3, 9.5, z - 3, 0.8], [0.7, x + 3, 9.5, z - 3, 0.8], [0.95 + 0.2 * i, -100.8, 9.9, -13.8, 1]]) for i, (x, z) in enumerate(SPOTS)]
f.shot("caught", stop, [[0, -100.6, 9.9, -13.7], [stop, -101.2, 9.9, -13.95]], [WX - 0.8, 9.9, WZ + 0.5], fov=[[0, 50], [1.5, 50], [stop, 42]], **{**night, "bars": 1}, exposure=0.5, corners=0.6, gain=1.6,
       robots=frozen, prowls=[dict(**{"from": -9}, to=99, path=[[0, WX, WY, WZ]], gait="stalk", rounds=[[0, 4.2]], faces=[[0, face + 95], [0.8, face + 95], [1.15, face]])],
       lamps=[dict(at=[-101.4, 11.2, -12.6], colour=[1.0, 0.72, 0.45], range=20, lumens=[[0, 3200000]], shadows=True)],
       cues=[[0.15, "portal_no", 0.9, None], [1.2, "joint", 0.9, None], [1.4, "joint", 0.7, None], [3.0, "joint", 0.8, None], [3.35, "snort", 1.2, [WX, 10, WZ]]])
f.shot("credits", 3.6, [0, 60, -400], [0, 60, -500], hour=23, settle=0.2, fade=1, gain=0, titles=[
    dict(text="he only wanted\nto dance", **{"from": 0.25}, to=3.4, size=0.075, spaced=0.05, weight=300, soft=0.3, colour=[0.9, 0.95, 1, 0.95])])

# ---- music
FROM = 192 - f.step(DROP)
t = 0.0
where = {}
for c in f.cuts:
    where[c["shot"]] = t
    t += c["b"] - c["a"]
ends = f.step(where["caught"])
for track in SONG["tracks"]:
    name = track["sound"]
    notes = []
    for n in track["notes"]:
        at = n[0] - FROM
        if at < 0 or at >= ends - 0.01:
            continue
        if at < f.step(DROP) - 0.01 and name not in ("dub_pad", "dub_boom", "dub_riser", "dub_robot"):
            continue
        n = [round(at, 3), *n[1:]]
        if len(n) > 3 and n[0] + n[3] > ends:
            n[3] = round(max(ends - n[0], 0.05), 3)
        notes.append(n)
    if notes:
        f.tracks[(name, "song", 0)] = {**{k: v for k, v in track.items() if k != "notes"}, "notes": notes}
f.note("time_stop", where["caught"], 0, 0.7, level=-8)
for i, at in enumerate((0.0, 2.6, 5.2)):
    f.note("boss_taiko", at, -9, 0.4, level=-6)
f.note("ghost_wail", 3.2, -5, 0.35, level=-16)
f.note("lightning", where["eyes"] + 1.7, -5, 0.45, level=-12)
f.chord("calm_glass", where["credits"] + 0.3, [0, 3, 7, 12], 0.5, None, spread=0.12, level=0)
bar = lambda s: s / BAR
f.ride = [[0, 0.7], [bar(DROP) - 1.5, 0.8], [bar(DROP) - 0.05, 0.5], [bar(DROP), 1.0], [400, 1.0]]
f.push = 1.9
f.level = -14.8
f.done()
