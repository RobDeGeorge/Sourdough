"""Beards whose edge thins out: locks of painted hairs (strands.png, as curls.py), dark beneath only where nobody sees its end,
and at the cheeks and the throat single hairs. As reference/face 02 and 06.
blender ... --python beards.py -- <out> <who> <short|full> [look]"""
import pathlib, sys
H = pathlib.Path(__file__).resolve().parent; A = sys.argv[sys.argv.index("--") + 1:]; KIND = A[2]; FULL = KIND == "full"
sys.argv = sys.argv[:sys.argv.index("--") + 1] + A[:2] + A[3:]
src = (H / "curls.py").read_text(); begin, rest = src.split("top = lambda p:", 1); end = "V, F, C, N, U, k = " + rest.split("V, F, C, N, U, k = ", 1)[1]
exec(compile(begin, "curls.py", "exec"))
s.deep = .058 if FULL else .043; lz = s.h.lip_z; UP = np.array((0, 0, 1.))
# how far inside: 0 at the rim, 1 where there is beard for 14 mm above and below
def deep(p): return np.mean([np.minimum(s.beards(p + UP * d), s.beards(p - UP * d * (1.0 if FULL else 1.4))) for d in (.001, .005, .009, .014)], 0)
def lip(p): return (p[:, 2] > lz) & (np.abs(p[:, 0]) < s.h.wide + .010) & (p[:, 1] > .05)
# the lip is a narrow strip: nothing there is ever far inside
def thick(p): return np.where(lip(p), .75 * s.beards(p), deep(p))
HAIRS = (SOLID,)   # each strip one hair: painted ones are gone as soon as a strip is a few pixels wide
def beard(n, long, wide, cols, where, m, lift, bright=1., out=.5):
    p, nn = s.roots(n, where); t = lip(p); low = smooth(lz + .02, lz - .035, p[:, 2]); d = thick(p); jit = r.normal(0, .24, (n, 3))
    L = (np.where(t, .016, mix(.010, .050, low)) if FULL else np.where(t, .0070, .0085)) * long * r.uniform(.65, 1.2, n) * mix(.55, 1., d)
    def way(x, o, k): w = np.c_[np.where(t, np.sign(p[:, 0]) * 1.6, p[:, 0] * (1.5 - 9 * k * FULL)), np.where(t, .0, .35 * low), -np.ones(n)]; return unit(tangent(w, nn) + w * .5 * k) + nn * (out * (1 - k)) + jit
    P, O = s.grow(p, nn, way, L, lambda k: .0005 + (.0045 if FULL else .0011) * k * lift * mix(.3, 1., d), m, .4)
    k = np.linspace(0, 1, m)[None]; tint = mix(.42, 1.15, smooth(0, .7, k)) * r.uniform(.76, 1.26, (n, 1)) * bright
    return ribbon(P, O, wide * (np.interp(k, (0, .3, 1), (.8, 1, .12)) if cols == HAIRS else np.interp(k, (0, .2, .7, 1), (.7, 1, .95, .7))) * r.uniform(.75, 1.25, (n, 1)), HAIR[None, None] * (tint / MEAN)[..., None], cols, O)
rim = lambda p: (s.beards(p) > .05) * np.clip(1.05 - thick(p), .15, 1)
past = lambda p: np.maximum(s.beards(p - UP * .005) - .0, s.beards(p + UP * .004)) * (s.beards(p) < .5) * (1 - s.ears(p, 1.)) * ~lip(p)   # a few beyond it
core = lambda p: smooth(.55, 1., deep(p)) * ~lip(p)
tache = lambda p: s.beards(p) * lip(p)
side = lambda p: (s.beards(p) > .05) * np.clip(1.25 - deep(p), .12, 1) * mix(.45, 1., smooth(0, .5, deep(p))) * ~lip(p)
if FULL: bits = [beard(1500, 1., .0058, LOCKS, core, 7, 1.), beard(6000, .55, .00095, HAIRS, side, 2, .7), beard(420, .30, .00070, HAIRS, past, 2, .5, out=.3), beard(1500, 1.05, .00095, HAIRS, tache, 3, .8, out=.35)]
else: bits = [beard(2300, 1.05, .0031, LOCKS, core, 4, 1.), beard(6500, .95, .00080, HAIRS, side, 2, .8), beard(650, .7, .00060, HAIRS, past, 2, .5, out=.3), beard(1700, 1.1, .00075, HAIRS, tache, 2, .8, out=.35)]
v, f, c, n = hairs.under(s, lambda p: smooth(.86, 1., deep(p)), lambda q: .0005 + (.0045 if FULL else .0003) * smooth(lz, lz - .04, q[:, 2]), .34); bits.insert(0, (v, f, c / MEAN, n, np.tile(((SOLID + .5) / COLS, .5), (len(v), 1))))
end = end.replace("Hair_Loose", "Beard_Soft").replace("-loose.glb", f"-soft{KIND}.glb").replace('f"{WHO}-{name}.png"', 'f"{WHO}-' + KIND + '-{name}.png"').replace('"CURLS"', '"BEARD"').replace('EYES_AT + .015', 'EYES_AT - .055').replace('EYES_AT + .03)', 'EYES_AT - .02)').replace("cam.lens = 85", "cam.lens = 120")
exec(compile(end, "curls.py", "exec"))
