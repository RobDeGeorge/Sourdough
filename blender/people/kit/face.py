"""The face for the bones, for one person: python3 face.py <who> <skin from oneskin.py> <out.npz>   (run in ~/mindtide-work/models/kit)
Bones: jaw, corner_l, corner_r, lid_l, lid_r (upper), low_l, low_r (lower lids), brow_in_l, brow_out_l, brow_in_r, brow_out_r, eye_l, eye_r (these two hold the eyes only, no skin).
When somebody looks about, the lids go along: looking() says how far. In the file, for the points of the skin (same order as P there):
   names, W (points x bones; what is missing to 1 belongs to the head), middle (where each bone turns), turn (degrees about x at full), pull (metres at full; corners),
   ride: how much of the jaw's turn a corner goes along with (the corner's bone hangs on the head and is turned by ride x the jaw's angle about the jaw's middle);
   inside (0 to 1, how deep in the mouth: darker), lining (1 = wet red skin); more_P, more_F, more_W, more_inside, more_kind (0 upper teeth, 1 lower, 2 tongue): the things behind the lips; lash_W for the points of Lashes in the head's file."""
import json, pathlib, sys, types, numpy as np
sys.path[:0] = ["lib", str(pathlib.Path(__file__).resolve().parent)]; sys.dont_write_bytecode = True; sys.modules.setdefault("bpy", types.ModuleType("bpy")); import body, real
from joints import GAME
from lids import lids, turned
from mouth import mouth, posed
import where; from oneskin import glb
NAMES = ["jaw", "corner_l", "corner_r", "lid_l", "lid_r", "low_l", "low_r", "brow_in_l", "brow_out_l", "brow_in_r", "brow_out_r", "eye_l", "eye_r"]; BROWS = 7; U = "expression/units/caucasian/"
def shares(jaw, l, r, ride):
    """Jaw and corners overlap; each point is given away once."""
    c = l + r; k = np.maximum(c, 1); l, r = l / k, r / k; j = np.clip(jaw - ride * (l + r), 0, 1); over = np.maximum(j + l + r, 1); return np.stack([j / over, l / over, r / over], 1)
LOOK = dict(aside=28., up=12., down=25.)   # as far as eyes go by themselves; for more the head turns
def looking(shut, up=0., lid=0.):
    """Turns of the upper and the lower lid, in degrees, for eyes that look so far up (down is minus) and a lid closed so far (0 to 1)."""
    rest = up * (.70 if up < 0 else .55); return float(np.clip(rest + (shut - rest) * lid, shut, 6)), float(np.clip(up * (.28 if up < 0 else .10), -9, 3)) * (1 - lid)
def moved(P, f, W, jaw=0., smile=0., lid=0., look=(0., 0.), brow=(0., 0.)):
    """look: degrees to the person's left and up; brow: inner and outer end, -1 (down) to 1 (up). Eyes themselves: eye()."""
    out = P.copy()
    for i, n in enumerate(NAMES):
        if n[:3] == "eye": continue
        if n == "jaw": to = turned(P, f["middle"][i], f["axis"], f["turn"][i] * jaw)
        elif n[0] == "c": to = turned(P, f["middle"][0], f["axis"], f["turn"][0] * jaw * f["ride"]) + f["pull"][i] * smile
        elif n[0] == "b": to = P + f["pull"][i] * brow["out" in n]
        else: to = turned(P, f["middle"][i], f["axis"], looking(f["turn"][3 + n.endswith("r")], look[1], lid)[n[:3] == "low"])
        out += (to - P) * W[:, i:i + 1]
    return out
def eye(P, f, s, look):
    """The points of one eye, looking to the person's left and up: first up, then round."""
    c = f["middle"][NAMES.index("eye_" + s)]; return turned(turned(P, c, np.array((1., 0, 0)), look[1]), c, np.array((0, 1., 0)), look[0])
def lashes(P, X, W, L):
    """Lashes go with the rim of the upper lid, as one row: at each place across the eye as much as the rim there."""
    out = np.zeros((len(P), len(NAMES)))
    for i, s, side in ((3, "l", -1), (4, "r", 1)):
        c = L[s]["middle"]; w = W[:, i]; k = w > .05; at = np.linspace(-.020, .020, 21); rim = np.array([w[k & (np.abs(X[:, 0] - c[0] - a) < .0016)].max(initial=0) for a in at])
        for _ in range(2): rim = np.convolve(np.pad(rim, 1, mode="edge"), (.25, .5, .25), "valid")
        mine = P[:, 0] * side > 0; out[mine, i] = np.interp(P[mine, 0] - c[0], at, rim)
    return out
