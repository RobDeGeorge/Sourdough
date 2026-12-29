"""How somebody stands, and how cloth lies on them: for every point of the base body, how far a piece of clothing tied to it goes
from where it was cut (tubes and balls: lib/tops.py, legs/bottoms.py) to the real body beneath it, standing at ease.
Ear, shoulder, hip, the back of the kneecap and the front of the ankle lie nearly on one upright line; the arms hang, elbows a little bent."""
import numpy as np, rig, upper, body
from land import smooth
V = lambda *a: np.array(a, float); unit = lambda a: np.asarray(a, float) / (np.linalg.norm(a) + 1e-12)
ARMS_IN = .27   # the game turns the arms in by this about SHOULDER (kit.rs), so they are laid out by as much here
FORTH, ARMS, FEET = .062, (4, 5, 6, 10, 11, 12), (3, 9)
def turn(u, v): u, v = unit(u), unit(v); w = np.cross(u, v); c = u @ v; K = np.array(((0, -w[2], w[1]), (w[2], 0, -w[0]), (-w[1], w[0], 0))); return np.eye(3) + K + K @ K / (1 + c)
def about(k, a): c, s = np.cos(a), np.sin(a); return np.array(((c, 0, k * s), (0, 1, 0), (-k * s, 0, c)))   # z towards k*x
def normals(P, quads):
    n = np.zeros_like(P); f = np.cross(P[quads[:, 2]] - P[quads[:, 0]], P[quads[:, 3]] - P[quads[:, 1]]); [np.add.at(n, quads[:, i], f) for i in range(4)]; return n / np.maximum(np.linalg.norm(n, axis=1, keepdims=True), 1e-12)
class Near:
    """Neighbours over the edges of the skin, to spread and to calm a value."""
    def __init__(s, quads, n): e = np.concatenate([quads[:, [i, (i + 1) % 4]] for i in range(4)]); e = np.unique(np.sort(e, 1), axis=0); e = e[e[:, 0] != e[:, 1]]; s.a, s.b = np.r_[e[:, 0], e[:, 1]], np.r_[e[:, 1], e[:, 0]]; s.many = np.maximum(np.bincount(s.a, minlength=n), 1)
    def mean(s, v): o = np.zeros_like(v); np.add.at(o, s.a, v[s.b]); return o / s.many.reshape(-1, *[1] * (v.ndim - 1))
    def calm(s, v, times, keep=.4):
        for _ in range(times): v = v * keep + s.mean(v) * (1 - keep)
        return v
    def spread(s, v, known, times=60):
        k = known.astype(float); v = np.where(known.reshape(-1, *[1] * (v.ndim - 1)), v, 0.)
        for _ in range(times):
            m, w = s.mean(v), s.mean(k); new = (k == 0) & (w > 0); v[new] = (m[new].T / w[new]).T; k[new] = 1
        return v
def stand(b, P, seg):
    """The own body standing as wanted. Hands and feet go as a whole, with the bone they hang on. Returns points and what turned each."""
    J = lambda n: P[b.group("joint-" + n)].mean(0); S, R = P + V(0, FORTH, 0), np.repeat(np.eye(3)[None], len(P), 0)
    def bone(i, a, z, A, Z, whole=False, whole_turn=None):
        on = seg == i; r = turn(z - a, Z - A) if whole_turn is None else whole_turn; q = (P[on] - a) @ r.T
        if not whole: v = unit(Z - A); q = q + np.outer(q @ v, v) * (np.linalg.norm(Z - A) / np.linalg.norm(z - a) - 1)
        S[on], R[on] = q + A, r; return r
    for at, k in ((1, -1), (7, 1)):
        s = "l" if J("l-knee")[0] * k > 0 else "r"; hip, knee, ank = J(f"{s}-upper-leg") + V(0, FORTH, 0), V(k * .104, .016, .498), rig.ANK[k]; hip = V(k * .094, hip[1], hip[2])
        bone(at, J(f"{s}-upper-leg"), J(f"{s}-knee"), hip, knee); bone(at + 1, J(f"{s}-knee"), J(f"{s}-ankle"), knee, ank); bone(at + 2, J(f"{s}-ankle"), J(f"{s}-foot-1"), ank, rig.TOE[k], True)
        out = about(k, -ARMS_IN); sho = J(f"{s}-shoulder") * V(.95, 1, 1) + V(0, FORTH, -.012); up, fore = out @ unit(V(k * .135, -.045, -.99)), out @ unit(V(k * .035, .235, -.97)); elb = sho + up * .287; wri = elb + fore * .252
        bone(at + 3, J(f"{s}-shoulder"), J(f"{s}-elbow"), sho, elb); r = bone(at + 4, J(f"{s}-elbow"), J(f"{s}-hand"), elb, wri); bone(at + 5, J(f"{s}-hand"), J(f"{s}-finger-3-1"), wri, wri + fore * .09, True)
    return S, R
