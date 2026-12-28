"""What lies in the camp's tent (notes 48 and 49): groundsheet up to the cloth, a woven rug, the blanket hanging as wool hangs,
a knitted one over the foot, a map of the island, a line with a sock. After reference/tent.

    scripts/rhea-blender blender/tent_in.py --name "Inside the tent" --to <folder> --with blender/lib --with blender/camp.py --as NAME -- [quick]

In the tent's own metres, as in camp.py: x north, y to the back, z up. A piece with the name of one of camp.glb replaces it."""
import pathlib

exec(open(pathlib.Path(__file__).resolve().parent / "camp.py").read().split("# ---- the canvas ----")[0].split('"""', 2)[2])
lie = lambda x, y, k, s: np.array([noise.noise(Vector((p * k, q * k, s))) for p, q in zip(np.ravel(x), np.ravel(y))]).reshape(np.shape(x))
FINE = 0.5 if QUICK else 1.0


def cloth_of(name, at, uvs, material, tint=None):
    n, m = at.shape[:2]
    return mesh(name, at.reshape(-1, 3), grid_faces(n, m), uvs.reshape(-1, 2), None if tint is None else tint.reshape(-1, 3), material)


step("1 of 5: the groundsheet")
# Turned up along the cloth like a shallow tub, so that no ground is seen.
N = 512 if QUICK else 1024
u, v = np.meshgrid((np.arange(N) + 0.5) / N * 2 - 1, (np.arange(N) + 0.5) / N * 2 - 1)
n = lambda cells, o, s: fbm(N, N, (cells, cells), o, s)
skin = np.array([0.190, 0.150, 0.092]) * (1 + 0.22 * n(3, 5, 1) + 0.12 * n(14, 4, 2) + 0.06 * n(90, 3, 3))[..., None]
folds = np.zeros((N, N))
for k in (-0.5, 0.0, 0.5):  # folded away for the winter
    folds += np.exp(-(np.abs(u - k + 0.006 * n(5, 2, 4)) / 0.007) ** 2) + np.exp(-(np.abs(v - k + 0.006 * n(5, 2, 5)) / 0.007) ** 2)
crumple = sum(much * np.exp(-(np.abs(n(c_, 3, 6 + c_)) / 0.14) ** 1.3) for c_, much in ((5, 0.0042), (11, 0.0022), (24, 0.0009)))
skin = skin * (1 + 0.13 * folds + 26 * (crumple - 0.0025))[..., None]
# Earth carried in: most by the opening (v = -1), and where one kneels.
soil = np.clip(soft(-0.35, -1.0, v + 0.35 * n(4, 4, 7)) * 0.8 + soft(0.45, 0.9, n(6, 5, 8)) * 0.35, 0, 1)
skin = skin + (np.array([0.060, 0.043, 0.025]) - skin) * (0.62 * soil)[..., None]
hem = soft(0.012, 0.009, np.abs(np.maximum(np.abs(u), np.abs(v)) - 0.955))
skin = skin * (1 - 0.25 * hem)[..., None]
SHEET = paint("In_Sheet", rough=0.90, both=True, image=picture("sheet_colour", skin), normal=picture("sheet_bumps", bumps(crumple + 0.0013 * folds + 0.0014 * hem + 0.0004 * n(90, 3, 9), (2.5, 2.8)), data=True))
r, c = round(66 * FINE), round(74 * FINE)
a, b = np.meshgrid(np.linspace(-1, 1, r), np.linspace(-1, 1, c), indexing="ij")
UP = 0.10
x, y = a * 1.235, b * 1.43
up_x, up_y = np.clip(np.abs(x) - 1.135, 0, UP), np.clip(y - 1.33, 0, UP)
z = 0.024 + 0.009 * np.clip(lie(a, b, 4, 1) + 0.6 * lie(a, b, 11, 2), -0.5, 1.2)
z = z + np.maximum(up_x, up_y) * 0.93
x = np.sign(x) * (np.minimum(np.abs(x), 1.135) - np.maximum(up_x, up_y) * 0.66 * (np.abs(x) > 1.0))
y = np.minimum(y, 1.33) + 0
y = np.maximum(y, -1.36)
cloth_of("Tent_Groundsheet", np.stack([x, y, z], -1), np.stack([a / 2 + 0.5, b / 2 + 0.5], -1), SHEET)
floor = lambda px, py: 0.030 + 0.006 * lie(px, py, 3.5, 21)

