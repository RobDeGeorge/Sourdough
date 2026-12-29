"""Bare hands from the free base body itself, standing as our clothes were cut (kit/out/posed.npy), the fingers loosely bent.
hands(data, posed) gives for each side (points, quads, light): light is what the skin's own colour is multiplied by."""
import numpy as np
import body
def unit(v): return v / max(np.linalg.norm(v), 1e-9)
def ramp(a, b, x): t = np.clip((x - a) / (b - a), 0, 1); return t * t * (3 - 2 * t)
def turned(P, at, axis, angle):
    """Every point round one line, each by an angle of its own."""
    q = P - at; c, s = np.cos(angle)[:, None], np.sin(angle)[:, None]; return at + q * c + np.cross(axis, q) * s + np.outer(q @ axis, axis) * (1 - c)
CURL = {1: (.10, .16, .20), 2: (.24, .34, .24), 3: (.30, .40, .28), 4: (.34, .44, .30), 5: (.38, .46, .30)}
def hands(data, posed):
    b = body.Base(data); D = np.load(posed); P0, seg = D[:, :3], D[:, 3].astype(int); out = []
    for k, hand, fore in ((-1, 6, 5), (1, 12, 11)):
        s = min("lr", key=lambda s: abs(P0[b.group(f"joint-{s}-hand")].mean(0)[0] - k * .42)); P = P0.copy(); J = lambda n: P[b.group(f"joint-{s}-{n}")].mean(0)
        wrist, elbow = J("hand"), J("elbow"); d = unit(wrist - elbow)
        quads = [f for f in b.faces["body"] if all(seg[i] in (hand, fore) for i in f) and all((P[i] - wrist) @ d > -.075 for i in f)]
        used = np.array(sorted({i for f in quads for i in f}))
        joints = {f: [J(f"finger-{f}-{j}") for j in (1, 2, 3, 4)] for f in range(1, 6)}
        across = unit(joints[2][0] - joints[5][0]); along = unit(joints[3][0] - wrist); palm = unit(np.cross(along, across)); palm = palm if (joints[1][3] - joints[3][0]) @ palm > 0 else -palm
        # each point to the finger it is nearest to
        def off(p, js): return min(np.linalg.norm(p - (a + np.clip((p - a) @ (c - a) / ((c - a) @ (c - a)), 0, 1.4 if n == 2 else 1) * (c - a))) for n, (a, c) in enumerate(zip(js, js[1:])))
        whose = np.array([min(range(1, 6), key=lambda f: off(P[i], joints[f])) for i in used]); Q = P[used]
        for f, js in joints.items():
            on = whose == f; axis = unit(np.cross(unit(js[3] - js[0]), palm))
            for j in (2, 1, 0):
                way = unit(js[j + 1] - js[j]); w = ramp(-.006, .006, (P[used][on] - js[j]) @ way); Q[on] = turned(Q[on], js[j], axis, w * CURL[f][j])
        # the palm towards the leg, the thumb ahead: turned round the arm, more and more below the wrist
        inn = unit(np.array((-k, 0, 0)) - d * (-k * d[0])); now = unit(palm - d * (palm @ d)); turn = np.arctan2(np.cross(now, inn) @ d, now @ inn) * .85
        Q = turned(Q, wrist, d, turn * ramp(-.07, .015, (Q - wrist) @ d))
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
