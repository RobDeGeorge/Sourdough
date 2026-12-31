"""What one can change about a face and a body, in words, and the file the game reads it from.
python3 sliders.py <out>: kit.json (names, groups, places) and kit.bin (which points move, and how far).
A slider goes from -1 to 1 and moves several of the base body's targets together, never so far that something breaks."""
import sys, json, gzip, pathlib; H = pathlib.Path(__file__).resolve().parent; sys.path.insert(0, str(H / "lib")); sys.dont_write_bytecode = True
import types, struct; sys.modules.setdefault('bpy', types.ModuleType('bpy'))
import numpy as np, body, where
D = lambda name, a, b=None: (name, a, a if b is None else b)   # a target as in people/*.json; how much at +1, and at -1
FACE = {
 "Head": dict(head_long=[D("head/head-scale-vert", .5)], head_wide=[D("head/head-scale-horiz", .5)], head_deep=[D("head/head-scale-depth", .45)], fullness=[D("head/head-fat", .75, .6)], roundness=[D("head/head-round", .8, 0), D("head/head-rectangular", 0, -.7)], forehead_high=[D("forehead/forehead-scale-vert", .6)], forehead_slope=[D("forehead/forehead-trans", -.7)], temples=[D("forehead/forehead-temple", .7)]),
 "Brow": dict(brow_height=[D("eyebrows/eyebrows-trans-up", 1, 0), D("eyebrows/eyebrows-trans-down", 0, -1)], brow_ridge=[D("eyebrows/eyebrows-trans-forward", .38, 0), D("eyebrows/eyebrows-trans-backward", 0, -.8)], brow_tilt=[D("eyebrows/eyebrows-angle-up", .8, 0), D("eyebrows/eyebrows-angle-down", 0, -.8)]),
 "Eyes": dict(eyes_size=[D("eyes/eye-scale", .6, .5)], eyes_apart=[D("eyes/eye-trans-out", .55, 0), D("eyes/eye-trans-in", 0, -.5)], eyes_height=[D("eyes/eye-trans-up", .4, 0), D("eyes/eye-trans-down", 0, -.4)], eyes_tilt=[D("eyes/eye-corner2", .8)], eyes_open=[D("eyes/eye-height2", .5, .55)], eye_fold=[D("eyes/eye-eyefold-convex", .8, 0), D("eyes/eye-eyefold-concave", 0, -.8)], eye_corner=[D("eyes/eye-epicanthus-in", .9, 0), D("eyes/eye-epicanthus-out", 0, -.6)], eye_bags=[D("eyes/eye-bag", .8)]),
 "Nose": dict(nose_long=[D("nose/nose-scale-vert", .55)], nose_wide=[D("nose/nose-scale-horiz", .6), D("nose/nose-width3", .3)], nose_big=[D("nose/nose-volume", .6), D("nose/nose-scale-depth", .3)], nose_bridge=[D("nose/nose-width1", .7)], nose_hump=[D("nose/nose-hump", .7)], nose_tip=[D("nose/nose-point-up", .7, 0), D("nose/nose-point-down", 0, -.6)], nose_tip_wide=[D("nose/nose-point-width", 1)], nostrils=[D("nose/nose-flaring", .7)]),
 "Cheeks": dict(cheekbones=[D("cheek/cheek-bones", .5, .85)], cheeks_full=[D("cheek/cheek-volume", .8)], cheeks_hollow=[D("cheek/cheek-inner", -.7)]),
 "Mouth": dict(mouth_wide=[D("mouth/mouth-scale-horiz", .6)], mouth_height=[D("mouth/mouth-trans-up", .5, 0), D("mouth/mouth-trans-down", 0, -.5)], lip_upper=[D("mouth/mouth-upperlip-volume", .7), D("mouth/mouth-upperlip-height", .5)], lip_lower=[D("mouth/mouth-lowerlip-volume", .7), D("mouth/mouth-lowerlip-height", .5)], mouth_corners=[D("mouth/mouth-angles", .6)], lip_bow=[D("mouth/mouth-cupidsbow", .8)], mouth_lines=[D("mouth/mouth-laugh-lines", -.8)]),
 "Jaw": dict(jaw_wide=[D("chin/chin-width", .6), D("chin/chin-bones", .5)], jaw_drop=[D("chin/chin-jaw-drop", .6)], chin_long=[D("chin/chin-height", .5)], chin_forward=[D("chin/chin-prominent", .7)], chin_cleft=[D("chin/chin-cleft", .9, 0)], double_chin=[D("neck/neck-double", .8, .4)]),
 "Ears": dict(ears_size=[D("ears/ear-scale", .6)], ears_out=[D("ears/ear-wing", .8)], ear_lobes=[D("ears/ear-lobe", .9)], ears_pointed=[D("ears/ear-shape-pointed", .8, 0), D("ears/ear-shape-round", 0, -.7)]),
 "Uneven": dict(uneven_nose=[D("asym/asym-nose-1-l", .9, 0), D("asym/asym-nose-1-r", 0, -.9)], uneven_mouth=[D("asym/asym-mouth-1-l", .9, 0), D("asym/asym-mouth-1-r", 0, -.9)], uneven_brow=[D("asym/asym-brown-1-l", .9, 0), D("asym/asym-brown-1-r", 0, -.9)]),
 "Body": dict(shoulders=[D("torso/measure-shoulder-dist", .5), D("torso/torso-scale-horiz", .25)], chest=[D("torso/torso-scale-depth", .5)], belly=[D("stomach/stomach-pregnant", .45, 0), D("stomach/stomach-tone", -.6, -.6)], hips=[D("torso/measure-hips-circ", .5)], neck_thick=[D("neck/measure-neck-circ", .6)]),
}
MIRROR = {"eyes": 1, "cheek": 1, "ears": 1}
def move(b, name, much):
    """What `much` of a target does. A name that is itself one end (…-up) is taken as it stands."""
    folder, what = name.rsplit("/", 1); out = np.zeros_like(b.points); many = 0
    for one in ([f"{s}-{what}" for s in "lr"] if folder in MIRROR else [what]):
        stem = b.data / "targets" / folder
        if (stem / f"{one}.target.gz").exists(): out += abs(much) * b.slider(f"{folder}/{one}"); many += 1; continue
        for p, q in body.PAIRS:
            e = one + "-" + (p if much > 0 else q)
            if (stem / f"{e}.target.gz").exists(): out += abs(much) * b.slider(f"{folder}/{e}"); many += 1; break
        else: raise SystemExit(f"no target {name} at {much}")
    return out
