"""Something to drink on the small shelf by the fireplace (note 73): whisky half drunk, dark rum with a label by hand, a clay jug,
a slim green bottle, a small brown flask, two glasses, one with a last sip, and a cork. After reference/drink and reference/bottle.

    scripts/rhea-blender blender/booze.py --name "Bottles" --to <folder> --with blender/lib --with blender/camp.py --with blender/booze_labels.png --as NAME -- [quick]

Metres; x along the shelf towards the fireplace, y to the wall, z up from the board; the middle is the shelf's. The two teal bottles stand at
x -0.35 and -0.24 already, those of furnish.py. What is of `Glass_...` is drawn by src/world/glass.rs: there the colour of a point says
red how thick (or where the drink stands), green how much dust, blue how milky. So no shade is worked into it."""
import pathlib

exec(open(pathlib.Path(__file__).resolve().parent / "camp.py").read().split("# ---- the canvas ----")[0].split('"""', 2)[2])


def PchipInterpolator(x, y):
    """A smooth line through points that never swings past them (Fritsch and Carlson)."""
    x, y = np.asarray(x, float), np.asarray(y, float)
    h = np.diff(x)
    m = np.diff(y) / h
    d = np.zeros(len(x))
    a, b = 2 * h[1:] + h[:-1], h[1:] + 2 * h[:-1]
    same = m[:-1] * m[1:] > 0
    d[1:-1][same] = ((a + b)[same]) / (a[same] / m[:-1][same] + b[same] / m[1:][same])
    d[0], d[-1] = m[0], m[-1]

    def at(q):
        i = np.clip(np.searchsorted(x, q, "right") - 1, 0, len(h) - 1)
        t = (q - x[i]) / h[i]
        return y[i] * (1 + 2 * t) * (1 - t) ** 2 + h[i] * d[i] * t * (1 - t) ** 2 + y[i + 1] * t * t * (3 - 2 * t) + h[i] * d[i + 1] * t * t * (t - 1)
    return at


SIDES = 32 if QUICK else 56
LABELS = next(p for p in (HERE / "booze_labels.png", pathlib.Path.cwd() / "booze_labels.png", pathlib.Path.cwd() / "blender" / "booze_labels.png") if p.exists())
AT = {"whisky": (0, 0, 360, 420), "rum": (372, 0, 440, 280), "herb": (820, 0, 200, 260), "tag": (372, 292, 230, 96)}


def section(angle, wide, deep, square):
    """Half widths and how square: 2 is round, 8 nearly a box."""
    c, s = np.cos(angle), np.sin(angle)
    r = (np.abs(c) ** square + np.abs(s) ** square) ** (-1 / square)
    return np.stack([wide * c * r, deep * s * r], -1)


def blown(rings, at, turn, seed, uneven=0.006, sides=SIDES):
    """Rings up the outside: half width, half depth, height, squareness, (red, green, blue)."""
    a = np.arange(sides) / sides * 2 * np.pi
    pts, tint = [], []
    for w, d, z, q, c in rings:
        p = section(a, w, d, q)
        p = p * (1 + uneven * np.array([noise.noise(Vector((math.cos(k) * 1.3 + seed, math.sin(k) * 1.3, z * 16))) for k in a]))[:, None]
        pts.append(np.concatenate([p, np.full((sides, 1), z)], 1))
        tint.append(np.ones((sides, 1)) * np.asarray(c, float))
    p = np.concatenate(pts) @ np.array(Matrix.Rotation(turn, 3, "Z")).T + np.array([*at, 0.0])
    faces = [tuple(f) for f in grid_faces(len(rings), sides, True)]
    faces += [tuple(range(sides))[::-1]] if rings[0][0] < 0.004 else []
    faces += [tuple(range((len(rings) - 1) * sides, len(rings) * sides))] if rings[-1][0] < 0.004 else []
    return p, faces, np.concatenate(tint)


