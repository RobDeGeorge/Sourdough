"""Short hair and beards of small locks that lie on the skin: each a narrow strip cut from a picture of single hairs, with skin seen
between them. No sheet, so no edge: every rim is only painted into the skin (beardskin.py), and the locks begin well inside it.
blender ... --python lying.py -- <out> <who> <short|full|crop|long|bun|bob|pony|back>"""
import pathlib, sys
H = pathlib.Path(__file__).resolve().parent; A = sys.argv[sys.argv.index("--") + 1:]; KIND = MINE = A[2]
sys.argv = sys.argv[:sys.argv.index("--") + 1] + A[:2] + ["short"]
exec(compile((H / "sheets.py").read_text().split("# the head's own skin where")[0], "sheets.py", "exec")); KIND = MINE; sys.argv = sys.argv[:sys.argv.index("--") + 1] + A[:2]
# the skull is that of the game's own file: built anew it was up to 8 mm narrower for one head, and the hair lay under the skin
import json, struct; from mathutils.bvhtree import BVHTree
def own_head():
    d = (pathlib.Path.home() / "mindtide-work/jr-review/assets/things/people/page" / f"{A[1]}.glb").read_bytes(); n = struct.unpack("<I", d[12:16])[0]; g = json.loads(d[20:20 + n]); o = 28 + n
    def acc(i, w):
        a = g["accessors"][i]; v = g["bufferViews"][a["bufferView"]]; t = np.dtype({5126: "<f4", 5125: "<u4", 5123: "<u2"}[a["componentType"]]); return np.ndarray((a["count"], w), t, d, o + v.get("byteOffset", 0) + a.get("byteOffset", 0), (v.get("byteStride", w * t.itemsize), t.itemsize)).astype(float)
    pr = g["meshes"][next(x for x in g["nodes"] if x["name"] == "Head")["mesh"]]["primitives"][0]; f = lambda X: np.c_[X[:, 0], -X[:, 2], X[:, 1]]; return f(acc(pr["attributes"]["POSITION"], 3)), f(acc(pr["attributes"]["NORMAL"], 3)), acc(pr["indices"], 1).astype(int).reshape(-1, 3)
s.P, s.N, T_ = own_head(); s.F = T_
if KIND in ("long", "bob"): T_ = T_[s.ears(s.P[T_].mean(1), 1.1) < .02]   # it falls behind the ears, not over them
s.tree = BVHTree.FromPolygons(s.P.tolist(), T_.tolist())
soft = lambda p: np.mean([s.beards(p + np.array(q) * .009) for q in ((0, 0, 0), (0, 0, 1), (0, 0, -1), (0, 1, 0), (0, -1, 0), (.7, 0, .7), (-.7, 0, .7), (.7, 0, -.7), (-.7, 0, -.7))], 0)
low = lambda p: np.interp(p[:, 1], (s.ear[1] + .008, s.ear[1] + .034, .030, .060), (s.ear[2] - .030, s.ear[2] - .054, lz - .046, lz - .050))   # the line from the lobe along the jaw to the throat
def cards(n, where, long, way, stand, wide, m=5, bright=1., full=.9, free=0., tints=(.62, .85, 1., 1.2, 1.55)):
    """long(p), way(x, normal, k, root), stand(p): height the lock rises to. free: how much of its end leaves the skin."""
    p, nn = s.roots(n, where); L = long(p) * r.uniform(.65, 1.2, n); up = stand(p) * r.uniform(.35, 1.15, n); jit = r.normal(0, .16, (n, 3)); x, o, X, O = p, nn, [p + nn * .0006], [nn]; at = p.copy()
    for j in range(1, m):
        k = j / (m - 1); d = unit(tangent(way(x, o, k, p), o) + jit); at = at + d * (L / (m - 1))[:, None] + np.array((0, .15, -1.)) * (free * k * k * L / (m - 1))[:, None]; q, qn = s.near(at); h = ((at - q) * qn).sum(1); lie = up * min(1, k * 2.2)
        at = q + qn * np.maximum(h, 0)[:, None] if free else q; X.append(at + qn * lie[:, None]); x, o = q, qn; O.append(qn)
    X, O = np.stack(X, 1), np.stack(O, 1); k = np.linspace(0, 1, m)[None]; t = mix(.62, 1.22, k) * r.choice(tints, (n, 1), p=(.18, .25, .27, .2, .1)) * r.uniform(.9, 1.1, (n, 1)) * bright
    v, f, c, no, _ = ribbon(X, O, wide * np.interp(k, (0, .3, 1), (.8, 1, .55)) * r.uniform(.7, 1.3, (n, 1)), HAIR[None, None] * (t / MEAN)[..., None], (0,), O); u0, v0 = r.random((n, 1)), r.random((n, 1))
    uv = np.stack([np.stack([np.broadcast_to(u0 + e * wide / SPAN, (n, m)), v0 - k * (L / SPAN)[:, None]], -1) for e in (0, 1)], 2).reshape(-1, 2); fade = np.repeat((np.interp(k, (0, .2, .65, 1), (.35, 1, .85, .25)) * full * np.ones((n, 1))).reshape(-1), 2); return v, f, np.c_[np.clip(c, 0, 1), np.clip(fade, 0, 1)], no, uv