def corners():   # sex, age, where from; and build: weighed in the game as body.grown does
    for s in ("male", "female"):
        for g in ("young", "old"):
            for r in ("african", "asian", "caucasian"): yield f"{r}-{s}-{g}", f"macrodetails/{r}-{s}-{g}"
            for m in ("min", "average", "max"):
                for w in ("min", "average", "max"): yield f"{s}-{g}-{m}-{w}", f"macrodetails/universal-{s}-{g}-{m}muscle-{w}weight"
def markers(b):
    """Every joint of the makers is the middle of these points: little cubes in the body, moved by all their targets as the skin is."""
    return {n[6:]: [int(i) for i in b.group(n)] for n in b.faces if n.startswith("joint-")}
def pack(b):
    keep = b.group("body"); eyes = [i for s in "lr" for i in b.group(f"helper-{s}-eye")]; marks = markers(b); keep = np.array(sorted(set(keep) | set(eyes) | {i for m in marks.values() for i in m}))   # the makers' joint markers go along, or a tall body kept the joints of the middle one
    info = dict(kit=1, points=len(b.points), unit=1e-5, sliders=[], corners=[], markers=marks); blob = bytearray()
    def put(d):   # metres, our axes: points as u16, moves as three i16 in hundredths of a millimetre
        d = body.ours(d); q = np.rint(d / 1e-5); on = keep[np.abs(q[keep]).max(1) >= 2]
        big = max(1, int(np.ceil(np.abs(q[on]).max() / 32767))) if len(on) else 1; at = len(blob); blob.extend(on.astype("<u2").tobytes()); blob.extend(np.rint(q[on] / big).astype("<i2").tobytes()); 
        while len(blob) % 4: blob.append(0)
        return dict(at=at, many=int(len(on)), times=big)
    for group, all_ in FACE.items():
        for name, parts in all_.items():
            ends = {}
            for side, k in (("more", 1), ("less", 2)):
                sign = 1 if k == 1 else -1; d = np.zeros_like(b.points); any_ = False
                for p in parts:
                    much = p[1] if k == 1 else (-p[2] if p[1] == p[2] or (p[1] and p[2] > 0) or p[1] < 0 else abs(p[2]))
                    if much: d += move(b, p[0], much); any_ = True
                if any_: ends[side] = put(d)
            info["sliders"].append(dict(name=name, group=group, **ends))
    import stance
    for name, parts in stance.MORE.items(): info["corners"].append(dict(name="more-" + name, **put(sum(move(b, t, m) for t, m in parts.items()))))
    for name, t in corners(): info["corners"].append(dict(name=name, **put(b.slider(t))))
    return info, bytes(blob)