def bottle(keys, full, drink, bare, dust, count=None):
    """`keys`: half width, half depth, height, squareness. A smooth line through them; closer rings where it bends and at the drink's edge.
    Under `full` the wall counts as thick as `drink`, over it as `bare`."""
    k = np.array(keys, float)
    s = np.concatenate([[0], np.cumsum(np.hypot(np.diff(k[:, 0]), np.diff(k[:, 2])) + 1e-6)])
    t = np.unique(np.concatenate([np.linspace(a, b, 3 if QUICK else 4, endpoint=False) for a, b in zip(s[:-1], s[1:])] + [[s[-1]]]))
    w, d, z, q = (PchipInterpolator(s, k[:, i])(t) for i in range(4))
    if full:  # two rings at the edge of the drink, a hair apart
        side = int(np.argmax(z > full))
        f = np.interp([full - 0.0008, full + 0.0008], z[side - 1:side + 1], [0, 1])
        for j, g in enumerate(f):
            new = [v[side - 1] + (v[side] - v[side - 1]) * g for v in (w, d, z, q)] if j == 0 else [v_ + 0 for v_ in later]
            if j == 0:
                later = [v[side - 1] + (v[side] - v[side - 1]) * f[1] for v in (w, d, z, q)]
            w, d, z, q = (np.insert(v, side + j, n_) for v, n_ in zip((w, d, z, q), new))
    slope = np.clip(-np.gradient(w, np.arange(len(w))) / (np.hypot(np.gradient(w, np.arange(len(w))), np.gradient(z, np.arange(len(z)))) + 1e-9), 0, 1)
    out = []
    for i in range(len(w)):
        low = z[i] < 0.010  # a thick foot
        red = drink if full and z[i] <= full else bare * (2.6 if low else 1.0)
        out.append((max(w[i], 0.0005), max(d[i], 0.0005), z[i], q[i], (red, dust * slope[i], dust * 0.35 * (0.3 + 0.7 * slope[i]))))
    return out


def label(which, keys, at, turn, low, wide, shift=0.0, tilt=0.0, face=-math.pi / 2):
    """Lies a good millimetre off the wall, for blown glass is uneven, and goes round with it."""
    x0, y0, w_, h_ = AT[which]
    high = wide * h_ / w_
    k = np.array(keys, float)
    up, n, m = int(np.argmax(k[:, 2] > low)), 25, 9
    a = np.linspace(-np.pi, np.pi, 1441) + face
    def round_(z):
        i = np.interp(z, k[:, 2][k[:, 2].argsort()], np.arange(len(k))[k[:, 2].argsort()])
        w, d, q = (np.interp(i, np.arange(len(k)), k[:, j]) for j in (0, 1, 3))
        p = section(a, w + 0.0012, d + 0.0012, q)
        far = np.concatenate([[0], np.cumsum(np.hypot(*np.diff(p, axis=0).T))])
        return p, far - np.interp(face, a, far)
    pts, uvs = [], []
    for j in range(m):
        for i in range(n):
            u, v = i / (n - 1), j / (m - 1)
            along, z = (u - 0.5) * wide + shift, low + v * high
            along, z = along * math.cos(tilt) - (v - 0.5) * high * math.sin(tilt), z + (u - 0.5) * wide * math.sin(tilt)
            p, far = round_(z)
            pts.append((np.interp(along, far, p[:, 0]), np.interp(along, far, p[:, 1]), z))
            uvs.append(((x0 + 1 + u * (w_ - 2)) / 1024, 1 - (y0 + h_ - 1 - v * (h_ - 2)) / 512))
    p = np.array(pts) @ np.array(Matrix.Rotation(turn, 3, "Z")).T + np.array([*at, 0.0])
    papers.append((p, [tuple(f) for f in grid_faces(m, n)], np.array(uvs), np.ones((len(p), 3))))


WHITE = (0.60, 0.08)
papers, whisky, brown, green = [], [], [], []