def down(x, o, k, p):   # along the jaw forwards a little, under it towards the throat, at the chin straight down
    return np.stack([-.25 * np.sign(x[:, 0]) * (np.abs(x[:, 0]) > .02), np.where(np.abs(x[:, 0]) > .03, .40, 0) - .5 * smooth(lz - .030, lz - .048, x[:, 2]), -np.ones(len(x))], 1)
out_ = lambda x, o, k, p: np.stack([np.where(p[:, 0] > 0, 1., -1.) * mix(.9, .55, k), 0 * p[:, 0], -np.ones(len(p)) * mix(.55, 1.1, smooth(.004, wide_ + .006, np.abs(p[:, 0])))], 1)
chin = lambda p: smooth(.040, .022, np.abs(p[:, 0])) * smooth(lz - .012, lz - .022, p[:, 2]) * (p[:, 1] > .04); jaw = lambda p: smooth(.026, .012, p[:, 2] - low(p)) * smooth(s.ear[1] + .030, s.ear[1] + .050, p[:, 1])
beard_ = lambda p: np.maximum(chin(p), jaw(p) * .8) * smooth(.45, .85, soft(p)) * smooth(.001, .010, p[:, 2] - low(p)); tash = lambda p: smooth(lz + .0030, lz + .0055, p[:, 2]) * smooth(s.h.nose[2] - .004, s.h.nose[2] - .009, p[:, 2]) * smooth(wide_ + .010, wide_ + .002, np.abs(p[:, 0])) * (p[:, 1] > .045) * smooth(.0004, .003, np.abs(p[:, 0]))
if KIND == "short":
    bits = [cards(430, beard_, lambda p: mix(.0055, .0095, chin(p)), down, lambda p: mix(.0010, .0024, chin(p)), .0050, 4), cards(150, tash, lambda p: 0 * p[:, 0] + .0075, out_, lambda p: 0 * p[:, 0] + .0016, .0042, 4), cards(110, beard_, lambda p: 0 * p[:, 0] + .008, down, lambda p: 0 * p[:, 0] + .0034, .0018, 4, 1.15)]
if KIND == "full":
    bits = [cards(520, beard_, lambda p: mix(.010, .020, chin(p)), down, lambda p: mix(.0015, .0040, chin(p)), .0062, 5, .85), cards(520, beard_, lambda p: mix(.012, .034, chin(p)), down, lambda p: mix(.0030, .0095, chin(p)), .0060, 6, 1., free=.55), cards(230, tash, lambda p: 0 * p[:, 0] + .0125, out_, lambda p: 0 * p[:, 0] + .0032, .0046, 5), cards(200, beard_, lambda p: mix(.012, .034, chin(p)), down, lambda p: mix(.004, .0125, chin(p)), .0016, 6, 1.2, free=.4)]