# The clothes as they were cut lay the stance: for the same kit again take wardrobe.glb of 48baa93d, before hems.py and boots.py changed it. Run from ~/mindtide-work/models/kit.
PEOPLE = ("mara", "fisher", "sailor")
EYES_AT, FRONT, NECK = 1.604, .0776, (0., -.014, .0535)   # as in lib/head.py, for which every head was made
def eyes_of(b): return [np.array(b.group(f"helper-{s}-eye")) for s in "lr"]
def stood(b, P):   # where head.py puts somebody: eyes at one height, their front at one depth
    e = np.concatenate(eyes_of(b)); return P + (0, FRONT - P[e][:, 1].max(), EYES_AT - P[e][:, 2].mean())
def neutral(b):
    who = dict(woman=.5, age=30, muscle=.5, weight=.5, tall=172, roots=dict(caucasian=1, african=1, asian=1)); return stood(b, body.person(b, who)[0])
def dressed(b):
    """The body between all others, standing as our clothes were cut: which piece of it each point belongs to, how that piece was turned, and where the point comes to lie."""
    import types; sys.modules.setdefault("bpy", types.ModuleType("bpy")); import rig, upper
    P = neutral(b); P = P + (0, 0, 0); J = lambda n: P[b.group("joint-" + n)].mean(0); bones = [("trunk", J("pelvis"), J("head"), None, None)]
    for k in (-1, 1):   # our left is -x
        s = "l" if J("l-knee")[0] * k > 0 else "r"
        bones += [(f"thigh{k}", J(f"{s}-upper-leg"), J(f"{s}-knee"), rig.HIP[k], rig.KNEE[k]), (f"shin{k}", J(f"{s}-knee"), J(f"{s}-ankle"), rig.KNEE[k], rig.ANK[k]), (f"foot{k}", J(f"{s}-ankle"), J(f"{s}-foot-1"), rig.ANK[k], rig.TOE[k]),
                  (f"upper{k}", J(f"{s}-shoulder"), J(f"{s}-elbow"), upper.SHO[k], upper.ELB[k]), (f"fore{k}", J(f"{s}-elbow"), J(f"{s}-hand"), upper.ELB[k], upper.WRI[k]), (f"hand{k}", J(f"{s}-hand"), J(f"{s}-finger-3-1"), upper.WRI[k], upper.WRI[k] + upper.FORE[k] * .09)]
    turn, out, seg, best = [], P.copy(), np.zeros(len(P), int), np.full(len(P), 9.)
    hip_z = J("l-upper-leg")[2]; sho_x = abs(J("l-shoulder")[0])
    for i, (n, a, z, A, Z) in enumerate(bones):
        d = z - a; t = np.clip((P - a) @ d / (d @ d), 0, 1); far = np.linalg.norm(P - a - t[:, None] * d, axis=1)
        if i == 0: far = far * .45; far[(np.abs(P[:, 0]) > sho_x + .015)] = 8.; far[P[:, 2] < hip_z - .05] = 8.; far[P[:, 2] > J("head")[2] - .02] = 0
        elif n.startswith(("upper", "fore", "hand")): far[np.sign(P[:, 0]) != np.sign(a[0])] = 8.; far[np.abs(P[:, 0]) < sho_x - .012] = 8.
        else: far[np.sign(P[:, 0]) != np.sign(a[0])] = 8.; far[P[:, 2] > hip_z + .02] = 8.
        on = far < best; best[on] = far[on]; seg[on] = i
        if A is None: turn.append(np.eye(3)); continue
        u, v = d / np.linalg.norm(d), (Z - A) / np.linalg.norm(Z - A); w = np.cross(u, v); c = u @ v; K = np.array(((0, -w[2], w[1]), (w[2], 0, -w[0]), (-w[1], w[0], 0))); turn.append(np.eye(3) + K + K @ K / (1 + c))
    for i, (n, a, z, A, Z) in enumerate(bones):
        if A is None: continue
        on = seg == i; R = turn[i]; q = (P[on] - a) @ R.T; v = (Z - A) / np.linalg.norm(Z - A); k = np.linalg.norm(Z - A) / np.linalg.norm(z - a); q = q + np.outer(q @ v, v) * (k - 1) if not n.startswith(("foot", "hand")) else q; out[on] = q + A
    return P, seg, np.array(turn), out