def solid(part, colour, speckle=0.0, seed=0):
    """Cork, wax, string: on the paper's own picture, where that is white."""
    p, f, d = part
    c = np.asarray(d, float).reshape(len(p), -1) * np.asarray(colour, float)
    if speckle:
        c = c * (1 + speckle * np.array([noise.noise(Vector(q) * 420 + Vector((seed, 0, 0))) + 0.6 * noise.noise(Vector(q) * 1100) for q in p]))[:, None]
    papers.append((p, f, np.ones((len(p), 2)) * WHITE, np.clip(c, 0.004, 1)))


def cork(at, z, r_, out, down=0.012, colour=(0.33, 0.20, 0.10), lean=(0, 0), seed=0):
    rows = [(0.0005, -down), (r_ * 0.90, -down), (r_ * 0.93, 0), (r_ * 1.0, out * 0.6), (r_ * 1.02, out - 0.0015), (r_ * 0.94, out), (0.0005, out + 0.0002)]
    p, f, d = blown([(w, w, y, 2, (1, 1, 1)) for w, y in rows], (0, 0), 0, seed, 0.03, 20)
    p = p + np.stack([p[:, 2] * lean[0], p[:, 2] * lean[1], 0 * p[:, 2]], -1) + (at[0], at[1], z)
    solid((p, f, d), colour, 0.55, seed)


step("1 of 4: the bottles")
# Whisky: flat and square-shouldered, a good half gone.
W_AT, W_TURN = (-0.118, 0.026), 0.10
W = [(0.001, 0.001, 0.0040, 6), (0.028, 0.019, 0.0030, 6), (0.0385, 0.0265, 0.0003, 6), (0.0425, 0.0300, 0.0024, 6), (0.0440, 0.0315, 0.0075, 6), (0.0440, 0.0315, 0.0600, 6), (0.0440, 0.0315, 0.1300, 6),
     (0.0436, 0.0312, 0.1430, 5.5), (0.0410, 0.0295, 0.1530, 4.8), (0.0330, 0.0250, 0.1620, 3.6), (0.0220, 0.0190, 0.1690, 2.6), (0.0155, 0.0150, 0.1770, 2), (0.0140, 0.0140, 0.1870, 2), (0.0138, 0.0138, 0.2060, 2),
     (0.0140, 0.0140, 0.2085, 2), (0.0172, 0.0172, 0.2100, 2), (0.0176, 0.0176, 0.2150, 2), (0.0172, 0.0172, 0.2205, 2), (0.0150, 0.0150, 0.2222, 2), (0.0112, 0.0112, 0.2216, 2), (0.0104, 0.0104, 0.2190, 2)]
whisky.append(blown(bottle(W, 0.098, 0.95, 0.055, 0.55), W_AT, W_TURN, 1))
label("whisky", W, W_AT, W_TURN, 0.022, 0.070, tilt=-0.012)
cork(W_AT, 0.2205, 0.0108, 0.017, lean=(0.06, 0.02), seed=3)
# A dark turned knob on the cork, as better bottles have.
knob = blown([(w, w, z, 2, (1, 1, 1)) for w, z in ((0.0005, 0), (0.0150, 0), (0.0162, 0.0015), (0.0162, 0.0095), (0.0145, 0.0118), (0.0005, 0.0124))], (W_AT[0] + 0.0008, W_AT[1]), 0, 5, 0.004, 28)
solid((knob[0] + (0, 0, 0.2330), knob[1], knob[2]), (0.045, 0.024, 0.014), 0.25)