def gaps(out, n, seg, near, garments):
    """How far cloth stands off the skin as it was cut. garments: (points, rule for z and piece)."""
    s, m = np.zeros(len(out)), np.zeros(len(out)); body_ = np.nonzero(near.many * (np.bincount(near.a, minlength=len(out)) > 0))[0]
    for pts, rule in garments:
        want = body_[rule(out[body_], seg[body_])]; Q = out[want]
        for i in range(0, len(pts), 400):
            p = pts[i:i + 400]; d = ((p[:, None] - Q[None]) ** 2).sum(-1); j = d.argmin(1); ok = d[np.arange(len(p)), j] < .10 ** 2; at = want[j]; g = ((p - out[at]) * n[at]).sum(1); np.add.at(s, at[ok], g[ok]); np.add.at(m, at[ok], 1)
    return near.spread(s / np.maximum(m, 1), m > 0), m > 0
def ease(S, n, seg):
    """How far cloth should stand off the skin: near on shoulders, chest and seat, looser in the small of the back and down the shins."""
    x, y, z = S.T; back = smooth(.2, -.6, n[:, 1]); side = smooth(.5, .9, np.abs(n[:, 0])); e = np.full(len(S), .011); arm = np.isin(seg, ARMS); trunk = seg == 0
    e += trunk * (.013 * back * np.exp(-((z - 1.09) / .085) ** 2) + .008 * side * np.exp(-((z - 1.08) / .10) ** 2) + .003 * smooth(.99, .93, z) + .005 * np.exp(-((z - 1.02) / .06) ** 2))
    e += arm * (.004 + .006 * smooth(1.24, 1.05, z)); legs = ~trunk & ~arm; e += legs * (.002 + .008 * smooth(.62, .42, z) + .010 * smooth(.42, .25, z)); return e
def lay(b, P, seg, out, garments, quads):
    near = Near(quads, len(P)); S, R = stand(b, P, seg); whole = np.isin(seg, ARMS[2::3] + FEET); no, ns = normals(out, quads), normals(P, quads); ns = np.einsum("nij,nj->ni", R, ns)
    g, known = gaps(out, no, seg, near, garments); g = near.calm(np.clip(g, -.03, .10), 3); e = ease(S, ns, seg); low = smooth(.34, .24, out[:, 2]) * (~np.isin(seg, ARMS)); e = e * (1 - low) + g * low
    e[whole] = g[whole] = 0; D = S - out + ns * e[:, None] - no * g[:, None]; calm = near.calm(D, 10); D = np.where(whole[:, None], D, calm)
    # where an arm meets the trunk, and between the legs, two bones pull: there the change is spread over more of the skin
    ring = np.zeros(len(P)); own = P[b.group("body")]
    for n in ("l-shoulder", "r-shoulder"): ring = np.maximum(ring, smooth(.16, .06, np.linalg.norm(P - P[b.group("joint-" + n)].mean(0), axis=1)))
    ring = np.maximum(ring, smooth(.10, .05, np.abs(P[:, 0])) * smooth(.12, .05, np.abs(P[:, 2] - .80))); ring = near.calm(ring, 6)[:, None]; D = D * (1 - ring) + near.calm(D, 45) * ring
    for i in ARMS[2::3] + FEET: D[seg == i] = (S - out)[seg == i]
    return D, S
GARMENTS = lambda c: [(c["Top_Shirt"], lambda q, s: ~np.isin(s, (6, 12, 3, 9)) & ((q[:, 2] > .935) | np.isin(s, (4, 5, 10, 11)))),
                       (np.r_[c["Bottom_Work"], c["Bottom_Work_Cuffs"]], lambda q, s: ~np.isin(s, ARMS + FEET) & (q[:, 2] < 1.0))]
def glb(path):   # the points of every named piece, z up, looking along y
    import json, struct
    d = open(path, "rb").read(); n = struct.unpack("<I", d[12:16])[0]; g = json.loads(d[20:20 + n]); b = d[28 + n:]; out = {}
    for q in g["nodes"]:
        if "mesh" not in q: continue
        a = g["accessors"][g["meshes"][q["mesh"]]["primitives"][0]["attributes"]["POSITION"]]; v = g["bufferViews"][a["bufferView"]]
        p = np.ndarray((a["count"], 3), "<f4", b, v.get("byteOffset", 0) + a.get("byteOffset", 0), (v.get("byteStride", 12), 4)).astype(float); out[q["name"]] = np.c_[p[:, 0], -p[:, 2], p[:, 1]]
    return out
# what the base body's own weight and years leave out: a belly, a seat, a double chin
MORE = {"heavy-male": {"stomach/stomach-pregnant": .55, "torso/measure-waist-circ": .9, "torso/measure-hips-circ": .5, "buttocks/buttocks-volume": .3},
        "heavy-female": {"stomach/stomach-pregnant": .30, "torso/measure-waist-circ": .8, "torso/measure-hips-circ": .9, "buttocks/buttocks-volume": .5},
        "thin": {"torso/measure-waist-circ": -.5, "torso/torso-scale-depth": -.35, "buttocks/buttocks-volume": -.5},
        "old": {"stomach/stomach-pregnant": .22, "torso/measure-waist-circ": .4, "buttocks/buttocks-volume": -.5},
        "strong": {"torso/torso-vshape": .4, "torso/torso-muscle-pectoral": .5, "torso/torso-muscle-dorsi": .4}}
JOINTS = [(n, a) for n, _, a, _ in rig.BONES[:1] + upper.BONES + rig.BONES[1:]]
