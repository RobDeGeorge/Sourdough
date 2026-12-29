"""Short hair and beards of small locks that lie on the skin: each a narrow strip cut from a picture of single hairs, with skin seen
between them. No sheet, so no edge: every rim is only painted into the skin (beardskin.py), and the locks begin well inside it.
blender ... --python lying.py -- <out> <who> <short|full|crop>"""
import pathlib, sys
H = pathlib.Path(__file__).resolve().parent; A = sys.argv[sys.argv.index("--") + 1:]; KIND = MINE = A[2]
sys.argv = sys.argv[:sys.argv.index("--") + 1] + A[:2] + ["short"]
exec(compile((H / "sheets.py").read_text().split("# the head's own skin where")[0], "sheets.py", "exec")); KIND = MINE; sys.argv = sys.argv[:sys.argv.index("--") + 1] + A[:2]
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
    bits = [cards(620, up_, lambda p: mix(.008, .020, top(p)), comb, lambda p: mix(.0008, .0035, top(p)), .0056, 5, .74, .62, tints=mixed), cards(1050, up_, lambda p: mix(.009, .027, top(p)), comb, lambda p: mix(.0012, .0085, top(p)), .0046, 5, 1., .60, tints=mixed), cards(420, up_, lambda p: mix(.008, .027, top(p)), comb, lambda p: mix(.0015, .0115, top(p)), .0020, 5, 1.12, .66, tints=mixed)]
name_ = "Hair_Crop" if KIND == "crop" else f"Beard_{KIND.title()}"
end = end.replace("np.c_[np.clip(C, 0, 1), np.ones(len(C))]", "C").replace("Hair_Loose", name_).replace("-loose.glb", f"-{KIND}.glb").replace('"CURLS"', '"LYING"'); LOOK = False; exec(compile(end, "curls.py", "exec"))