# Rum: round, broad in the shoulder, brown glass, dipped in red wax.
R_AT = (0.004, 0.030)
R = [(0.001, 0.001, 0.0090, 2), (0.020, 0.020, 0.0060, 2), (0.0330, 0.0330, 0.0003, 2), (0.0385, 0.0385, 0.0022, 2), (0.0400, 0.0400, 0.0080, 2), (0.0402, 0.0402, 0.0600, 2), (0.0408, 0.0408, 0.1200, 2), (0.0404, 0.0404, 0.1350, 2),
     (0.0370, 0.0370, 0.1470, 2), (0.0290, 0.0290, 0.1570, 2), (0.0200, 0.0200, 0.1660, 2), (0.0165, 0.0165, 0.1780, 2), (0.0160, 0.0160, 0.1950, 2), (0.0150, 0.0150, 0.2150, 2), (0.0149, 0.0149, 0.2230, 2), (0.0178, 0.0178, 0.2245, 2),
     (0.0182, 0.0182, 0.2300, 2), (0.0172, 0.0172, 0.2345, 2), (0.0110, 0.0110, 0.2350, 2)]
brown.append(blown(bottle(R, 0.150, 1.0, 0.42, 0.8), R_AT, 0.3, 11, 0.012))
label("rum", R, R_AT, -0.10, 0.045, 0.092, tilt=0.035)
cork(R_AT, 0.2345, 0.0105, 0.008, seed=8)
a = np.arange(40) / 40 * 2 * np.pi
drip = 0.012 + 0.011 * np.clip(np.sin(a * 3 + 0.6) + 0.5 * np.sin(a * 7 + 2) + 0.2, 0, 1.4)
wax = [(np.full(40, 0.0005), np.full(40, 0.2446)), (np.full(40, 0.0095), np.full(40, 0.2443)), (np.full(40, 0.0130), np.full(40, 0.2405)), (np.full(40, 0.0182), np.full(40, 0.2362)), (np.full(40, 0.0197), np.full(40, 0.2300)),
       (np.full(40, 0.0190), np.full(40, 0.2240)), (np.full(40, 0.0166), np.full(40, 0.2225)), (np.full(40, 0.0168), 0.2215 - drip * 0.6), (np.full(40, 0.0171), 0.2215 - drip * 0.95), (np.full(40, 0.0150), 0.2213 - drip)][::-1]
p = np.concatenate([np.stack([np.cos(a) * r_ + R_AT[0], np.sin(a) * r_ + R_AT[1], z], -1) for r_, z in wax])
solid((p, [tuple(f) for f in grid_faces(len(wax), 40, True)], np.ones((len(p), 1))), (0.26, 0.022, 0.014), 0.18)

# The slim green one, a third gone.
G_AT = (0.262, 0.038)
G = [(0.001, 0.001, 0.0160, 2), (0.012, 0.012, 0.0110, 2), (0.0220, 0.0220, 0.0004, 2), (0.0265, 0.0265, 0.0020, 2), (0.0278, 0.0278, 0.0075, 2), (0.0282, 0.0282, 0.0700, 2), (0.0284, 0.0284, 0.1450, 2), (0.0270, 0.0270, 0.1700, 2), (0.0215, 0.0215, 0.1980, 2),
     (0.0160, 0.0160, 0.2250, 2), (0.0132, 0.0132, 0.2500, 2), (0.0122, 0.0122, 0.2780, 2), (0.0121, 0.0121, 0.2850, 2), (0.0146, 0.0146, 0.2864, 2), (0.0149, 0.0149, 0.2900, 2), (0.0143, 0.0143, 0.2945, 2), (0.0098, 0.0098, 0.2950, 2)]
green.append(blown(bottle(G, 0.158, 0.95, 0.42, 0.7), G_AT, 0, 21, 0.010))
label("herb", G, G_AT, 0.12, 0.052, 0.046, tilt=0.01)
cork(G_AT, 0.2945, 0.0092, 0.013, lean=(-0.10, 0.03), seed=13)

