"""Faces that move: seven more bones (lips, cheeks, nose, chin, tongue) for the face file of face.py + lidrest.py, and the table of expressions and mouth sounds.
python3 faceposes.py <suit-<who>.npz> <face-<who>.npz> <out face npz> <out table json>   -- docs/people-facts.md, "Moving faces", has the numbers and their sources.
Table: name -> bone -> {shift [x, y, z] m, turn [x, y, z] radians} at full strength, on top of each other: shift and turn about the bone's `middle`. Axes: x right (the person's left is minus... as in the skin: _l is x < 0), y up, ahead -z.
Upper teeth hang on the head, lower teeth on the jaw, the tongue on its own bone, which hangs on the jaw; corners ride on the jaw by `ride`, lips below the opening with it."""
import json, pathlib, sys, numpy as np
sys.path[:0] = [str(pathlib.Path(__file__).resolve().parent)]; sys.dont_write_bytecode = True
from lids import turned
MORE = ["lip_up", "lip_low", "cheek_l", "cheek_r", "nose", "chin", "tongue"]; LIPS_RIDE = {"lip_up": 0., "lip_low": 1., "chin": 1., "tongue": 1.}
def spot(X, c, wide): d = (X - c) / np.array(wide); return np.exp(-.5 * (d * d).sum(1))
def ramp(a, b, x): t = np.clip((x - a) / (b - a), 0, 1); return t * t * (3 - 2 * t)
def brows(X, f, W, names, ahead):
    """The makers' two brow movements leave the middle of the brow behind. Here inner and outer end share it out between them, and the forehead above follows less and less."""
    i = {k: names.index("brow_" + k) for k in ("in_l", "out_l", "in_r", "out_r")}; at = lambda k: X[np.argsort(-f["W"][:, i[k]])[:20]].mean(0); lids = W[:, 3:7].sum(1)
    for s, side in (("l", -1), ("r", 1)):
        a, b = at("in_" + s), at("out_" + s); x = X[:, 0] * side; xa, xb = abs(a[0]), abs(b[0]); t = ramp(xa, xb, x); y = X[:, 1] - (a[1] + (b[1] - a[1]) * np.clip((x - xa) / (xb - xa), 0, 1))
        much = ramp(-.017 - .008 * (1 - ramp(0, xa * 1.6, x)), -.005, y) * (1 - ramp(.008, .038, y)) * ramp(-.004, xa, x) * (1 - ramp(xb, xb + .016, x)) * ahead * (1 - lids); W[:, i["in_" + s]], W[:, i["out_" + s]] = much * (1 - t), much * t