def make(who, skin):
    b = body.Base(pathlib.Path("data")); d = np.load(skin); P, S = real.person(b, json.load(open(f"people/{who}.json"))); zero = GAME(np.zeros((1, 3))); move = lambda t: GAME(body.ours(b.slider(U + t))) - zero
    size = np.linalg.norm(S - P, axis=1).max() / np.linalg.norm(move("eye-left-closure") + move("eye-right-closure"), axis=1).max(); shut = GAME(S - P) - zero; P = GAME(P); X = d["P"]; on = lambda v: np.einsum("ij,ij...->i...", d["by"], v[d["of"]])
    P = P + np.median((X - on(P))[X[:, 1] < 1.3], axis=0); m = mouth(b, P, move("mouth-open") * size, move("mouth-corner-puller") * size); L = lids(X, on(shut), {s: glb(HEADS / f"{who}.glb", f"Eye_{k}")[0] for k, s in enumerate("lr")})
    w = m["weights"]; c = w["corner_l"] + w["corner_r"]; ride = float(w["jaw"][c > .85].mean()); base = shares(w["jaw"], w["corner_l"], w["corner_r"], ride); low, brows, pull = [], [], np.zeros((len(NAMES), 3))
    for s, word, side in (("l", "left", -1), ("r", "right", 1)):
        c = L[s]["middle"]; D = on(move(f"eye-{word}-slit") * size); D[(D[:, 1] < 0) | (X[:, 0] * side < 0)] = 0; full = turned(X, c, m["axis"], 11.) - X; low.append(np.clip((D * full).sum(1) / np.maximum((full ** 2).sum(1), 1e-10), 0, 1) * (np.linalg.norm(X - c, axis=1) < .05))
        for k, t in enumerate(("inner-up", "extern-up")): D = on(move(f"eyebrows-{word}-{t}") * size); v = D[np.argsort(-np.linalg.norm(D, axis=1))[:12]].mean(0); brows.append(np.clip(D @ v / (v @ v), 0, 1)); pull[NAMES.index(f"brow_{('in', 'out')[k]}_{s}")] = v * (1, .60)[k]   # the makers' outer end goes so high that the arch is gone
    lid_ = np.c_[L["l"]["upper"], L["r"]["upper"], np.stack(low, 1)]; lid_ /= np.maximum(lid_.sum(1), 1)[:, None]; brow_ = np.stack(brows, 1); free = 1 - lid_.sum(1); brow_ *= np.minimum(1, free / np.maximum(brow_.sum(1), 1e-9))[:, None]
    W = np.c_[on(base), lid_, brow_, np.zeros((len(X), 2))]; W[:, :3] *= np.minimum(1, (1 - W[:, 3:].sum(1)) / np.maximum(W[:, :3].sum(1), 1e-9))[:, None]
    # Four to a point, the head's own share among them.
    W[W < .004] = 0; np.put_along_axis(W, np.argsort(-W, 1)[:, 3:], 0, 1)
    ml, mr, h = L["l"]["middle"], L["r"]["middle"], m["hinge"]; pull[1], pull[2] = m["pull"]["l"], m["pull"]["r"]; turn = np.zeros(len(NAMES)); turn[[0, 3, 4]] = m["open"], L["l"]["shut"], L["r"]["shut"]
    f = dict(names=NAMES, axis=m["axis"], ride=ride, middle=np.stack([h, h, h, ml, mr, ml, mr, ml, ml, mr, mr, ml, mr]), turn=turn, pull=pull)
    li = np.zeros(len(P)); li[m["lining"]] = 1; ids, F, kind = [], [], []
    for k, g in enumerate(("helper-upper-teeth", "helper-lower-teeth", "helper-tongue")): q = np.array(b.faces[g]); F += [q[:, [0, 1, 2]], q[:, [0, 2, 3]]]; kind += [k] * (2 * len(q))
    F = np.concatenate(F); ids = np.unique(F); new = np.full(len(P), -1); new[ids] = np.arange(len(ids)); mw = dict(m, weights={k: on(v) for k, v in w.items()})
    for jaw, smile in ((0, .45), (0, 1), (.4, 0), (1, 0), (.4, .5)): off = np.linalg.norm(moved(X, f, np.c_[W[:, :3], W[:, 3:] * 0], jaw, smile) - posed(X, mw, jaw, smile), axis=1) * 1e3; print(who, "jaw", jaw, "smile", smile, "| off the free movement: middle of what moves %.2f, most %.2f mm" % (np.median(off[W[:, :3].sum(1) > .05]), off.max()))
    print(who, "ride %.2f" % ride, "shares at most", W.sum(1).max().round(3), "bones to a point at most", (W > 1e-4).sum(1).max(), "| triangles behind the lips", len(F))
    lash = glb(where.page(f"{who}.glb"), "Lashes")[0][:240]   # the lower ones after them (lidskin.py) hang on the lower lid
    return dict(f, W=W, lash_W=lashes(lash, X, W, L), inside=on(m["inside"]), lining=(on(li) > .99).astype(float), more_P=P[ids], more_F=new[F], more_W=np.c_[base[ids], np.zeros((len(ids), len(NAMES) - 3))], more_inside=m["inside"][ids], more_kind=kind)
if __name__ == "__main__": np.savez(sys.argv[3], **make(sys.argv[1], sys.argv[2]))