# A small brown flask at the end, flat, no label left but its ghost.
F_AT, F_TURN = (0.392, 0.032), -0.35
F = [(0.001, 0.001, 0.0040, 3), (0.024, 0.010, 0.0030, 3), (0.0315, 0.0150, 0.0003, 3), (0.0345, 0.0175, 0.0030, 3), (0.0355, 0.0185, 0.0090, 3), (0.0368, 0.0190, 0.0600, 3), (0.0365, 0.0188, 0.0900, 3), (0.0325, 0.0172, 0.1080, 2.8), (0.0220, 0.0145, 0.1190, 2.4),
     (0.0135, 0.0125, 0.1260, 2), (0.0118, 0.0118, 0.1340, 2), (0.0117, 0.0117, 0.1440, 2), (0.0140, 0.0140, 0.1452, 2), (0.0142, 0.0142, 0.1500, 2), (0.0130, 0.0130, 0.1525, 2), (0.0088, 0.0088, 0.1525, 2)]
brown.append(blown(bottle(F, 0.052, 0.95, 0.36, 0.9), F_AT, F_TURN, 31, 0.012))
cork(F_AT, 0.1520, 0.0082, 0.009, seed=17)

step("2 of 4: the glasses")


def glass(at, r0, r1, high, sip, seed):
    """A heavy foot, a thin lip; outside up, over, and down within."""
    clear, foot = 0.035, 0.13
    out = [(0.0005, 0.0025, foot), (r0 * 0.80, 0.0018, foot), (r0 * 0.95, 0.0003, foot), (r0, 0.0025, foot), (r0 * 1.01, 0.0100, foot), (r0 + (r1 - r0) * 0.3, 0.0150, clear), (r0 + (r1 - r0) * 0.7, high * 0.66, clear), (r1, high - 0.0010, clear), (r1 - 0.0006, high, clear)]
    top = 0.0115 + sip
    r_in = lambda z: r0 + (r1 - r0) * min(1, z / high) - 0.0022
    inn = [(r1 - 0.0016, high - 0.0004, clear), (r_in(high * 0.66), high * 0.66, clear), (r_in(top + 0.0008), top + 0.0008, clear)]
    inn += [(r_in(top) , top, 0.70), (r_in(top) - 0.0010, top - 0.0006, 0.70), (0.0005, top - 0.0006, 0.70)] if sip else [(r_in(0.016), 0.0160, clear), (r_in(0.013) - 0.003, 0.0118, foot), (0.0005, 0.0112, foot)]
    whisky.append(blown([(w, w, z, 2, (c, 0.10, 0.05)) for w, z, c in out + inn], at, 0, seed, 0.004, 40))


glass((-0.052, -0.052), 0.0215, 0.0265, 0.060, 0.0075, 41)
glass((0.196, -0.050), 0.0215, 0.0265, 0.060, 0, 43)
# The cork of the last bottle that was finished.
rows = [(0.0005, -0.011), (0.0085, -0.011), (0.0092, -0.009), (0.0098, 0.008), (0.0090, 0.0105), (0.0005, 0.011)]
p, f, d = blown([(w, w, y, 2, (1, 1, 1)) for w, y in rows], (0, 0), 0, 47, 0.03, 20)
p = p @ np.array(Matrix.Rotation(0.6, 3, "Z") @ Matrix.Rotation(math.pi / 2, 3, "X")).T + (0.034, -0.058, 0.0094)
solid((p, f, d), (0.30, 0.17, 0.085), 0.6, 5)

step("3 of 4: the jug")
J_AT = np.array([0.128, 0.018])
J = [(0.0005, 0.0030), (0.040, 0.0030), (0.050, 0.0004), (0.0545, 0.0030), (0.0562, 0.0090), (0.0570, 0.0400), (0.0572, 0.0800), (0.0572, 0.0980), (0.0585, 0.1005), (0.0580, 0.1040), (0.0535, 0.1200), (0.0430, 0.1370), (0.0300, 0.1500), (0.0205, 0.1590),
     (0.0165, 0.1680), (0.0160, 0.1790), (0.0172, 0.1830), (0.0208, 0.1845), (0.0216, 0.1890), (0.0205, 0.1935), (0.0170, 0.1945), (0.0135, 0.1925), (0.0125, 0.1860)]