def whole(b, info, blob):   # all else the game needs: who the three heads are, and where every point lies
    blob = bytearray(blob)
    def lay(a, kind): at = len(blob); blob.extend(np.ascontiguousarray(a).astype(kind).tobytes()); blob.extend(b"\0" * (-len(blob) % 4)); return at
    Q = [list(f) if len(f) == 4 else [f[0], f[1], f[2], f[2]] for f in b.faces["body"]]; info["base"] = lay(body.ours(b.points), "<f4"); info["quads"] = dict(at=lay(np.array(Q), "<u2"), many=len(Q))
    ears = np.zeros(len(b.points), bool)
    for n in ("ears/ear-scale", "ears/ear-wing"): ears |= np.linalg.norm(move(b, n, 1), axis=1) > .004
    groups = dict(eye_l=eyes_of(b)[0], eye_r=eyes_of(b)[1], ears=np.nonzero(ears)[0], body=np.array(b.group("body"))); info["groups"] = {k: dict(at=lay(v, "<u2"), many=len(v)) for k, v in groups.items()}
    info["heads"] = []
    for n in PEOPLE:
        who = json.load(open(H / f"people/{n}.json")); P = stood(b, body.person(b, who)[0]); info["heads"].append(dict(id=n, points=lay(P, "<f4"), woman=who["woman"], age=who["age"], muscle=who["muscle"], weight=who["weight"], roots=[who.get("roots", dict(caucasian=1)).get(r, 0) for r in ("african", "asian", "caucasian")]))
    P, seg, turn, out = dressed(b); info["dressed"] = dict(points=lay(out, "<f4"), piece=lay(seg, "<u1"), turns=[[round(float(x), 6) for x in t.ravel()] for t in turn])
    import stance   # what the body has and tubes of cloth have not: how far each point goes to stand, and lie, as on somebody
    D, _ = stance.lay(b, P, seg, out, [(c, rule) for c, rule in stance.GARMENTS(stance.glb(where.page("wardrobe.glb")))], np.array(Q)); info["dressed"]["stance"] = lay(D, "<f4"); near = stance.Near(np.array(Q), len(P)); on = np.array(b.group("body")); joints = []
    for n, at in stance.JOINTS:
        k = 1 if n.endswith("_r") else -1 if n.endswith("_l") else 0; part = {"thigh": (0, 1, 7), "shin": (1, 2, 7, 8), "foot": (3, 9), "toe": (3, 9), "upper": (0, 4, 10), "fore": (4, 5, 10, 11), "hand": (6, 12)}.get(n.split("_")[0], (0,)); may = on[np.isin(seg[on], part) & ((k == 0) | (out[on, 0] * k > 0))]
        d = np.linalg.norm(out[may] - at, axis=1); ring = may[np.argsort(d)[:90]]; M = np.c_[np.ones(len(ring)), (out[ring] - at) * 10].T; w = M.T @ np.linalg.solve(M @ M.T + np.eye(4) * 1e-9, np.array((1., 0, 0, 0)))   # as even as can be, and together exactly the joint
        joints.append(dict(name=n, at=[round(float(x), 5) for x in at], ring=[int(i) for i in ring], share=[round(float(x), 5) for x in w]))
    info["joints"] = joints; return info, bytes(blob), out, seg
if __name__ == "__main__":
    out = pathlib.Path(sys.argv[1]); out.mkdir(exist_ok=True, parents=True); b = body.Base(H / "data"); info, blob = pack(b); info, blob, posed, seg = whole(b, info, blob); np.save(out / "posed.npy", np.c_[posed, seg]); (out / "kit.json").write_text(json.dumps(info, separators=(",", ":"))); (out / "kit.bin").write_bytes(blob); said = json.dumps(info, separators=(",", ":")).encode(); said += b" " * (-len(said) % 4); (out / "kit.folk").write_bytes(struct.pack("<I", len(said)) + said + blob)
    for s in info["sliders"]: 
        if s["group"] == "Eyes" or len(s) < 4: print(s["name"], {k: s[k]["many"] for k in ("more", "less") if k in s})
    print(len(info["sliders"]), "sliders,", len(info["corners"]), "corners,", len(blob) // 1024, "KB; gz", len(gzip.compress(blob)) // 1024)
