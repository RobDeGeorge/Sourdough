"""The skin of a head in layers, for the game to colour (src/ui/desktop/skin.rs): the same skin as Head.paint, but every thing that may be more
or less, or have another colour, by itself. <who>-a.png: the skin over its tone, half; alpha: how much lips. -b: blood, veins, tired, freckles.
-c: brow, scalp, stubble, folds. -d: rim of the lids, dark (roots of lashes, mouth), moles, fine lines on the lips. -r: slopes of pores, slopes of folds.
-s.png: how rough (green), for the engine as it is.
<who>-e.png: the eye without its iris, alpha: iris. -i: outer colour's share, brightness (half), pupil and rim.
blender ... --python skin.py -- <out> <who>"""
import bpy, sys, json, pathlib, math; import numpy as np
H = pathlib.Path(__file__).resolve().parent; sys.path.insert(0, str(H / "lib")); sys.dont_write_bytecode = True
import body, head; from head import mix, smooth, bump, noise3, EYES_AT
a = sys.argv[sys.argv.index("--") + 1:]; OUT = pathlib.Path(a[0]); OUT.mkdir(exist_ok=True, parents=True); WHO = a[1]
for o in list(bpy.data.objects): bpy.data.objects.remove(o)
b = body.Base(H / "data"); who = json.load(open(H / "people" / f"{WHO}.json")); who["wears"] = []; who["skin"] = {**who.get("skin", {}), "moles": 0}; P, S = body.person(b, who); h = head.Head(b, who, P, S)
def save(name, q):
    q = np.clip(np.nan_to_num(q), 0, 1); im = bpy.data.images.new(name, q.shape[1], q.shape[0], alpha=True, is_data=True); im.alpha_mode = "CHANNEL_PACKED"
    im.pixels.foreach_set(q.astype(np.float32).ravel()); im.filepath_raw = str(OUT / f"{WHO}-{name}.png"); im.file_format = "PNG"; im.save(); print("FILE", name, (OUT / f"{WHO}-{name}.png").stat().st_size >> 10, "KB", flush=True)
half = lambda q: (q[::2, ::2] + q[1::2, ::2] + q[::2, 1::2] + q[1::2, 1::2]) / 4
at = h.spread(h.net("head", h.P, h.faces)); p, n, lip, lid = at[..., :3], at[..., 3:6], at[..., 6:7], at[..., 7:8]; x, y, z = p[..., 0:1], p[..., 1:2], p[..., 2:3]; ax = np.abs(x)
g = lambda size, seed=1: noise3(x[..., 0] / size, y[..., 0] / size, z[..., 0] / size, seed)[..., None]
front = smooth(.015, .050, y); nose = h.nose; ONE = np.ones(3)
c = ONE * (1 + .07 * g(.017) + .05 * g(.0062, 3) + .035 * g(.0021, 5))
cheek = bump(np.hypot((ax - .042) / 1.35, z - (nose[2] + .012)), .0165) * front; tip = bump(np.linalg.norm(p - nose - (0, -.006, 0), axis=-1, keepdims=True), .0125); ear = smooth(.0700, .0770, ax) * (y < .030); chin = bump(np.hypot(x / 1.3, z - (h.lip_z - .030)), .0110) * front
blood = np.clip((.80 * cheek + .80 * tip + .75 * ear + .35 * chin) * (1 + .55 * g(.0065, 5) + .30 * g(.0024, 15)), 0, 1)
c = mix(c, np.array((1.04, 1.03, .90)), .40 * front * smooth(h.top + .018, h.top + .035, z))
vein = smooth(.80, .97, 1 - np.abs(g(.0055, 61) + .4 * g(.0022, 62))) * cheek
under = bump(lid - 4.0, 3.2) * smooth(.0030, -.0040, z - EYES_AT)
c = mix(c, np.array((.88, .70, .66)), smooth(6, 1, lid) * smooth(-.002, .004, z - EYES_AT) * .55)
rim = smooth(1.4, .3, lid) * .75; dark = np.maximum(bump(lid - 1.7, .9) * smooth(-.0012, .0016, z - EYES_AT) * .85, bump(lid - 1.8, .7) * smooth(.001, -.002, z - EYES_AT) * .25)
speck = smooth(.52, .74, noise3(x[..., 0] / .0019, y[..., 0] / .0030, z[..., 0] / .0019, 21)[..., None] + .30 * g(.0060, 22)) * front * bump(z - (nose[2] + .016), .026) * bump(ax, .055) * (lip > 7)
mole, lift = np.zeros_like(x), np.zeros_like(x)
for _ in range(who.get("skin", {}).get("moles", 3)):
    a_, hh = h.r.uniform(-1., 1.), h.r.uniform(h.lip_z - .02, h.top + .02); q = np.hypot((np.arctan2(x, y - h.axis) - a_) * .085, z - hh); mole = np.maximum(mole, smooth(.0013, .0007, q + .0003 * g(.0008, 7))); lift += .0003 * smooth(.0014, 0., q)