k = np.array(J)
s = np.concatenate([[0], np.cumsum(np.hypot(*np.diff(k, axis=0).T))])
t = np.unique(np.concatenate([np.linspace(a_, b_, 5, endpoint=False) for a_, b_ in zip(s[:-1], s[1:])] + [[s[-1]]]))
w, z = PchipInterpolator(s, k[:, 0])(t), PchipInterpolator(s, k[:, 1])(t)
w = w + np.where((z > 0.010) & (z < 0.17), 0.00035 * np.sin(z / 0.0062 * 2 * np.pi), 0)  # the potter's fingers
CREAM, TAN, DARK_ = (np.array(q) for q in ((0.50, 0.40, 0.27), (0.300, 0.125, 0.030), (0.115, 0.042, 0.014)))
p, f, _ = blown([(a_, a_, b_, 2, (1, 1, 1)) for a_, b_ in zip(w, z)], J_AT, 0.4, 51, 0.008)
spots = np.array([(noise.noise(Vector(q) * 26), noise.noise(Vector(q) * 95), noise.noise(Vector(q) * 330)) for q in p])
line_ = p[:, 2] + 0.0065 * spots[:, 0] + 0.002 * spots[:, 1]  # where it was dipped
dip = soft(0.0915, 0.0945, line_)[:, None]
hue = CREAM * (1 + 0.16 * spots[:, :1] + 0.07 * spots[:, 1:2]) * (1 - 0.30 * np.exp(-p[:, 2:3] / 0.007))
thin = np.clip(0.5 + 0.7 * spots[:, :1] + 0.45 * np.sin(p[:, 2:3] / 0.0062 * 2 * np.pi) * 0.35, 0, 1)
hue = hue + ((DARK_ + (TAN - DARK_) * (0.45 + 0.75 * thin)) - hue) * dip
hue = hue * (1 - 0.35 * np.exp(-((line_ - 0.0945) / 0.0022) ** 2))[:, None]
clay = [(p, f, hue)]
# Its ear, from the neck to the shoulder.
bend = np.array([(0.0140, 0.176), (0.0280, 0.1815), (0.0440, 0.1800), (0.0560, 0.1690), (0.0600, 0.1530), (0.0560, 0.1370), (0.0470, 0.1270), (0.0440, 0.1245)])
q = np.linspace(0, len(bend) - 1, 34)
bx, bz = (PchipInterpolator(np.arange(len(bend)), bend[:, i])(q) for i in (0, 1))
EAR = math.radians(-14)
line = np.stack([J_AT[0] + bx * math.cos(EAR), J_AT[1] + bx * math.sin(EAR), bz], -1)
thick = 0.0056 + 0.0030 * np.exp(-(q / 0.7) ** 2) + 0.0036 * np.exp(-((q - q[-1]) / 0.6) ** 2)
p, f, d = tube(line, thick, 14)
clay.append((p, f, TAN * (0.72 + 0.30 * np.array([noise.noise(Vector(v) * 60) for v in p]))[:, None]))
cork(J_AT, 0.1925, 0.0126, 0.016, colour=(0.27, 0.155, 0.075), lean=(0.05, -0.08), seed=23)
# A tag on a string, hanging down in front.
loop = [(J_AT[0] + 0.0178 * math.cos(v), J_AT[1] + 0.0178 * math.sin(v), 0.1745 + 0.001 * math.sin(3 * v)) for v in np.linspace(0, 2 * math.pi, 28)]
solid(tube(loop, 0.0009, 6), (0.30, 0.23, 0.14))
on = lambda z_: float(np.interp(z_, k[5:15, 1], k[5:15, 0]))
face = -math.pi / 2 - 0.16
fall = [np.array([J_AT[0] + math.cos(face) * (max(on(z_), 0.0170) + 0.0012), J_AT[1] + math.sin(face) * (max(on(z_), 0.0170) + 0.0012), z_]) for z_ in np.linspace(0.1745, 0.1290, 12)]
solid(tube(fall, 0.0009, 6), (0.30, 0.23, 0.14))
x0, y0, w_, h_ = AT["tag"]
TW, TH = 0.050, 0.021
pts, uvs = [], []
for j in range(5):
    for i in range(12):
        u, v = i / 11, j / 4
        g = 0.10 + 0.16  # it hangs askew from its hole
        lx, lz = (u * TW - 0.0035), (v - 0.5) * TH
        lx, lz = lx * math.cos(-g) - lz * math.sin(-g), lx * math.sin(-g) + lz * math.cos(-g)
        zz = 0.1275 + lz
        ang = face + lx / 0.056
        rr = max(on(max(zz, 0.09)), 0.0578) + 0.0016 + 0.004 * u * u
        pts.append((J_AT[0] + math.cos(ang) * rr, J_AT[1] + math.sin(ang) * rr, zz))
        uvs.append(((x0 + 1 + u * (w_ - 2)) / 1024, 1 - (y0 + h_ - 1 - v * (h_ - 2)) / 512))
