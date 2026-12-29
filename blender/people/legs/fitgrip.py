"""Finds the angles for GRIP and THUMB in barehands.py: closed round a handle SIZE thick whose middle lies at MIDDLE from the wrist
(inwards, up, ahead; where Glove_Grip_* has its own). python3 fitgrip.py [rounds]"""
import sys, pathlib, io, contextlib; import numpy as np
H = pathlib.Path(__file__).resolve().parent; K = pathlib.Path.home() / "mindtide-work/models/kit"; sys.path[:0] = [str(H), str(K / "lib")]
import body, barehands as B
SIZE, MIDDLE = .038, np.array((.003, -.074, .005)); R = SIZE / 2 + .0007; USUAL = np.array((.10, .50, .55)), np.array((1.15, .75, .55)); B.SIDES = B.SIDES[1:]; keep = body.Base(K / "data"); body.Base = lambda _: keep
def look(x):
    B.GRIP = {f: tuple(x[f][:3]) for f in x}; B.THUMB = tuple(x[1][3:6])
    with contextlib.redirect_stdout(io.StringIO()): made = B.hands(K / "data", K / "out/posed.npy", grip=True)
    k, Q, F, _ = made[-1]; whose, wrist, _, part = B.WHOSE[k]; q = Q - wrist; flat = np.stack([-k * q[:, 0] - MIDDLE[0], q[:, 2] - MIDDLE[1]], 1); r = np.linalg.norm(flat, axis=1); lost = {}   # ours: x right, y ahead, z up
    front = q[whose == 2][:, 1][part[whose == 2] > 1].mean()
    for f in x:
        on = whose == f; far = r[on]; p = part[on]; cost = 5 * np.clip(R - far, 0, None).max()
        for j in (1, 2, 3):   # each piece lies along the handle with its inner side
            near_ = np.sort(far[p == j]); cost += np.abs(near_[:max(3, len(near_) * 3 // 10)] - R - .001).mean() * (2 if j == 3 else 1)
        if f == 1: at = np.array((flat[on][p == 3][:, 0].mean(), flat[on][p == 3][:, 1].mean(), q[on][p == 3][:, 1].mean())); cost += .5 * np.linalg.norm(at - np.array(((R + .009) * .90, (R + .009) * .43, front + .019)))
        lost[f] = cost + .003 * np.abs(np.array(x[f][:3]) - USUAL[f > 1]).sum()   # and bends as fingers do
    return lost, made, flat, r, whose, part, q
if __name__ == "__main__":
    x = {f: list(B.GRIP[f]) for f in B.GRIP}; x[1] += list(B.THUMB); rng = np.random.default_rng(1); step = {f: .2 for f in x}
    if len(sys.argv) > 2: B.TILT = float(sys.argv[2])
    best = look(x)[0]
    for n in range(int(sys.argv[1]) if len(sys.argv) > 1 else 150):
        y = {f: [float(np.clip(v + rng.normal() * step[f], *((0, 1.6) if i < 3 else (-1.5, 1.5)))) for i, v in enumerate(x[f])] for f in x}; got = look(y)[0]
        for f in x:
            if got[f] < best[f]: x[f], best[f] = y[f], got[f]
            else: step[f] = max(step[f] * .985, .03)
    print("ends", {f: round(v * 1000, 2) for f, v in best.items()}); print("GRIP = {" + ", ".join(f"{f}: ({', '.join('%.2f' % v for v in x[f][:3])})" for f in sorted(x)) + "}"); print("THUMB = (" + ", ".join("%.2f" % v for v in x[1][3:]) + ")")
    _, made, flat, r, whose, part, q = look(x); print("nearest to the middle, mm:", {f: round(r[(whose == f) & (part > 1)].min() * 1000, 1) for f in x}, "palm", round(r[(part < 1) & (q[:, 2] < -.03)].min() * 1000, 1))
