"""The mouth for the bones: a jaw that turns just before the ear, and two corners that can be pulled. How much of a movement each point follows
is from the makers' own shapes; where the jaw turns is not: theirs turns in the middle of the cheek, and the chin slides into the neck.
All base points, the game's axes (x right, y up, ahead -z)."""
import numpy as np, rings
from lids import turned
FLAT = np.array((1., 0, 0)); OPEN = -14.   # degrees: wide for talking; a yawn is about -25
def rigid(A, B):
    ca, cb = A.mean(0), B.mean(0); U, _, V = np.linalg.svd((A - ca).T @ (B - cb)); T = V.T @ np.diag((1, 1, np.sign(np.linalg.det(V.T @ U.T)))) @ U.T; return T, cb - T @ ca
def mouth(b, P, D_open, D_smile):
    """P points at rest, D_open and D_smile the makers' movements for them (mouth-open, mouth-corner-puller)."""
    ids = lambda g: np.unique(np.concatenate([np.array(f) for f in b.faces[g]])); skin = ids("body"); teeth = ids("helper-lower-teeth"); W = {}
    T, o = rigid(P[teeth], P[teeth] + D_open[teeth]); full = P @ T.T + o - P; w = np.clip((D_open * full).sum(1) / np.maximum((full ** 2).sum(1), 1e-10), 0, 1); w[np.linalg.norm(D_open, axis=1) < 1e-5] = 0
    w[teeth] = 1; w[ids("helper-upper-teeth")] = 0
    tongue = ids("helper-tongue"); far = (P[tongue, 2] - P[tongue, 2].min()) / np.ptp(P[tongue, 2]); w[tongue] = 1 - .55 * far * far   # its root stays behind
    W["jaw"] = w
    ear = skin[(np.abs(P[skin, 0]) > np.abs(P[skin, 0][P[skin, 1] > P[b.group("joint-head")].mean(0)[1]]).max() - .008) & (P[skin, 1] > P[b.group("joint-head")].mean(0)[1] - .02)]
    hinge = np.array((0, P[ear, 1].mean() - .020, P[ear, 2].min() - .004))   # 2 cm lower than the joint itself, for a jaw slides ahead as it opens
    # How far inside the mouth: 0 at the lips, 1 from 3 cm behind them. The game makes it darker and redder there.
    faces, maps = b.faces["body"], b.maps["body"]; mid = P[teeth].mean(0); near = np.linalg.norm(P[np.array(faces)].mean(1) - mid, axis=1); lining = np.unique(np.array([faces[k] for k in rings.island(faces, maps, int(near.argmin()))])); deep = np.zeros(len(P)); lip = P[np.r_[teeth, ids("helper-upper-teeth")], 2].min() - .004
    for g in (lining, teeth, ids("helper-upper-teeth"), tongue): deep[g] = np.clip((P[g, 2] - lip) / .030, 0, 1)
    out = dict(inside=deep, lining=lining, hinge=hinge, axis=FLAT, open=OPEN, weights=W, pull={})
    for s, side in (("l", -1), ("r", 1)):
        own = P[:, 0] * side > 0; k = np.where(own)[0]; D = D_smile; top = k[np.argsort(-np.linalg.norm(D[k], axis=1))[:12]]; v = D[top].mean(0); out["pull"][s] = v
        W["corner_" + s] = np.clip(D @ v / (v @ v), 0, 1) * own
    return out
def posed(P, m, jaw=0., smile=0.):
    """jaw 0 to 1, smile 0 to 1, as the game's bones would do it."""
    X = P.copy()
    for s in "lr": X = X + m["pull"][s] * smile * m["weights"]["corner_" + s][:, None]
    return X + (turned(P, m["hinge"], m["axis"], m["open"] * jaw) - P) * m["weights"]["jaw"][:, None]