if KIND == "crop":
    top = lambda p: smooth(EYES_AT + .030, EYES_AT + .085, p[:, 2]); hair_ = lambda p: smooth(.80, 1., np.mean([s.grows(p + np.array(q) * .006) for q in ((0, 0, 0), (0, 0, 1), (0, 0, -1), (0, 1, 0), (0, -1, 0))], 0))
    def comb(x, o, k, p): t = top(p)[:, None]; return unit(x - whorl) * mix(.8, .55, t) + np.array((.25, .9, 0)) * t + np.array((0, .12, -1.)) * (1 - t)
    # the sides are clipped: only painted. The locks begin where they are long enough to lie, thin at first
    up_ = lambda p: hair_(p) * smooth(EYES_AT + .040, EYES_AT + .075, p[:, 2] + .004 * n3(p, .012, 4)); mixed = (.80, .90, 1., 1.12, 1.28)
    inner = lambda p: up_(p) * smooth(.93, 1., np.mean([s.grows(p + np.array(q) * .015) for q in ((0, 1, 0), (.7, .7, 0), (-.7, .7, 0), (0, .7, -.7), (0, .7, .7))], 0)); rim = lambda p: up_(p) * (1 - inner(p)) * (p[:, 1] > 0)
    bits = [cards(620, inner, lambda p: mix(.008, .020, top(p)), comb, lambda p: mix(.0008, .0035, top(p)), .0056, 5, .74, .62, tints=mixed), cards(1050, inner, lambda p: mix(.009, .027, top(p)), comb, lambda p: mix(.0012, .0085, top(p)), .0046, 5, 1., .60, tints=mixed), cards(420, inner, lambda p: mix(.008, .027, top(p)), comb, lambda p: mix(.0015, .0115, top(p)), .0020, 5, 1.12, .66, tints=mixed),
        cards(520, rim, lambda p: 0 * p[:, 0] + .0095, lambda x, o, k, p: comb(x, o, k, p) * (1, .35, 1) + np.array((0, 0, .5)), lambda p: 0 * p[:, 0] + .0032, .0013, 4, .95, .5, tints=mixed)]
blur = lambda p, e: np.mean([s.grows(p + np.array(q) * e) for q in ((0, 0, 0), (0, 0, 1), (0, 0, -1), (0, 1, 0), (0, -1, 0), (.7, 0, .7), (-.7, 0, .7))], 0)
def strip(p, X, O, wide, bright=1., full=.9, tints=(.78, .90, 1., 1.12, 1.30), tip=.15, root=.25):   # X, O (locks, steps, 3): long locks out of the same picture
    n, m = X.shape[:2]; k = np.linspace(0, 1, m)[None]; L = np.linalg.norm(np.diff(X, axis=1), axis=2).sum(1); t = mix(.66, 1.12, smooth(0, .8, k)) * r.choice(tints, (n, 1), p=(.18, .25, .27, .2, .1)) * r.uniform(.92, 1.08, (n, 1)) * bright
    v, f, c, no, _ = ribbon(X, O, wide * np.interp(k, (0, .12, .7, 1), (max(.45, root), 1, .9, .35)) * r.uniform(.7, 1.3, (n, 1)), HAIR[None, None] * (t / MEAN)[..., None], (0,), O); u0, v0 = r.random((n, 1)), r.random((n, 1))
    uv = np.stack([np.stack([np.broadcast_to(u0 + e * wide / SPAN, (n, m)), v0 - k * (L / SPAN)[:, None]], -1) for e in (0, 1)], 2).reshape(-1, 2); fade = np.repeat((np.interp(k, (0, .06, .75, 1), (root, 1, .92, tip)) * full * np.ones((n, 1))).reshape(-1), 2); return v, f, np.c_[np.clip(c, 0, 1), np.clip(fade, 0, 1)], no, uv
PART = .012
def falls(n, where, lie, wide, m=15, ends=(1.425, 1.495), bright=1., full=.95, part=False):
    """From the parting flat over the skull, behind the temple past the ear, then straight down close to the neck."""
    p, nn = s.roots(n, where)
    if part: p[:, 0] = PART + np.where(p[:, 0] > PART, 1., -1.) * r.uniform(.0002, .0035, n); p, nn = s.near(p)   # close on both sides of the parting
    sd = np.where(p[:, 0] > PART, 1., -1.); high = r.uniform(*lie, n); end = r.uniform(*ends, n) + .014 * n3(p, .014, 6) + .030 * r.random(n) ** 3; L = np.clip((p[:, 2] - end) * 1.10 + .05 * smooth(EYES_AT + .04, EYES_AT + .11, p[:, 2]), .05, .40); jit = r.normal(0, .06, (n, 3)); ph = r.uniform(0, 6.3, n); front = smooth(.0, .06, p[:, 1])
    x, was = p.copy(), None; X, O = [p + nn * .0004], [nn]
    for j in range(1, m):
        k = j / (m - 1); q, qn = s.near(x); on = smooth(EYES_AT - .012, EYES_AT + .040, x[:, 2])[:, None]; back_ = smooth(-.005, -.055, x[:, 1]); over_ = tangent(np.stack([mix(sd, np.clip(x[:, 0] / .05, -1, 1) * .45, back_), -.45 - .75 * front, -.55 - .6 * back_], 1), qn)
        hang_ = np.stack([-x[:, 0] * 2.2 * smooth(EYES_AT - .02, EYES_AT - .10, x[:, 2]), -1.3 * smooth(s.ear[1] - .012, s.ear[1] + .018, x[:, 1]) * smooth(EYES_AT - .075, EYES_AT - .045, x[:, 2]) - .2 * smooth(-.02, .03, x[:, 1]) + .10 * smooth(-.05, -.09, x[:, 1]), -np.ones(n)], 1); d = unit(unit(over_) * on + hang_ * (1 - on)) + jit + np.stack([0 * sd, np.cos(ph + k * 7), 0 * sd], 1) * .06 * (1 - on)
        d = unit(d) if was is None else unit(was * .45 + unit(d) * .55); was = d; x = x + d * (L / (m - 1))[:, None]; q, qn = s.near(x); h = ((x - q) * qn).sum(1); want = high * min(1, k * 6)
        near_ = x[:, 2] > EYES_AT - .02; h2 = np.where(near_, want, np.clip(h, want, want + .016)); x = np.where((h[:, None] > .05) & ~near_[:, None], x, q + qn * h2[:, None])
        neck = np.array((0, -.010, 0)); flat = (x - neck) * (1, 1, 0); rad = np.linalg.norm(flat, axis=1); need = np.interp(x[:, 2], (1.43, 1.475, 1.51), (.088, .076, 0)) + high; x = np.where((rad < need)[:, None], x + unit(flat) * (need - rad)[:, None], x)
        X.append(x.copy()); O.append(unit(np.where(near_[:, None], qn, unit(flat))))
    X, O = np.stack(X, 1), np.stack(O, 1); ok = ~((X[:, :, 2] < EYES_AT - .008) & (X[:, :, 1] > s.ear[1] - .002)).any(1)   # none before the ear, like a strap
    return strip(p[ok], X[ok], O[ok], wide, bright, full, root=.9 if part else .25)