papers.append((np.array(pts), [tuple(q_) for q_ in grid_faces(5, 12)], np.array(uvs), np.ones((60, 3))))

step("4 of 4: together")
join("Booze_Jug", clay, paint("Booze_Glaze", rough=0.24))
sheet = bpy.data.images.load(str(LABELS))
sheet.pack()
pts, faces, uvs, tint, first = [], [], [], [], 0
for p, f, uv, c in papers:
    pts.append(p); uvs.append(uv); tint.append(c)
    faces += [tuple(i + first for i in one) for one in f]
    first += len(p)
mesh("Booze_Papers", np.concatenate(pts), faces, np.concatenate(uvs), np.concatenate(tint), paint("Booze_Paper", rough=0.80, image=sheet, both=True))
for name, parts, look in (("Booze_Whisky", whisky, "Glass_Whisky"), ("Booze_Brown", brown, "Glass_Brown"), ("Booze_Green", green, "Glass_Green")):
    join(name, parts, paint(look, rough=0.1))
for o in scene.objects:
    o.data.color_attributes.active_color = o.data.color_attributes[0]
# A board under it and the wall behind while the shade is worked out.
for name, size, at in (("Shelf_Board", (0.95, 0.277, 0.03), (0, 0, -0.0152)), ("Shelf_Wall", (2.0, 0.02, 1.2), (0, 0.15, 0))):
    bpy.ops.mesh.primitive_cube_add(size=1, location=at)
    bpy.context.object.name, bpy.context.object.scale = name, size
shading.FAR = 0.10
print("shaded", shading.shade([o for o in scene.objects if o.name in ("Booze_Jug", "Booze_Papers")]), "shapes")
for o in [o for o in scene.objects if o.name.startswith("Shelf_")]:
    bpy.data.objects.remove(o)
total = 0
bpy.ops.object.select_all(action="DESELECT")
for o in sorted(scene.objects, key=lambda o: o.name):
    o.data.calc_loop_triangles()
    total += len(o.data.loop_triangles)
    print(f"{o.name}: {len(o.data.loop_triangles)} triangles")
    o.select_set(True)
print("triangles", total)
bpy.ops.export_scene.gltf(filepath=str(OUT / "booze.glb"), export_format="GLB", use_selection=True, export_yup=True, export_texcoords=True, export_normals=True, export_tangents=False,
                          export_materials="EXPORT", export_image_format="JPEG", export_jpeg_quality=90, export_vertex_color="ACTIVE",
                          export_active_vertex_color_when_no_material=True, export_all_vertex_colors=False, export_animations=False)
slim(str(OUT / "booze.glb"))
print(f"booze.glb {(OUT / 'booze.glb').stat().st_size / 1e6:.2f} MB")
bpy.ops.wm.save_as_mainfile(filepath=str(OUT / "booze.blend"), compress=True)
