"""The makers' body put right by measured people (docs/people-facts.md): longer arms, thicker wrists and forearms, longer feet, his knees lower.
person(b, who) gives what body.person gives, same points in the same order, joint cubes moved along; for the new body only. body.person, and so today's kit, is left alone."""
import json, pathlib, numpy as np, body, where
# Meters more: upper arm, forearm, foot from the ankle forward, knee down. Times as thick: wrist, forearm at its thickest.
FIX = dict(mara=dict(upper=.012, fore=.026, foot=.026, knee=.0, wrist=1.15, flesh=1.13), sailor=dict(upper=.012, fore=.025, foot=.026, knee=.0, wrist=1.15, flesh=1.13), fisher=dict(upper=.013, fore=.027, foot=.004, knee=.038, wrist=1.16, flesh=1.20))
unit = lambda v: v / np.linalg.norm(v); step = lambda a, b, x: (lambda t: t * t * (3 - 2 * t))(np.clip((x - a) / (b - a), 0, 1)); _kept = {}
def shares(n):
    if n not in _kept:
        raw = json.load(open(where.weights()))["weights"]; _kept[n] = {}
        for name, rows in raw.items():
            w = np.zeros(n); i = np.array([int(v) for v, _ in rows], int)
            if len(i): w[i] = [x for _, x in rows]
            _kept[n][name] = w
    return _kept[n]
def person(b, who):
    P, *rest = body.person(b, who); f = FIX.get(who["name"].lower())
    if f is None: return (P, *rest)
    P = P.copy(); W = shares(len(P)); total = np.maximum(sum(W.values()), 1e-9); X = P.copy()
    for s in "rl":
        J = lambda j: P[b.group(f"joint-{s}-{j}")].mean(0); has = lambda *names: sum(w for n, w in W.items() if n.endswith("." + s.upper()) and n.startswith(names)) / total
        for j in ("shoulder", "elbow", "hand", "upper-leg", "knee", "ankle"): assert len(b.group(f"joint-{s}-{j}")), j
        S, E, H = J("shoulder"), J("elbow"), J("hand"); u, a = unit(E - S), unit(H - E); lu, la = np.linalg.norm(E - S), np.linalg.norm(H - E)
        low = has("lowerarm", "wrist", "metacarpal", "finger"); arm = np.maximum(has("upperarm"), 0) + low; tu = np.clip((P - S) @ u / lu, 0, 1); tu = np.where(low > .5, np.maximum(tu, step(-.02, .05, (P - E) @ a)), tu); tf = np.clip((P - E) @ a / la, 0, 1)
        # Thicker round the forearm's own middle line, before it is made longer; the hand stays as it is.
        t = (P - E) @ a / la; thick = np.interp(t, (-.05, .12, .30, .55, .85, .97, 1.06, 1.22), (0, .6, 1, .9, 1, 1, .7, 0)); big = np.interp(t, (.30, .85), (f["flesh"], f["wrist"])) - 1; side = (P - E) - ((P - E) @ a)[:, None] * a
        X += side * (big * thick * np.minimum(low, 1))[:, None]
        X += u * (f["upper"] * tu * np.minimum(arm, 1))[:, None] + a * (f["fore"] * tf * np.minimum(low, 1))[:, None]
        A = J("ankle"); foot = has("foot", "toe"); toes = P[(foot > .5)]; ahead = toes[toes[:, 1].argmax()] - A; ahead[2] = 0; far = np.linalg.norm(ahead); ahead /= far
        X += ahead * (f["foot"] * np.clip((P - A) @ ahead / far, 0, 1.05) * np.minimum(foot, 1))[:, None]
        if f["knee"]:
            hip, knee = J("upper-leg"), J("knee"); z = P[:, 2]; leg = np.minimum(has("upperleg", "lowerleg", "foot", "toe"), 1); X[:, 2] -= f["knee"] * leg * np.where(z > knee[2], 1 - step(knee[2] + .02, hip[2] - .04, z), step(A[2] + .03, knee[2] - .02, z))
    return (X, *rest)