def grow(X, f):
    """Weights for all bones. The new ones take from what the old ones hold there; four to a point with the head."""
    hinge = f["middle"][0]; head = (np.abs(X[:, 0]) < .1) & (X[:, 1] > hinge[1] - .13); front = X[head & (X[:, 1] < hinge[1] + .08), 2].min()   # the tip of the nose, not the toes
    names = [str(n) for n in f["names"]]; W = np.c_[f["W"], np.zeros((len(X), len(MORE)))]; ahead = head & (X[:, 2] < front + .075); mid = np.abs(X[:, 0]) < .002; jaw = f["W"][:, 0]
    low = X[mid & (jaw > .95) & head & (X[:, 2] < front + .05) & (f["inside"] < .05)]; seam = low[np.argmax(low[:, 1])]; top = X[mid & ahead & (jaw < .3) & (X[:, 1] > seam[1] - .003)]; top = top[np.argmin(np.abs(top[:, 1] - seam[1] - .006))]
    half = np.abs(X[np.argsort(-f["W"][:, 1])[:40], 0]).mean(); chin = X[mid & ahead & (X[:, 1] < seam[1] - .018) & (X[:, 1] > seam[1] - .045)]; chin = chin[np.argmin(chin[:, 2])]; nose = X[mid & ahead & (X[:, 1] > seam[1] + .012)]; nose = nose[np.argmin(nose[:, 2])]
    upper = X[:, 1] - seam[1]; below = np.clip(jaw / .9, 0, 1) * (upper < .004); new = {}
    brows(X, f, W, names, ahead); new["lip_up"] = spot(X, (0, seam[1] + .004, top[2]), (.0145, .0065, .02)) * (1 - below); new["lip_low"] = spot(X, (0, seam[1] - .006, top[2]), (.0145, .0075, .02)) * below
    for s, side in (("l", -1), ("r", 1)):
        near = X[(np.abs(X[:, 0] - side * .036) < .003) & (np.abs(X[:, 1] - seam[1] - .034) < .003) & ahead]; c = near[np.argmin(near[:, 2])]; new["cheek_" + s] = spot(X, c, (.012, .011, .02)) * (X[:, 0] * side > 0) * .9
    new["nose"] = np.maximum(spot(X, (-.015, nose[1] - .002, nose[2] + .020), (.006, .008, .012)), spot(X, (.015, nose[1] - .002, nose[2] + .020), (.006, .008, .012))) * .9 + spot(X, (0, nose[1] + .025, nose[2] + .015), (.010, .009, .02)) * .35
    new["chin"] = spot(X, chin, (.013, .010, .02)) * below
    N = np.zeros((len(X), len(MORE))); N[:, :6] = np.stack([new[k] for k in MORE[:6]], 1); N[~ahead] = 0; N[N < .01] = 0; lids = W[:, 3:11].sum(1); s = N.sum(1); N *= np.minimum(1, (1 - lids) / np.maximum(s, 1e-9))[:, None]
    # Jaw and corners keep what the new ones leave. What hangs on a riding bone goes with the jaw all the same.
    left = 1 - N.sum(1); W[:, :3] *= np.minimum(1, left)[:, None]; W[:, 13:] = N; W[:, 13:15] = N[:, :2]
    # Along the lips the corner's pull fades evenly towards the middle, so an open mouth is round and not a box.
    x, tall = np.abs(X[:, 0]), np.exp(-.5 * (upper / .0085) ** 2); band = tall * (1 - ramp(half, half + .007, x)) * ahead * (X[:, 2] < seam[2] + .035); c = np.clip(x / half, 0, 1) ** 2.4; to = np.zeros_like(W); right = X[:, 0] > 0
    low_ = np.clip(jaw / .9, 0, 1); near = np.exp(-.5 * (upper / .0075) ** 2); to[~right, 1], to[right, 2] = c[~right], c[right]; to[:, 13] = (1 - c) * (1 - low_) * near; to[:, 14] = (1 - c) * low_ * near; to[:, 0] = (1 - c) * low_ * (1 - near); W = W * (1 - band[:, None]) + to * band[:, None]
    order = np.argsort(-W, 1); np.put_along_axis(W, order[:, 3:], 0, 1); mids = {"lip_up": top, "lip_low": seam, "nose": nose, "chin": chin}
    for s, side in (("l", -1), ("r", 1)): k = new["cheek_" + s]; mids["cheek_" + s] = (X * k[:, None]).sum(0) / k.sum()
    M = f["more_W"]; M = np.c_[M, np.zeros((len(M), len(MORE)))]; t = np.unique(f["more_F"][f["more_kind"] == 2]); M[t, 13 + 6] = np.clip(M[t, 0], 0, 1); M[t, 0] = 0; root = f["more_P"][t]; mids["tongue"] = root[np.argsort(-root[:, 2])[:8]].mean(0)
    return dict(f, names=np.array(names + MORE), W=W, more_W=M, lash_W=np.c_[f["lash_W"], np.zeros((len(f["lash_W"]), len(MORE)))], middle=np.r_[f["middle"], [mids[k] for k in MORE]], turn=np.r_[f["turn"], np.zeros(len(MORE))], pull=np.r_[f["pull"], np.zeros((len(MORE), 3))], hangs=np.array([-1] * 13 + [-1, 0, -1, -1, -1, 0, 0])), half