def gathered(n, where, lie, wide, foot, fn, m=9, bright=1.):   # smoothly back to the knot
    p, nn = s.roots(n, where); high = r.uniform(*lie, n); L = np.linalg.norm(p - foot, axis=1) * 1.22; jit = r.normal(0, .045, (n, 3)); x = p.copy(); X, O = [p + nn * .0004], [nn]
    for j in range(1, m):
        k = j / (m - 1); q, qn = s.near(x); left = np.linalg.norm(foot - x, axis=1); d = unit(tangent(unit(foot - x), qn) + jit * min(1, 2 - 2 * k)); x = x + d * np.minimum(L / (m - 1), left)[:, None]; q, qn = s.near(x); x = q + qn * (high * min(1, k * 5) + .004 * k ** 4)[:, None]; X.append(x.copy()); O.append(qn)
    return strip(p, np.stack(X, 1), np.stack(O, 1), wide, bright, .95, tip=.8)
def bun(foot, out, n, big, thick, wide, bright=1., stray=0.):   # locks wound round a flat knot
    a = unit(np.cross(out, (1., 0, 0))); b = np.cross(out, a); m = 10; k = np.linspace(0, 1, m); T = r.uniform(0, 6.3, (n, 1)) + k[None] * r.uniform(1.1, 2.0, (n, 1)); W = r.uniform(0, 6.3, (n, 1)) + k[None] * 1.1; ring = a * np.cos(T)[..., None] + b * np.sin(T)[..., None]; nrm = ring * np.cos(W)[..., None] + out * np.sin(W)[..., None]
    X = foot + out * thick * .72 + ring * big + nrm * (thick * r.uniform(.82, 1.04, (n, 1)) + stray * r.random((n, 1)) * k[None] ** 2)[..., None] * (1, 1, .92); return strip(X[:, 0], X, nrm, wide, bright, .95, tip=.3)
fine = (.84, .93, 1., 1.08, 1.2); grows_ = lambda p: smooth(.45, .9, blur(p, .005)); inside = lambda p: smooth(.80, 1., blur(p, .014)); edge = lambda p: smooth(.30, .7, blur(p, .005)) * (1 - inside(p))
if KIND == "bob":
    line = lambda p: inside(p) * np.exp(-((p[:, 0] - PART) / .012) ** 2) * (p[:, 2] > EYES_AT + .05) * (p[:, 1] > -.045); to = (1.508, 1.530)
    bits = [falls(480, inside, (.0008, .0030), .0130, 12, to, .62, 1.), falls(400, line, (.0014, .0044), .0085, 12, to, .9, part=True), falls(700, inside, (.0030, .0085), .0105, 12, to), falls(240, inside, (.0055, .0115), .0040, 12, to, 1.1), falls(380, edge, (.0008, .0035), .0032, 12, to, .92, .7)]