slit = np.interp(x[..., 0], *h._line(h.P[h.mouth]))[..., None]; above = z > slit; edge = np.where(above, 5.6, 5.9) + .45 * g(.0021, 9); red = smooth(edge + .55, edge - .85, lip) * front
crack = np.sin(x * 3600 + 2.5 * g(.0042, 12) + 1.2 * g(.0016, 13)); lines = (1 - .10 * smooth(.2, .9, crack)) * (1 + .10 * g(.003, 8)) * np.where(above, .86, 1.06)
dark = np.maximum(dark, smooth(.95, 0., lip) * .80); lift += red * .00004 * crack * smooth(.5, 2.5, lip)
rough = .55 + .45 * front; lift += rough * (.000040 * g(.00095, 41) + .000034 * g(.0017, 42)) * (1 - red); pore = smooth(.45, .80, g(.0013, 43)) * (.4 + .9 * np.clip(tip + cheek, 0, 1)) * front * (1 - red); lift -= .00008 * pore; c = c * (1 - .10 * pore)
# --- folds: those of Head.paint, and the many small ones of the old
fold = np.zeros_like(x)
for side in (0, 1):
    q = h.corners[side][1]; s = 1 if q[0] > 0 else -1; dx, dz = (x - q[0]) * s - .0015, z - q[2] - .0005; r, an = np.hypot(dx, dz), np.arctan2(dz, dx)
    for k, turn in enumerate((.95, .62, .28, -.06, -.42, -.80)):
        way = an - turn - .10 * np.sin(r * 260 + k * 2); fold += bump(way * r, .00055 + .012 * r) * smooth(.002, .006, r) * smooth(.027 - .003 * abs(k - 2), .010, r) * (dx > 0) * .8
    a0, b0 = h.corners[side]; t = np.clip((ax - abs(a0[0])) / (abs(b0[0]) - abs(a0[0])), 0, 1)
    for k, (deep, strong) in enumerate(((.0085, .45), (.0105, .75), (.0145, .55), (.0185, .30))):
        line = min(a0[2], b0[2]) - deep * np.sin(np.pi * (.10 + .78 * t)) ** .8 + .001 * g(.012, 70 + k); fold += bump(z - line, .0008) * strong * smooth(0, .18, t) * smooth(1, .72, t) * (x * s > 0)
for k, hh in enumerate((.022, .030, .0385, .047, .0555)):
    line = h.top + hh + .0022 * np.cos(ax * 60 + k) + .0016 * g(.014, 80 + k); fold += bump(z - line, .0010) * smooth(.052, .026, ax + .006 * g(.01, 90 + k)) * (.40, .66, .55, .46, .34)[k] * front * (1 + .5 * g(.012, 100 + k))