mm = lambda *v: [round(x * .001, 5) for x in v]
def both(bone, shift=(0, 0, 0), turn=(0, 0, 0)): return {bone + "_l": dict(shift=mm(-shift[0], *shift[1:]), turn=[turn[0], -turn[1], -turn[2]]), bone + "_r": dict(shift=mm(*shift), turn=list(turn))}
def one(bone, shift=(0, 0, 0), turn=(0, 0, 0)): return {bone: dict(shift=mm(*shift), turn=[float(t) for t in turn])}
R = np.radians
def lid(up=0., low=0.): return {**both("lid", turn=(R(up), 0, 0)), **both("low", turn=(R(low), 0, 0))}   # degrees, plus is up
def table():
    TONGUE = one("tongue", (0, -5., 3.)); J = lambda deg: one("jaw", turn=(-R(deg), 0, 0))
    e = dict(
        smile={**both("corner", (5.4, 6.0, 4.8)), **both("cheek", (2.0, 7.5, -2.2)), **one("lip_up", (0, 2.4, 1.6)), **one("lip_low", (0, 1.0, 1.6)), **lid(-4., 14.), **both("brow_out", (0, -.8, 0)), **one("nose", (0, .8, .4))},
        anger={**both("brow_in", (-4.2, -7.5, -1.6)), **both("brow_out", (-1., -3.0, 0)), **lid(-3.5, 8.), **one("lip_up", (0, -2.2, 1.8)), **one("lip_low", (0, 2.4, 1.8)), **both("corner", (-1.2, -1.6, .4)), **both("cheek", (0, 1.8, 0)), **one("nose", (0, 2.2, 0)), **one("chin", (0, 2.8, -1.2))},
        surprise={**both("brow_in", (0, 6.5, 0)), **both("brow_out", (0, 7.0, 1.5)), **lid(12., -2.), **J(8.), **both("corner", (-2.5, 0, -1.)), **one("lip_up", (0, 1.4, 0)), **one("lip_low", (0, .8, 0)), **TONGUE},
        fear={**both("brow_in", (-2.5, 6.0, 0)), **both("brow_out", (0, 2.2, .5)), **lid(11., 5.), **TONGUE, **J(4.5), **both("corner", (5.0, -2.2, 3.5)), **one("lip_low", (0, -1.0, 1.2)), **one("lip_up", (0, 1.2, 1.))},
        sadness={**both("brow_in", (-2.5, 5.5, 0)), **both("brow_out", (0, -1.8, 0)), **lid(-6.5, 1.), **both("corner", (.8, -4.5, .8)), **one("chin", (0, 3.0, -1.)), **one("lip_low", (0, 1.4, -1.6)), **both("cheek", (0, .8, 0))})
    s = dict(
        closed={**one("lip_up", (0, -.9, .7)), **one("lip_low", (0, 1.2, .7))},
        open={**J(9.5), **one("lip_up", (0, 2.4, .3)), **one("lip_low", (0, .8, 0)), **both("corner", (-1.2, 0, 0)), **TONGUE},
        wide={**J(6.5), **both("corner", (3.2, .6, 2.6)), **one("lip_up", (0, 2.4, .8)), **one("lip_low", (0, .4, .8)), **TONGUE},
        round={**J(5.5), **both("corner", (-9.5, 0, -8.)), **one("lip_up", (0, 2.2, -8.)), **one("lip_low", (0, .6, -8.)), **one("tongue", (0, -3., 6.))},
        teeth_on_lip={**J(.3), **one("lip_up", (0, 5.0, -.8)), **one("lip_low", (0, 2.4, 6.5)), **one("chin", (0, 1.5, 0)), **both("corner", (1.0, 0, .6))})
    return dict(expressions=e, sounds=s)
def play(P, W, f, pose):
    """As the game does it: every point goes the shares of its bones."""
    names = [str(n) for n in f["names"]]; out = P.astype(float).copy(); axis = np.array((1., 0, 0)); j = pose.get("jaw", {}).get("turn", (0, 0, 0))[0]; h = f["middle"][0]; hangs = f["hangs"]
    for i, n in enumerate(names):
        if not W[:, i].any(): continue
        q = pose.get(n, dict(shift=(0, 0, 0), turn=(0, 0, 0))); t = np.array(q["turn"], float); a = np.linalg.norm(t); to = turned(P, f["middle"][i], t / a, np.degrees(a)) if a else P; to = to + np.array(q["shift"])
        if j and n != "jaw": to = turned(to, h, axis, np.degrees(j) * (float(f["ride"]) if n[:6] == "corner" else 1. if hangs[i] == 0 else 0.))
        out += (to - P) * W[:, i:i + 1]
    return out
if __name__ == "__main__":
    d, f = np.load(sys.argv[1]), dict(np.load(sys.argv[2], allow_pickle=True)); g, half = grow(d["P"].astype(float), f); low = d["P"][:, 1] < g["middle"][0, 1] - .16; assert not g["W"][low].any(), "a face bone holds something below the neck"; np.savez(sys.argv[3], **g); t = table(); json.dump(t, open(sys.argv[4], "w"), indent=1); W = g["W"]
    print(sys.argv[3].split("/")[-1], "bones", len(g["names"]), "to a point at most", int((W > 0).sum(1).max()), "shares at most %.3f" % W.sum(1).max(), {k: int((W[:, 13 + i] > .05).sum()) for i, k in enumerate(MORE)})
    rest = (d["P"] * 1.).astype(float)
    for n, q in {**t["expressions"], **t["sounds"]}.items():
        Y = play(rest, W, g, q); m = {s: Y[np.argsort(-W[:, i])[:12]].mean(0) - rest[np.argsort(-W[:, i])[:12]].mean(0) for i, s in ((1, "corner"), (13, "lip_up"), (14, "lip_low"))}; print("  %-13s" % n, {k: (v * 1e3).round(1).tolist() for k, v in m.items()})