step("2 of 5: the rug")
W_, L_ = 0.76, 1.22
w, h = (384, 640) if QUICK else (640, 1024)
u, v = np.meshgrid((np.arange(w) + 0.5) / w, (np.arange(h) + 0.5) / h)
n = lambda s_, o, s: fbm(w, h, (W_ / s_, L_ / s_), o, s)
PX, PY = u * W_, v * L_
RED, DEEP, SAND_, BLUE, RUST = (np.array(q) for q in ((0.235, 0.040, 0.026), (0.070, 0.022, 0.022), (0.420, 0.320, 0.190), (0.034, 0.062, 0.110), (0.330, 0.115, 0.035)))
# Woven in steps, so every slant is a stair: 8 mm each way.
qx, qy = np.floor(np.abs(PX - W_ / 2) / 0.008) * 0.008, np.floor(PY / 0.008) * 0.008
woven = np.ones((h, w, 3)) * RED
period = 0.244
ph = np.abs((qy % period) - period / 2)
big = qx * 0.62 + ph
for lim, hue in ((0.170, DEEP), (0.146, SAND_), (0.130, BLUE), (0.088, RUST), (0.060, SAND_), (0.044, RED), (0.020, DEEP)):
    woven = np.where((big < lim)[..., None], hue, woven)
side_ = W_ / 2 - np.abs(PX - W_ / 2)
tooth = np.abs(((qy + 0.02) % 0.064) - 0.032)
for lim, hue in ((0.095, DEEP), (0.086, SAND_), (0.076, BLUE)):
    woven = np.where((side_ < lim)[..., None], hue, woven)
woven = np.where(((side_ < 0.076) & (side_ > 0.020 + tooth * 1.1) & (side_ < 0.066))[..., None], RUST, woven)
ends = np.minimum(PY, L_ - PY)
for lim, hue in ((0.080, SAND_), (0.070, RED), (0.045, BLUE), (0.030, DEEP)):
    woven = np.where((ends < lim)[..., None], hue, woven)
