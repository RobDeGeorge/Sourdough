"""Bare hands from the free base body itself, standing as our clothes were cut (kit/out/posed.npy), the fingers loosely bent.
hands(data, posed) gives for each side (points, quads, light): light is what the skin's own colour is multiplied by."""
import numpy as np
import body
def unit(v): return v / max(np.linalg.norm(v), 1e-9)
def ramp(a, b, x): t = np.clip((x - a) / (b - a), 0, 1); return t * t * (3 - 2 * t)
def turned(P, at, axis, angle):
    """Every point round one line, each by an angle of its own."""
    q = P - at; c, s = np.cos(angle)[:, None], np.sin(angle)[:, None]; return at + q * c + np.cross(axis, q) * s + np.outer(q @ axis, axis) * (1 - c)
CURL = {1: (.04, .12, .16), 2: (.05, .14, .08), 3: (.08, .17, .10), 4: (.12, .21, .12), 5: (.16, .25, .13)}
FAN = {2: -.045, 3: .0, 4: .040, 5: .075}   # they lean towards the middle finger, so that the tips touch
GRIP = {1: (.07, 1.52, .64), 2: (1.17, .58, .45), 3: (1.22, .62, .68), 4: (1.24, .52, .62), 5: (1.02, .52, .42)}   # closed round a handle 38 mm thick, begun by fitgrip.py, evened by eye
THUMB = (.01, 1.39, .27)   # where it points then: to the fingertips, ahead, out of the palm
SIDES = (-1, 6, 5), (1, 12, 11)
TILT = .09   # the closed hand bends in at the wrist, or the knuckles are too far out to reach round
WHOSE = {}   # side -> which finger each point belongs to, and the wrist; for fitgrip.py
def hands(data, posed, grip=False):
    b = body.Base(data); D = np.load(posed); P0, seg = D[:, :3], D[:, 3].astype(int); out = []
    for k, hand, fore in SIDES:
        s = min("lr", key=lambda s: abs(P0[b.group(f"joint-{s}-hand")].mean(0)[0] - k * .42)); P = P0.copy(); J = lambda n: P[b.group(f"joint-{s}-{n}")].mean(0)
        wrist, elbow = J("hand"), J("elbow"); d = unit(wrist - elbow)
        quads = [f for f in b.faces["body"] if all(seg[i] in (hand, fore) for i in f) and all((P[i] - wrist) @ d > -.075 for i in f)]
        used = np.array(sorted({i for f in quads for i in f}))
        joints = {f: [J(f"finger-{f}-{j}") for j in (1, 2, 3, 4)] for f in range(1, 6)}
        across = unit(joints[2][0] - joints[5][0]); along = unit(joints[3][0] - wrist); palm = unit(np.cross(along, across)); palm = palm if (joints[1][3] - joints[3][0]) @ palm > 0 else -palm
        # each point to the finger it is nearest to
        def off(p, js): return min(np.linalg.norm(p - (a + np.clip((p - a) @ (c - a) / ((c - a) @ (c - a)), 0, 1.4 if n == 2 else 1) * (c - a))) for n, (a, c) in enumerate(zip(js, js[1:])))
        whose = np.array([min(range(1, 6), key=lambda f: off(P[i], joints[f])) for i in used]); Q = P[used]
        WHOSE[k] = whose, wrist, used; mid = unit(joints[3][3] - joints[3][0]); mid = unit(mid - palm * (mid @ palm)); ahead = unit(across - mid * (across @ mid)); way_ = 1. if np.cross(mid, ahead) @ palm > 0 else -1.
        part = np.zeros(len(used), int)
        for f, js in joints.items():
            on = whose == f; n0 = P[used][on]
            # the base body spreads its fingers; hanging they lie side by side, and the thumb along the first of them
            if f > 1: flat = unit(js[3] - js[0]); flat = unit(flat - palm * (flat @ palm)); go = np.arctan2(np.cross(flat, mid) @ palm, flat @ mid) + FAN[f] * way_; w = ramp(-.016, .010, (n0 - js[0]) @ flat); near_ = js[0]; ax = palm
            else: flat = unit(js[3] - js[0]); want = unit(mid * THUMB[0] + ahead * THUMB[1] + palm * THUMB[2]) if grip else unit(mid * .93 + ahead * .30 + palm * .22); ax = unit(np.cross(flat, want)); go = (1. if grip else .80) * np.arccos(np.clip(flat @ want, -1, 1)); w = ramp(-.016, .022, (n0 - js[0]) @ flat); near_ = js[0]
            part[on] = sum((P[used][on] - js[j]) @ unit(js[j + 1] - js[j]) > 0 for j in range(3))
            Q[on] = n0 = turned(n0, near_, ax, w * go); js = [turned(np.array([j]), near_, ax, np.array([go]))[0] if i else j for i, j in enumerate(js)]; axis = unit(np.cross(unit(js[3] - js[0]), palm if not grip or f > 1 else unit(mid * .25 - ahead * .90 - palm * .25))); soft = .009 if grip else .006   # the thumb closes over the first finger
            for j in (2, 1, 0):
                way = unit(js[j + 1] - js[j]); w = ramp(-soft, soft, (n0 - js[j]) @ way); Q[on] = turned(Q[on], js[j], axis, w * (GRIP if grip else CURL)[f][j])
        WHOSE[k] += (part,)
        # what moves the thumb spreads over the ball of it and the web, so that nothing tears
        at = {int(i): n for n, i in enumerate(used)}; join = [set() for _ in used]
        for q in quads:
            for a_, c_ in zip(q, q[1:] + q[:1] if isinstance(q, list) else tuple(q[1:]) + tuple(q[:1])): join[at[int(a_)]].add(at[int(c_)]); join[at[int(c_)]].add(at[int(a_)])
        E = np.array([(i, n) for i, o in enumerate(join) for n in o]); many = np.bincount(E[:, 0], minlength=len(used))[:, None]; go = Q - P[used]; far = np.full(len(used), -1.)
        for f, js in joints.items(): on = whose == f; far[on] = (P[used][on] - js[1 if f == 1 else 0]) @ unit(js[2] - js[1 if f == 1 else 0])
        free = ramp(.012, -.006, far)[:, None]
        for _ in range(60): m = np.zeros_like(go); np.add.at(m, E[:, 0], go[E[:, 1]]); go = go * (1 - free * .6) + m / many * free * .6
        Q = P[used] + go
        # the palm towards the leg, the thumb ahead: turned round the arm, more and more below the wrist
        inn = unit(np.array((-k, 0, 0)) - d * (-k * d[0])); now = unit(palm - d * (palm @ d)); turn = np.arctan2(np.cross(now, inn) @ d, now @ inn) * .85
        Q = turned(Q, wrist, d, turn * ramp(-.07, .015, (Q - wrist) @ d))
        if grip: Q = turned(Q, wrist, unit(np.cross(d, inn)), TILT * ramp(-.03, .035, (Q - wrist) @ d))
        at = {int(i): n for n, i in enumerate(used)}; F = np.array([[at[i] for i in f] for f in quads]); near = [set() for _ in used]
        for q in F:
            for a, c in zip(q, np.roll(q, -1)): near[a].add(int(c)); near[c].add(int(a))
        seam = np.abs((Q - wrist) @ d) < .02   # where two pieces of the arm met
        for _ in range(6): Q = np.where(seam[:, None], np.array([Q[i] * .5 + Q[list(n)].mean(0) * .5 for i, n in enumerate(near)]), Q)
        light = np.ones((len(used), 3))
        for f, js in joints.items():
            knuckle = np.max([np.exp(-(np.linalg.norm(P[used] - j, axis=1) / .011) ** 2) for j in js[:3]], axis=0) * ((P[used] - js[1]) @ -palm > -.002); tip = np.exp(-(np.linalg.norm(P[used] - js[3], axis=1) / .010) ** 2)
            light *= 1 - np.outer(knuckle, (.06, .20, .20)); light *= 1 + np.outer(tip, (.10, .02, .02))
        print("HAND", s, len(used), "points", len(F), "quads, turned %.0f deg" % np.degrees(turn), "from", Q.min(0).round(3), "to", Q.max(0).round(3), flush=True); out.append((k, Q, F, light))
    return out