for s in (-1, 1): fold += bump(x - s * .0058 - .0015 * s * (z - h.top) * 60, .0009) * bump(z - h.top - .012, .0075) * .55 * front
for k, hh in enumerate((.046, .052, .060, .069, .079)): fold += bump(z - (h.lip_z - hh) - .006 * np.cos(x * 22) - .0015 * g(.02, 95 + k), .0013) * (.25, .55, .35, .55, .35)[k] * front
for k in range(9):   # down over the lips
    x0 = (k - 4) * .0052 + .0006 * math.sin(k * 5); fold += bump(x - x0 * (1 - 6 * (z - h.lip_z)) - .0004 * g(.004, 130 + k), .00045) * bump(z - h.lip_z - .0105, .0045) * .20 * front * (1 - red)
net = 1 - np.abs(noise3((x[..., 0] + .5 * z[..., 0]) / .0017, y[..., 0] / .0030, (z[..., 0] - .4 * ax[..., 0]) / .0060, 140))[..., None]; net2 = 1 - np.abs(noise3(x[..., 0] / .0070, y[..., 0] / .0070, z[..., 0] / .0016, 141))[..., None]
fold += (smooth(.72, 1., net) * .10 + smooth(.70, 1., net2) * .11) * np.clip(front * smooth(9, 14, lip) * smooth(3, 8, lid) * smooth(.012, .040, ax), 0, 1) * (z < EYES_AT + .01)
fold = np.clip(fold, 0, 1) * (1 - red)
# --- what is hair
paper, _ = h.brow(np.ones(3) * np.ones_like(x), lift * 0, x, z, front); own = np.array(who.get("hair", {}).get("brows", (.085, .052, .035))); brow = np.clip((1 - paper[..., :1]) / (1 - own[0]), 0, 1)
for side in (0, 1):
    t = np.linspace(0, 1, 40); bx, bz = h.arch(side, t); s = np.sign(h.corners[side][0][0]); here = np.interp(ax, bx, t)
    sh = bump(z - np.interp(ax, bx, bz) - .0008, .0031 * (1 - .45 * here)) * smooth(bx[0] - .003, bx[0] + .006, ax) * smooth(bx[-1] + .001, bx[-1] - .010, ax) * (x * s > 0) * front; sh = np.clip(sh * (.60 + .20 * g(.0016, 33)), 0, 1); brow = 1 - (1 - brow) * (1 - sh)
line = h.top + .062 - .55 * np.maximum(ax - .030, 0); scalp = np.where(y > 0., smooth(0., .012, z - line + .003 * g(.004, 55)), smooth(-.02, 0., z - EYES_AT + .02)) * (1 - ear) * (.78 + .20 * g(.0014, 56))
# where a beard would be: chin and jaw, over the lip, up before the ears
jaw = smooth(h.lip_z + .020, h.lip_z - .004, z - .75 * np.maximum(ax - .034, 0)) * smooth(h.lip_z - .085, h.lip_z - .060, z) * smooth(-.012, .010, y); lipz = bump(z - h.lip_z - .0125, .0065) * smooth(.030, .022, ax) * front; bare = np.maximum(red, bump(np.hypot(x / 1.6, z - h.lip_z + .0135), .0045) * .5)
beard = np.clip(np.maximum(jaw, lipz) * (1 - bare) * (1 - ear), 0, 1) * (.35 + .65 * smooth(.05, .55, g(.00085, 57) + .3 * g(.003, 58)))
def slopes(q):
    step = lambda a, k: (np.roll(a, -1, k) - np.roll(a, 1, k)) / 2; du, dv = [np.clip(np.linalg.norm(step(p, k), axis=-1), .00012, .002) for k in (1, 0)]; q = q[..., 0]; out = np.stack([-step(q, 1) / du, -step(q, 0) / dv], -1); out[:2] = out[-2:] = 0; return out / 2 + .5   # -1..1