# No dye takes evenly: each throw of the weft a little other; worn pale where feet go.
rows_ = np.random.default_rng(5).normal(0, 1, h // 3 + 2)[(np.arange(h) // 3)][:, None]
woven = woven * (1 + 0.075 * rows_ + 0.12 * n(0.25, 4, 31) + 0.10 * n(0.012, 2, 32))[..., None]
worn = soft(0.0, 0.8, n(0.35, 4, 33)) * 0.46 + 0.10
woven = woven + (np.array([0.26, 0.185, 0.115]) - woven) * worn[..., None]
rib = np.abs(np.sin(PX / 0.0042 * math.pi)) * 0.0010 + np.abs(np.sin(PY / 0.0052 * math.pi + np.floor(PX / 0.0042) * math.pi / 2)) * 0.0006
RUG = paint("In_Rug", rough=0.97, both=True, image=picture("rug_colour", woven), normal=picture("rug_bumps", bumps(rib + 0.0008 * n(0.05, 3, 34), (W_, L_)), data=True))
r, c = round(44 * FINE), round(66 * FINE)
a, b = np.meshgrid(np.linspace(0, 1, r), np.linspace(0, 1, c), indexing="ij")
TURN = 0.07
MID = np.array([-0.42, -0.42])
px, py = (a - 0.5) * W_, (b - 0.5) * L_
px = px * (1 + 0.012 * np.sin(b * 9))
gx, gy = MID[0] + px * math.cos(TURN) - py * math.sin(TURN), MID[1] + px * math.sin(TURN) + py * math.cos(TURN)
ruck = 0.017 * np.exp(-((b - 0.70 - 0.10 * a) / 0.035) ** 2) * soft(0.05, 0.4, a) + 0.010 * np.exp(-((b - 0.24 + 0.12 * a) / 0.03) ** 2) * soft(0.9, 0.5, a)
gz = floor(gx, gy) + 0.013 + ruck + 0.004 * lie(a, b, 5, 35)
curl = 0.030 * soft(0.80, 1.0, a) * soft(0.88, 1.0, 1 - b)
cloth_of("In_Rug", np.stack([gx, gy, gz + curl], -1), np.stack([a, b], -1), RUG)
tassels = []
for end in (0, c - 1):
    out = 1 if end else -1
    for k in range(round(46 * FINE)):
        i = (k + 0.5) / round(46 * FINE) * (r - 1)
        at = np.array([np.interp(i, np.arange(r), q[:, end]) for q in (gx, gy, gz + curl)])
        way_ = np.array([-math.sin(TURN), math.cos(TURN)]) * out
        sway = rng.normal(0, 0.012)
        long_ = rng.uniform(0.040, 0.058)
        line = [at + (way_[0] * long_ * t + sway * t * t, way_[1] * long_ * t, -min(at[2] - 0.034, 0.012 * t + curl[int(i), end] * t)) for t in np.linspace(0, 1, 5)]
        tassels.append(tube(line, [0.0030, 0.0022, 0.0026, 0.0024, 0.0012], 5))
join("In_Tassels", tassels, paint("In_Wool", rough=0.97), [np.array([0.36, 0.29, 0.18]) * rng.uniform(0.7, 1.1) for _ in tassels])

step("3 of 5: blankets")
BX, BY, HALF_W, FOOT, TOP_ = 0.50, 0.17, 0.335, 0.17 - 0.945, 0.143


def thrown(name, over, foot_over, back_to, off, material, seed, tint, step_, scale):
    """Laid over the bed. `over`: how far it hangs at the sides, `foot_over` at the foot; it ends at y = `back_to`. As much of it
    as would go under the floor lies on the floor. Where it hangs it falls in folds; at the corners they stand out."""
    half = HALF_W + over
    ns, nt = round(2 * half / step_) + 1, round((back_to - FOOT + foot_over) / step_) + 1
    s, t = np.meshgrid(np.linspace(-half, half, ns), np.linspace(FOOT - foot_over, back_to, nt), indexing="ij")
    ds, dt = np.maximum(np.abs(s) - HALF_W, 0), np.maximum(FOOT - t, 0)
    R = 0.030  # round the edge of the straw, not over a corner of wood
    hang = np.maximum(ds, dt) + 0.35 * np.minimum(ds, dt)
    down = np.where(hang < R * 1.57, R * (1 - np.cos(np.clip(hang / R, 0, 1.57))), R + (hang - R * 1.57))
    out_s = np.where(ds < R * 1.57, R * np.sin(np.clip(ds / R, 0, 1.57)), R)
    out_t = np.where(dt < R * 1.57, R * np.sin(np.clip(dt / R, 0, 1.57)), R)
    most = TOP_ + off - 0.036
    lies = np.maximum(down - most, 0)  # what is left runs out over the floor
    down = np.minimum(down, most)
    side_ = np.sign(s)
    loose = soft(0.02, 0.11, hang)
    q_s = np.sin(t * 27 + 2.2 * noise_(t * 2.1, seed) + side_) + 0.5 * np.sin(t * 47 + side_ * 2 + 3 * noise_(t * 3.3, seed + 1))
    q_t = np.sin(s * 25 + 2.2 * noise_(s * 2.1, seed + 2)) + 0.5 * np.sin(s * 43 + 1)
    flare = 0.55 * np.minimum(ds, dt)
    x = np.sign(s) * (np.minimum(np.abs(s), HALF_W) + out_s + off * (ds > 0) + (lies * 0.85 + 0.015 * q_s * loose + 0.03 * loose) * (ds >= dt) * (ds > 0) + flare * (ds > 0))
    y = np.maximum(t, FOOT) - out_t - off * (dt > 0) - (lies * 0.85 + 0.015 * q_t * loose + 0.03 * loose) * (dt > ds) - flare * (dt > 0)
    lie_ = lie(s, t, 3.0, seed + 5)
    # On the straw: broad soft folds slantwise, sunken where somebody lay.
    bed_ = np.exp(-(np.abs(lie(s, t, 2.6, seed + 6) + 0.25 * lie(s, t, 7, seed + 7)) / 0.10) ** 1.4)
    z = TOP_ + off - down + (0.017 * bed_ + 0.010 * lie_ + 0.004 * lie(s, t, 13, seed + 8)) * (1 - 0.75 * soft(0, 0.05, hang)) - 0.012 * np.exp(-(s / 0.16) ** 2) * (hang == 0)
    z = np.maximum(z, 0.036 + 0.007 * np.abs(lie(s, t, 9, seed + 9)) + off * 0.4)
    at = np.stack([BX + x, y, z], -1)
    for _ in range(3):
        at[1:-1, 1:-1] = (at[1:-1, 1:-1] * 2 + at[:-2, 1:-1] + at[2:, 1:-1] + at[1:-1, :-2] + at[1:-1, 2:]) / 6
    # Never through the straw's edge.
    cloth_of(name, at, np.stack([s, t], -1) / scale, material, tint(s, t))
    return at, s, t


noise_ = lambda q, s: np.array([noise.noise(Vector((float(p), s * 3.7, 0.5))) for p in np.ravel(q)]).reshape(np.shape(q))
M = 256 if QUICK else 512
# Twill, 16 cm of it, over and over: felted wool with hairs.
u, v = np.meshgrid(np.arange(M) / M, np.arange(M) / M)
wrap = lambda cells, s: sum(np.sin(2 * np.pi * (round(kx) * u + round(ky) * v) + ph_) for kx, ky, ph_ in zip(*(lambda g_: (g_.normal(0, cells, 26), g_.normal(0, cells, 26), g_.uniform(0, 6.28, 26)))(np.random.default_rng(s)))) / 5
twill = 0.5 + 0.5 * np.sin(2 * np.pi * (u * 40 + v * 40))
felt = wrap(24, 1)
WOOL = paint("In_Twill", rough=0.97, both=True, image=picture("twill_colour", np.clip(0.72 + 0.05 * twill + 0.09 * felt, 0, 1)[..., None] * np.ones(3)), normal=picture("twill_bumps", bumps(0.00022 * twill + 0.0004 * felt, (0.16, 0.16)), data=True))
BLUEGREY, CREAM = np.array([0.120, 0.150, 0.180]), np.array([0.60, 0.52, 0.38])


def striped(s, t):
    c_ = np.ones((*s.shape, 3)) * BLUEGREY
    for at_, wide in ((0.42, 0.030), (0.34, 0.013), (-0.90, 0.028)):
        c_ = np.where((np.abs(t - at_) < wide)[..., None], CREAM, c_)
    return c_ * (1 + 0.14 * lie(s, t, 5, 61) + 0.10 * lie(s, t, 16, 62))[..., None]


STEP_ = 0.030 if QUICK else 0.015
at, s, t = thrown("Tent_Blanket", 0.175, 0.20, 0.50, 0.012, WOOL, 3, striped, STEP_, 0.16)
# Turned back at the head: the same wool, folded over upon itself, with its hem.
rows, cols = at.shape[:2]
j0 = int(np.argmin(np.abs(t[0] - 0.27)))
part = at[:, j0:][:, ::-1].copy()
q = np.linspace(0, 1, part.shape[1])[None, :, None]
lift = 0.011 + 0.007 * lie(s[:, j0:], t[:, j0:], 6, 71)
centre = np.array([BX, 0, 0.04])
outward = part - centre
outward[..., 1] = 0
outward /= np.linalg.norm(outward, axis=-1, keepdims=True)
part = part + outward * lift[..., None]
roll_ = np.stack([at[:, -1] * (1 - k_) + part[:, 0] * k_ + np.array([0, 0.012, 0.004]) * math.sin(k_ * math.pi) for k_ in np.linspace(0, 1, 6)], 1)
turned = np.concatenate([roll_, part[:, 1:]], 1)
st = np.concatenate([np.repeat(t[:, -1:], 6, 1), t[:, j0:][:, ::-1][:, 1:]], 1)
ss = np.repeat(s[:, :1], turned.shape[1], 1)
cloth_of("In_Turned", turned, np.stack([ss, st], -1) / 0.16, WOOL, np.where((np.abs(st - 0.315) < 0.020)[..., None], CREAM, BLUEGREY * 1.12) * (1 + 0.14 * lie(ss, st, 5, 63))[..., None])

# Knitted: stockinette, 12 stitches across and 16 rows up in 8 cm.
SX, SY = 12, 16
cx, cy = (u * SX) % 1, (v * SY) % 1
leg = np.minimum(np.abs(cx - (0.27 + 0.0 * cy)), np.abs(cx - 0.73))
slant = lambda mid, sgn: np.maximum(0, 1 - ((cx - mid) / 0.25) ** 2) * (0.72 + 0.28 * np.cos(2 * np.pi * (cy - sgn * (cx - mid) * 1.5)))
stitch = np.maximum(slant(0.25, -1), slant(0.75, 1)) ** 0.6
fuzz = wrap(46, 2)
KNIT = paint("In_Knit", rough=0.98, both=True, image=picture("knit_colour", np.clip(0.42 + 0.42 * stitch + 0.06 * fuzz, 0, 1)[..., None] * np.ones(3)), normal=picture("knit_bumps", bumps(0.0008 * stitch + 0.0003 * fuzz, (0.08, 0.08)), data=True))


def knitted(s, t):
    c_ = np.ones((*s.shape, 3)) * np.array([0.52, 0.43, 0.29])
    band = ((t + 3) % 0.150)
    c_ = np.where((band < 0.042)[..., None], np.array([0.330, 0.105, 0.035]), c_)
    c_ = np.where(((band > 0.056) & (band < 0.070))[..., None], np.array([0.062, 0.095, 0.080]), c_)
    return c_ * (1 + 0.12 * lie(s, t, 6, 64))[..., None]


# The same number as the blanket under it, so the same folds, or that comes through.
thrown("In_Throw", 0.125, 0.135, -0.30, 0.028, KNIT, 3, knitted, STEP_, 0.08)

step("4 of 5: map and line")
# The island as somebody drew it, from its own heights: blender/lib/island_chart.npy, every 3 m, [north, east] from -260.
H_ = np.load(HERE / "lib" / "island_chart.npy").astype(float)
w, h = (512, 512)
gi, gj = np.linspace(H_.shape[0] - 1, 0, h), np.linspace(0, H_.shape[1] - 1, w)
i0, j0_ = np.clip(gi.astype(int), 0, H_.shape[0] - 2), np.clip(gj.astype(int), 0, H_.shape[1] - 2)
fi, fj = (gi - i0)[:, None], (gj - j0_)[None]
hi = H_[i0][:, j0_] * (1 - fi) * (1 - fj) + H_[i0 + 1][:, j0_] * fi * (1 - fj) + H_[i0][:, j0_ + 1] * (1 - fi) * fj + H_[i0 + 1][:, j0_ + 1] * fi * fj
hi = hi[::-1]  # a picture's first row is its lowest
n = lambda cells, o, s: fbm(w, h, (cells, cells), o, s)
hi = hi + 0.25 * n(30, 2, 81)
steep = np.hypot(np.gradient(hi, axis=0), np.gradient(hi, axis=1)) + 1e-3
ink = lambda level, wide: soft(wide, wide * 0.4, np.abs(hi - level) / steep)
land = soft(-0.1, 0.1, hi)
paper = np.array([0.56, 0.47, 0.31]) * (1 + 0.09 * n(4, 5, 82) + 0.04 * n(60, 3, 83))[..., None]
paper = paper * (1 - 0.10 * land[..., None] * np.array([0.6, 0.3, 1.2]))
line_ = np.clip(ink(0, 1.7) + sum(0.55 * ink(q_, 0.75) for q_ in range(5, 80, 5)) + sum(0.28 * ink(-q_, 0.7) for q_ in (1.5, 4)), 0, 1)
paper = paper + (np.array([0.075, 0.045, 0.028]) - paper) * (0.85 * line_)[..., None]
pu, pv = np.meshgrid((np.arange(w) + 0.5) / w, (np.arange(h) + 0.5) / h)
spot = lambda north, east: ((east + 260) / 558, (north + 260) / 558)
sx, sy = spot(126, 217)  # a cross in red: here
dx, dy = pu - sx, pv - sy
cross = (np.minimum(np.abs(dx - dy), np.abs(dx + dy)) < 0.005) & (np.maximum(np.abs(dx), np.abs(dy)) < 0.020)
ax_, ay_ = spot(-10, -10)  # and the way there from the cove, dashed
t_ = np.clip(((pu - ax_) * (sx - ax_) + (pv - ay_) * (sy - ay_)) / ((sx - ax_) ** 2 + (sy - ay_) ** 2), 0, 1)
off_ = np.hypot(pu - ax_ - t_ * (sx - ax_), pv - ay_ - t_ * (sy - ay_) - 0.035 * np.sin(t_ * 5.5))
dash = (off_ < 0.0026) & ((t_ * 24) % 1 < 0.6) & (t_ > 0.01) & (t_ < 0.93)
paper = np.where((cross | dash)[..., None], np.array([0.36, 0.035, 0.022]), paper)
crease_ = sum(np.exp(-(np.abs(q_ + 0.003 * n(5, 2, 84)) / 0.004) ** 2) for q_ in (pu - 1 / 3, pu - 2 / 3, pv - 0.5))
stain = np.exp(-((np.hypot(pu - 0.80, pv - 0.22) - 0.085 + 0.004 * n(6, 3, 85)) / 0.007) ** 2)  # where a mug stood
edge_ = soft(0.05, 0.0, np.minimum(np.minimum(pu, 1 - pu), np.minimum(pv, 1 - pv)) + 0.02 * n(12, 3, 86))
paper = paper * (1 - 0.16 * crease_ - 0.28 * stain - 0.30 * edge_)[..., None]
MAP = paint("In_Map", rough=0.92, both=True, image=picture("map_colour", np.clip(paper, 0, 1)), normal=picture("map_bumps", bumps(0.0007 * crease_ + 0.0002 * n(9, 4, 87), (0.36, 0.36)), data=True))
k = round(34 * FINE)
a, b = np.meshgrid(np.linspace(0, 1, k), np.linspace(0, 1, k), indexing="ij")
tent_ = lambda q_, at_: np.abs(((q_ - at_) + 0.5) % 1 - 0.5)
# It lies as it was folded: up along one crease, down along the next, and will not be quite flat.
# Low folds: the lantern stands so near the ground that higher ones left whole strips of it black.
gz = 0.005 * np.abs(((a * 3) % 2) - 1) + 0.003 * np.abs(b * 2 - 1) + 0.002 * lie(a, b, 3, 88) + 0.010 * soft(0.75, 1, a) * soft(0.7, 1, b)
px, py = (a - 0.5) * 0.355, (b - 0.5) * 0.36
turn = -0.38
mx, my = -0.66, 0.46
gx, gy = mx + px * math.cos(turn) - py * math.sin(turn), my + px * math.sin(turn) + py * math.cos(turn)
cloth_of("In_Map", np.stack([gx, gy, 0.040 + gz], -1), np.stack([a, b], -1), MAP)
pencil = tube([(-0.72, 0.36, 0.053), (-0.585, 0.40, 0.055)], 0.0036, 6)
tip = tube([(-0.585, 0.40, 0.055), (-0.571, 0.4041, 0.0552)], [0.0036, 0.0005], 6)
WOOD_ = paint("In_Pencil", rough=0.55)
join("In_Pencil", [pencil, tip], WOOD_, [(0.42, 0.130, 0.020), (0.45, 0.30, 0.16)])

# A line from pole to pole under the ridge, and on it a sock that has been in the sea.
y = np.linspace(-1.27, 1.27, 60)
LINE = lambda y_: 1.50 - 0.055 * (1 - (y_ / 1.27) ** 2)
join("In_Line", [tube(np.stack([0 * y + 0.02 * (1 - (y / 1.27) ** 2), y, LINE(y)], -1), 0.0024, 6, lobes=3, twist=0.03)], paint("In_Cord", (0.36, 0.275, 0.165), 0.95))
for which, (y0, long_, hue, lean_) in enumerate(((0.62, 0.30, (0.42, 0.36, 0.26), 0.80), (0.76, 0.285, (0.40, 0.34, 0.25), 1.05))):
    # A flat tube of knitting, over the line by its cuff, with heel and toe.
    q = np.linspace(0, 1, 34)
    line = np.array([(0.0, 0.0, 0.035 - 0.0 * k_) if k_ == 0 else (0, 0, 0.035 - long_ * k_ / 0.62) if k_ < 0.62 else (0, 0.0, 0) for k_ in q])
    bend_ = np.clip((q - 0.62) / 0.14, 0, 1) * 1.35
    pos = np.array([0.0, 0.0, 0.035])
    pts = []
    for k_ in range(len(q)):
        pts.append(pos.copy())
        pos = pos + np.array([0.0, math.sin(bend_[k_]), -math.cos(bend_[k_])]) * long_ * 1.45 / len(q)
    pts = np.array(pts)
    wide = 0.041 + 0.010 * np.exp(-((q - 0.66) / 0.09) ** 2) - 0.004 * np.exp(-((q - 0.40) / 0.12) ** 2)
    wide = wide * np.sqrt(np.clip(1 - np.clip((q - 0.90) / 0.10, 0, 1) ** 2, 0.02, 1))
    ang = np.arange(18) / 18 * 2 * np.pi
    normal_ = np.stack([0 * q, np.cos(bend_), np.sin(bend_)], -1)
    P = pts[:, None] + normal_[:, None] * (np.cos(ang)[None, :, None] * wide[:, None, None]) + np.array([1.0, 0, 0]) * (np.sin(ang)[None, :, None] * (0.0095 + 0.003 * np.sin(q * 9))[:, None, None])
    P = P + np.array([1.0, 0, 0]) * (0.010 * np.sin(q * 6 + which))[:, None, None]
    P = P.reshape(-1, 3) @ np.array(Matrix.Rotation(lean_, 3, "Z")).T + np.array([0.02, y0, LINE(y0) - 0.012])
    col = np.ones((len(q), 18, 3)) * np.array(hue)
    col[(q < 0.07) | (q > 0.90)] = (0.300, 0.075, 0.030)
    col[(q > 0.10) & (q < 0.13)] = (0.300, 0.075, 0.030)
    U = np.stack([np.broadcast_to(ang / 6.283 * 2, (len(q), 18)), np.broadcast_to((q * long_ * 1.45 / 0.08)[:, None], (len(q), 18))], -1)
    f = [tuple(z_) for z_ in grid_faces(len(q), 18, True)] + [tuple(range(18))[::-1], tuple(range((len(q) - 1) * 18, len(q) * 18))]
    mesh(f"In_Sock_{which}", P, f, U.reshape(-1, 2), col.reshape(-1, 3), KNIT)
    for q_ in (-0.022, 0.022):  # a wooden peg on either side
        p, fa, d = ball((0.02, y0 + q_, LINE(y0) + 0.002), (0.0065, 0.0055, 0.030), rings=8, sides=8, power=(0.4, 0.5))
        mesh(f"In_Peg_{which}_{'a' if q_ < 0 else 'b'}", p, fa, colour=np.ones((len(p), 3)) * (0.34, 0.235, 0.125), material=WOOD_)

# What claude makes is put here as it comes: file, where, turned how far.
for file, (x_, y_, z_), turn in (("boots.glb", (-0.80, -1.10, 0.034), 2.7), ("jumper.glb", (-0.26, 1.00, 0.60), 0.28), ("book.glb", (-0.25, 0.13, 0.040), 0.35)):
    found = next((q_ for q_ in (HERE / file, HERE / "tent" / file) if q_.exists()), None)
    if not found:
        print("not here yet:", file)
        continue
    before = set(bpy.data.objects)
    bpy.ops.import_scene.gltf(filepath=str(found))
    bpy.context.view_layer.update()
    new = [o for o in set(bpy.data.objects) - before]
    for k_, o in enumerate([o for o in new if o.type == "MESH"]):
        o.data.transform(Matrix.Translation((x_, y_, z_)) @ Matrix.Rotation(turn, 4, "Z") @ o.matrix_world)
        o.parent, o.matrix_world = None, Matrix()
        o.name = f"In_{found.stem.title()}_{k_}"
    for o in new:
        if o.type != "MESH":
            bpy.data.objects.remove(o)



def towards_the_light(o):
    """The pages came facing down: the game then lights them from below and they are black. Each piece is
    turned to the side from which it can be seen freely."""
    from mathutils.bvhtree import BVHTree
    b = bmesh.new()
    b.from_mesh(o.data)
    tree = BVHTree.FromBMesh(b)
    free = lambda f, way: tree.ray_cast(f.calc_center_median() + way * 0.0004, way)[0] is None
    left, turned = set(b.faces), 0
    while left:
        part, edge = [], [left.pop()]
        while edge:
            f = edge.pop()
            part.append(f)
            for q_ in {q_ for e in f.edges for q_ in e.link_faces} & left:
                left.discard(q_)
                edge.append(q_)
        if sum(f.calc_area() * (free(f, f.normal) - free(f, -f.normal)) for f in part) < 0:
            bmesh.ops.reverse_faces(b, faces=part)
            turned += 1
    b.to_mesh(o.data)
    b.free()
    bpy.context.view_layer.objects.active = o
    o.select_set(True)
    bpy.ops.mesh.customdata_custom_splitnormals_clear()
    o.data.shade_smooth()
    o.data.set_sharp_from_angle(angle=math.radians(40))
    print(o.name, "pieces turned", turned)


for o in list(scene.objects):
    if o.name.startswith("In_Book"):
        towards_the_light(o)
for m_ in bpy.data.materials:
    if m_.name.startswith("Tent_Book"):
        m_.use_backface_culling = False
# The rucksack of camp.glb, which takes the place of the one there: it stood on a round bottom and seemed to float.
# Now it is broad and heavy below, and dark where it meets the ground.
camp_ = next(q_ for q_ in (HERE / "camp.glb", HERE.parent / "assets" / "things" / "camp.glb") if q_.exists())
before = set(bpy.data.objects)
bpy.ops.import_scene.gltf(filepath=str(camp_))
bpy.context.view_layer.update()
RX, RY = -0.20, 1.02
for o in set(bpy.data.objects) - before:
    if o.type == "MESH" and o.name.startswith("Ruck_"):
        o.data.transform(o.matrix_world); o.parent, o.matrix_world = None, Matrix()
        m_ = len(o.data.vertices); p_ = np.empty(m_ * 3); o.data.vertices.foreach_get("co", p_); p_ = p_.reshape(-1, 3)
        low = soft(0.17, 0.02, p_[:, 2])
        p_[:, 0] = RX + (p_[:, 0] - RX) * (1 + 0.20 * low); p_[:, 1] = RY + (p_[:, 1] - RY) * (1 + 0.26 * low)
        p_[:, 2] -= 0.012 * low
        o.data.vertices.foreach_set("co", p_.ravel())
        layer = o.data.color_attributes[0]; c_ = np.empty(len(layer.data) * 4); layer.data.foreach_get("color", c_); c_ = c_.reshape(-1, 4)
        if layer.domain == "CORNER":
            v_ = np.empty(len(o.data.loops), int); o.data.loops.foreach_get("vertex_index", v_)
        else:
            v_ = np.arange(m_)
        c_[:, :3] *= (0.30 + 0.70 * soft(0.030, 0.115, p_[v_, 2]))[:, None]
        by_ = np.ones((m_, 4)); by_[v_] = c_
        o.data.color_attributes.remove(layer)  # one to a point: kept by faces, shade.py would paint them white
        o.data.color_attributes.new("Color", "FLOAT_COLOR", "POINT").data.foreach_set("color", by_.astype(np.float32).ravel())
        if o.name.startswith("Ruck_Cloth"):
            foot = p_[(p_[:, 2] < 0.05)]
    else:
        bpy.data.objects.remove(o)
from mathutils.kdtree import KDTree
tree_ = KDTree(len(foot))
for i, q_ in enumerate(foot):
    tree_.insert((q_[0], q_[1], 0), i)
tree_.balance()
near_ = lambda x, y: 0.0 if ((x - RX) / 0.17) ** 2 + ((y - RY) / 0.11) ** 2 < 1 else tree_.find((x, y, 0))[2]

step("5 of 5: shade")
for o in scene.objects:
    if not o.data.color_attributes:
        o.data.color_attributes.new("Color", "FLOAT_COLOR", "POINT").data.foreach_set("color", np.ones(len(o.data.vertices) * 4, np.float32))
    o.data.color_attributes.active_color = o.data.color_attributes[0]
    if o.name == "Tent_Groundsheet":
        layer = o.data.color_attributes[0]
        for q_ in o.data.vertices:
            k_ = 0.30 + 0.70 * float(soft(0.0, 0.11, near_(q_.co.x, q_.co.y)))
            layer.data[q_.index].color = [w_ * k_ for w_ in layer.data[q_.index].color[:3]] + [1]
# The bed itself is in camp.glb: something of its size stands in for it.
p, f, d = ball((BX, BY, 0.075), (0.32, 0.93, 0.055), rings=8, sides=14, power=(0.5, 0.5))
bed_in = mesh("Stand_In", p, f)
shading.FAR = 0.35
print("shaded", shading.shade([o for o in scene.objects if o.type == "MESH"]), "shapes")
bpy.data.objects.remove(bed_in)
total = 0
for o in sorted(scene.objects, key=lambda o: o.name):
    o.data.calc_loop_triangles()
    total += len(o.data.loop_triangles)
    print(f"{o.name}: {len(o.data.loop_triangles)} triangles")
    o.select_set(True)
print("triangles", total)
bpy.ops.export_scene.gltf(filepath=str(OUT / "tent_in.glb"), export_format="GLB", use_selection=True, export_yup=True, export_texcoords=True, export_normals=True, export_tangents=True,
                          export_materials="EXPORT", export_image_format="JPEG", export_jpeg_quality=88, export_vertex_color="ACTIVE",
                          export_active_vertex_color_when_no_material=True, export_all_vertex_colors=False, export_animations=False)
slim(str(OUT / "tent_in.glb"))
print(f"tent_in.glb {(OUT / 'tent_in.glb').stat().st_size / 1e6:.1f} MB")
bpy.ops.wm.save_as_mainfile(filepath=str(OUT / "tent_in.blend"), compress=True)
