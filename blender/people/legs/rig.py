"""The bones of the lower half, and which point follows which. Between two bones that bend far lies one that turns half as much:
without it a bent knee pinches like a drinking straw."""
import numpy as np, math
from land import smooth
V = lambda *a: np.array(a, float); unit = lambda a: np.asarray(a, float) / (np.linalg.norm(a) + 1e-12)
HIP = {k: V(k * .088, -.005, .885) for k in (-1, 1)}; KNEE = {k: V(k * .105, .010, .500) for k in (-1, 1)}; ANK = {k: V(k * .110, -.010, .090) for k in (-1, 1)}; TOE = {k: ANK[k] * V(1, 1, 0) + unit(V(k * .16, 1, 0)) * .105 + V(0, 0, .022) for k in (-1, 1)}
S = {-1: "l", 1: "r"}   # looking along +y, right is +x
BONES = [("hips", None, V(0, -.005, .930), V(0, -.005, 1.03))]
for k in (-1, 1):
    n = S[k]; BONES += [(f"thigh_half_{n}", "hips", HIP[k], HIP[k] + V(0, 0, -.08)), (f"thigh_{n}", "hips", HIP[k], KNEE[k]), (f"shin_half_{n}", f"thigh_{n}", KNEE[k], KNEE[k] + V(0, 0, -.08)), (f"shin_{n}", f"thigh_{n}", KNEE[k], ANK[k]), (f"foot_{n}", f"shin_{n}", ANK[k], TOE[k]), (f"toe_{n}", f"foot_{n}", TOE[k], TOE[k] + unit(V(k * .16, 1, 0)) * .08)]
NAMES = [b[0] for b in BONES]; AT = {n: i for i, n in enumerate(NAMES)}
def step3(h, wide):   # h from +wide (above) to -wide (below): above, half, below; they add up to one
    t = np.clip((h / wide + 1) / 2, 0, 1); t = t * t * (3 - 2 * t); a = np.clip(2 * t - 1, 0, 1); c = np.clip(1 - 2 * t, 0, 1); return a, 1 - a - c, c
def weights(P, boots=False):
    W = np.zeros((len(P), len(NAMES))); x, y, z = P.T; wide = .001 + .021 * smooth(.775, .815, z); right = np.clip(x / wide / 2 + .5, 0, 1) if not boots else (x > 0).astype(float)
    for k in (-1, 1):
        n = S[k]; side = right if k > 0 else 1 - right; ax = k * x
        if boots: hip = np.zeros(len(P)); hh = hip; th = hip + 1
        else: h = z - (.872 + .55 * (np.clip(ax, 0, .17) - .088) - .30 * np.clip(-.02 - y, 0, .12)); hip, hh, th = step3(h, .075 - .02 * smooth(0, .08, y))
        up, half, low = step3(z - KNEE[k][2] - .10 * (y - .010), .070)
        ankle = smooth(.150, .070, z - .35 * (y + .01)) if boots else np.zeros(len(P)); d = unit(V(k * .16, 1, 0)); go = (P - TOE[k]) @ d; toe = smooth(-.022, .022, go) * ankle
        W[:, 0] += side * hip; W[:, AT[f"thigh_half_{n}"]] += side * hh; W[:, AT[f"thigh_{n}"]] += side * th * up; W[:, AT[f"shin_half_{n}"]] += side * th * half; W[:, AT[f"shin_{n}"]] += side * th * low * (1 - ankle); W[:, AT[f"foot_{n}"]] += side * th * low * (ankle - toe); W[:, AT[f"toe_{n}"]] += side * th * low * toe
    order = np.argsort(-W, 1)[:, 4:]; np.put_along_axis(W, order, 0, 1); W[W < .004] = 0; return W / W.sum(1, keepdims=True)
def pose(thigh=(0, 0), out=(0, 0), knee=(0, 0), foot=(0, 0), toe=(0, 0), hips=V(0, 0, 0), lean=0.):   # degrees, (left, right): thigh forward and up, knee back, toes up. 4x4 for each bone: how it moves points from where they rest
    from mathutils import Matrix, Vector
    M = {}; rad = math.radians
    def about(p, parent, R): T = Matrix.Translation(Vector(p)); return parent @ T @ R @ T.inverted()
    M["hips"] = about((0, -.005, .93), Matrix.Translation(Vector(hips)), Matrix.Rotation(rad(-lean), 4, "X"))
    for i, k in enumerate((-1, 1)):
        n = S[k]; Rt = Matrix.Rotation(rad(k * out[i]), 4, "Z") @ Matrix.Rotation(rad(thigh[i]), 4, "X") if thigh[i] > 30 else Matrix.Rotation(rad(thigh[i]), 4, "X") @ Matrix.Rotation(rad(-k * out[i]), 4, "Y"); q = Rt.to_quaternion(); half = q.slerp(Matrix.Identity(4).to_quaternion(), .5).to_matrix().to_4x4()
        M[f"thigh_half_{n}"] = about(HIP[k], M["hips"], half); T = M[f"thigh_{n}"] = about(HIP[k], M["hips"], Rt); M[f"shin_half_{n}"] = about(KNEE[k], T, Matrix.Rotation(rad(-knee[i] / 2), 4, "X")); s = M[f"shin_{n}"] = about(KNEE[k], T, Matrix.Rotation(rad(-knee[i]), 4, "X")); f = M[f"foot_{n}"] = about(ANK[k], s, Matrix.Rotation(rad(foot[i]), 4, "X")); M[f"toe_{n}"] = about(TOE[k], f, Matrix.Rotation(rad(toe[i]), 4, "X"))
    return np.array([np.array(M[n]) for n in NAMES])
def bent(P, W, M): H = np.c_[P, np.ones(len(P))]; return np.einsum("nb,bij,nj->ni", W, M[:, :3, :], H)
POSES = dict(stand=dict(), sit=dict(thigh=(84, 82), out=(7, 9), knee=(80, 86), foot=(4, 4), lean=-6), walk=dict(thigh=(27, -20), knee=(8, 24), foot=(8, -4), toe=(0, 22), lean=2), run=dict(thigh=(62, -24), knee=(88, 38), foot=(-8, -26), toe=(0, 18), lean=8))