save("r", np.concatenate([slopes(lift + .00010 * (brow - np.roll(brow, 2, 0))), slopes(-.00062 * fold)], -1))
save("a", half(np.concatenate([c / 2, red * .84], -1))); save("b", half(np.concatenate([blood, vein, under, speck], -1))); save("c", half(np.concatenate([brow, scalp, beard, fold], -1))); save("d", half(np.concatenate([rim, dark, mole, lines / 2], -1)))
oily = np.clip(.9 * bump(x, .016) * smooth(h.top - .004, h.top + .010, z) * smooth(h.top + .060, h.top + .035, z) + 1.0 * bump(np.linalg.norm((p - nose - (0, -.004, .006)) / (1, 1, 2.2), axis=-1, keepdims=True), .0135) + .55 * bump(np.hypot((ax - .044) / 1.4, z - (nose[2] + .024)), .011) + .35 * bump(np.hypot(x / 1.3, z - (h.lip_z - .030)), .0120), 0, 1) * front
rough_ = .60 - .24 * oily * (1 + .25 * g(.0022, 44)) + .05 * g(.006, 45); rough_ = mix(rough_, ONE[:1] * .42, red); rough_ = mix(rough_, ONE[:1] * .74, np.maximum(scalp, beard * .3)); save("s", half(np.concatenate([np.ones_like(x), rough_, np.zeros_like(x), np.ones_like(x)], -1)))
far_ = lambda a, z_: np.unravel_index(np.argmin(np.where(y[..., 0] > h.axis, ((np.arctan2(x, y - h.axis)[..., 0] - a) * .085) ** 2 + (z[..., 0] - z_) ** 2, 9.)), x.shape[:2])
print("PLACES", [(a, dz, [round(float(v), 4) for v in (far_(a, h.lip_z + dz)[1] / x.shape[1], 1 - far_(a, h.lip_z + dz)[0] / x.shape[0])]) for a in (-1, 0, 1) for dz in (-.03, .02, .1)], x.shape, flush=True)
# --- the eye
look = who.get("eyes", {}); N = 512; r = h.eyes[0][1]; s = (np.arange(N) + .5) / N * 2 - 1; X, Z = np.meshgrid(s * r, s * r); X, Z = X[..., None], Z[..., None]; d, turn = np.hypot(X, Z), np.arctan2(Z, X); g = lambda size, seed=1: noise3(X[..., 0] / size, Z[..., 0] / size, np.zeros_like(X[..., 0]) + seed, seed)[..., None]
big = .00585 * look.get("iris", 1.); c = np.array((.56, .49, .44)) * (1 + .04 * g(.003)); c = mix(c, np.array((.50, .25, .20)), smooth(.0075, .0135, np.abs(X)) * .55); c = mix(c, np.array((.48, .10, .08)), smooth(.86, .99, 1 - np.abs(g(.0021, 5) + .5 * g(.0009, 6))) * smooth(.0068, .0110, d) * .30); q = d / big
th = lambda k, seed: noise3(np.cos(turn[..., 0]) * k, np.sin(turn[..., 0]) * k, q[..., 0] * 1.6, seed)[..., None]; ray = .5 + .35 * th(9, 1) + .30 * th(21, 2)
outer = smooth(.42, .80, q + .12 * th(6, 4)); bright = .62 + .80 * ray; rimq = smooth(.80, 1., q) * .85; iris = smooth(1.05, .95, q + .02 * th(5, 8)); pupil = smooth(.36, .32, q + .012 * th(4, 9)); lid_ = h.P[h.lids[0]]; top, low = lid_[:, 2].max() - h.eyes[0][0][2], lid_[:, 2].min() - h.eyes[0][0][2]
shade = (1 - .62 * smooth(top - .0045, top + .0006, Z)) * (1 - .30 * smooth(low + .0022, low - .0006, Z))
save("e", np.concatenate([c * shade, iris], -1)); save("i", np.concatenate([outer, bright * shade / 2, rimq, pupil], -1))
print("OWN", json.dumps(dict(who=WHO, **{k: who.get("skin", {}).get(k) for k in ("tone", "red", "freckles", "lines", "tired", "lips")}, eyes=who.get("eyes"), hair=who.get("hair"))), flush=True)