if KIND == "back":   # combed back from the brow, down to the nape
    way_ = lambda x, o, k, p: np.stack([.25 * np.sign(x[:, 0]) * smooth(.02, .05, np.abs(x[:, 0])), -np.ones(len(x)), -.30 - .5 * smooth(-.04, -.08, x[:, 1])], 1); tall = lambda p: mix(.0035, .0105, smooth(EYES_AT + .045, EYES_AT + .095, p[:, 2])); L_ = lambda p: mix(.022, .062, smooth(EYES_AT - .01, EYES_AT + .07, p[:, 2]))
    bits = [cards(560, inside, L_, way_, lambda p: .4 * tall(p), .0110, 8, .66, 1., tints=fine), cards(820, inside, L_, way_, tall, .0085, 8, 1., .95, tints=fine), cards(260, inside, L_, way_, lambda p: 1.25 * tall(p), .0030, 8, 1.1, .8, tints=fine), cards(420, edge, lambda p: .6 * L_(p), way_, lambda p: 0 * p[:, 0] + .0030, .0028, 6, .92, .65, tints=fine)]
if KIND == "pony":
    aim = np.array((0, s.back + .012, EYES_AT + .062)); q, qn = s.near(aim[None]); foot, out = q[0], qn[0]
    def tail(n, rad, wide, bright, end=(.150, .215)):   # out from the band, over in a bow and straight down
        m = 13; k = np.linspace(0, 1, m); a = r.uniform(0, 6.3, n); w = rad * np.sqrt(r.random(n)); L = r.uniform(*end, n)[:, None]; swell = np.interp(k, (0, .25, .7, 1), (.45, 1, 1, .55)); y = -(.016 + .020 * np.sin(np.minimum(k * 3.2, np.pi / 2))); z = .010 * np.sin(np.minimum(k * 6, np.pi)) - L * np.maximum(k - .08, 0) ** 1.15
        c = np.stack([np.sin(k * 2.2)[None] * .006 + 0 * z, y[None] + 0 * z, z], -1); off = np.stack([np.cos(a)[:, None] * w[:, None] * swell, np.sin(a)[:, None] * w[:, None] * swell * .8, np.sin(a)[:, None] * w[:, None] * (1 - smooth(.1, .4, k))[None]], -1); X = foot + c + off; return strip(X[:, 0], X, unit(off + (0, -.004, 0)), wide, bright, .95, tip=.12)
    bits = [gathered(560, inside, (.0008, .0026), .0125, foot, out, bright=.64), gathered(700, inside, (.0020, .0050), .0095, foot, out), gathered(420, edge, (.0006, .0026), .0030, foot, out, bright=.92), bun(foot, out, 90, .0060, .0075, .0070, .55), tail(110, .011, .0120, .62), tail(170, .0175, .0090, 1.), tail(60, .0195, .0030, 1.1)]
if KIND == "long":
    line = lambda p: inside(p) * np.exp(-((p[:, 0] - PART) / .012) ** 2) * (p[:, 2] > EYES_AT + .05) * (p[:, 1] > -.045)
    bits = [falls(520, inside, (.0008, .0030), .0130, bright=.62, full=1.), falls(420, line, (.0014, .0044), .0085, bright=.9, part=True), falls(760, inside, (.0030, .0075), .0105), falls(260, inside, (.0055, .0105), .0040, bright=1.1), falls(420, edge, (.0008, .0035), .0032, bright=.92, full=.7)]
if KIND == "bun":
    aim = np.array((0, s.back + .010, EYES_AT + .040)); q, qn = s.near(aim[None]); foot, out = q[0], qn[0]
    bits = [gathered(560, inside, (.0008, .0026), .0125, foot, out, bright=.64), gathered(700, inside, (.0020, .0050), .0095, foot, out), gathered(420, edge, (.0006, .0026), .0030, foot, out, bright=.92), bun(foot, out, 170, .0125, .0115, .0120, .5), bun(foot, out, 230, .0155, .0150, .0085), bun(foot, out, 70, .0160, .0158, .0026, 1.1, .006)]
name_ = dict(crop="Hair_Crop", long="Hair_Long", bun="Hair_Tied", bob="Hair_Bob", pony="Hair_Pony", back="Hair_Back").get(KIND) or f"Beard_{KIND.title()}"
end = end.replace("np.c_[np.clip(C, 0, 1), np.ones(len(C))]", "C").replace("Hair_Loose", name_).replace("-loose.glb", f"-{KIND}.glb").replace('"CURLS"', '"LYING"'); LOOK = False; exec(compile(end, "curls.py", "exec"))
