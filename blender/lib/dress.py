"""What Mara wears, and her hands: after reference/coat and reference/person.
Metres, y the way she faces."""

import numpy as np
from land import mix, smooth
from sculpt import Clay, cut, join, keep, melt, noise3
from face import SKIN, bump, strands

OCHRE, NAVY, CREAM = np.array((0.335, 0.170, 0.036)), np.array((0.026, 0.042, 0.066)), np.array((0.43, 0.355, 0.235))
HAIR, HORN, DENIM = np.array((0.130, 0.082, 0.050)), np.array((0.035, 0.020, 0.012)), np.array((0.040, 0.052, 0.075))
SHOULDER, ELBOW, WRIST = (0.158, -0.014, 1.338), (0.216, -0.030, 1.092), (0.083, 0.205, 1.166)
MUG = (0.0, 0.293)
BUTTONS = [(0.030, z) for z in (1.295, 1.185, 1.060, 0.935, 0.810)]


def g(p, size, seed=1):
    return noise3(p[:, 0] / size, p[:, 1] / size, p[:, 2] / size, seed)[:, None]


def dark(p, n):
    return 0.78 + 0.22 * np.clip(n[:, 2:3] + 0.6, 0, 1)


def ridge(a):
    """Cloth folds with a crest and a wide valley, not like a wave."""
    return (1 - np.abs(np.sin(a))) ** 1.6


def edge(z):
    """Where the coat closes: it wanders."""
    return 0.030 + 0.004 * np.sin(z * 6) - 0.010 * smooth(0.95, 0.45, z)


def coat():
    s = Clay((-0.315, -0.215, 0.385), (0.315, 0.300, 1.475), 0.0068)
    turn, down = np.arctan2(s.x, s.y), np.clip((1.08 - s.z) / 0.66, 0, 1)
    # Hangs from the hips in folds of different depth, none of them all the way up.
    sway = s.noise(0.34, 2) * 1.5
    fold = ridge(turn * 2.5 + 0.7 + sway) * 0.9 + ridge(turn * 4.0 - 1.1 + sway * 1.4) * 0.6 - 0.45
    wide, deep = mix(0.150, 0.212, down**0.9), mix(0.118, 0.172, down**0.9)
    q = np.hypot(s.x / wide, (s.y + 0.010 - 0.012 * down) / deep)
    hem = 0.425 + 0.010 * np.sin(turn * 2 + 1) + 0.006 * fold
    skirt = keep((q - 1) * np.minimum(wide, deep) * 0.92 - fold * 0.017 * down**0.8, keep(s.z - 1.10, hem - s.z))
    chest = melt(s.ball((0, -0.006, 1.215), (0.160, 0.122, 0.225)), s.ball((0, 0.022, 1.255), (0.128, 0.104, 0.110)), 0.05)
    yoke = s.limb([(-0.152, -0.018, 1.342), (-0.060, -0.022, 1.402), (0.060, -0.022, 1.402), (0.152, -0.018, 1.342)], [0.051, 0.048, 0.048, 0.051])
    body = melt(melt(chest, yoke, 0.060), skirt, 0.070)
    # Creases from the top button to the armpits, and across the small of the back.
    for x, tilt in ((-1, 1.0), (1, 1.25)):
        for k in range(3):
            pull = s.limb([(x * 0.030, 0.118, 1.265 - k * 0.030), (x * 0.135, 0.075, 1.290 - k * 0.045 * tilt)], [0.0, 0.0])
            body = body - 0.0035 * bump(pull, 0.0085) + 0.0022 * bump(pull - 0.016, 0.008)
    arms = None
    for x in (-1, 1):
        at = lambda p: (x * p[0], p[1], p[2])
        upper = s.limb([at(SHOULDER), at(ELBOW)], [0.0540, 0.0530])
        fore = s.limb([at(ELBOW), at(WRIST)], [0.0530, 0.0455])
        arm = melt(upper, fore, 0.026)
        # Cloth is squeezed inside the elbow and drawn tight outside it.
        bend = np.sqrt((s.x - x * ELBOW[0]) ** 2 + (s.y - ELBOW[1]) ** 2 + (s.z - ELBOW[2]) ** 2)
        along = (s.y - ELBOW[1]) * 0.75 + (ELBOW[2] - s.z) * 0.9
        arm = arm - 0.0085 * ridge(along * 62 + s.noise(0.09, 4 + x) * 1.2) * np.exp(-((bend / 0.105) ** 2)) + 0.003 * np.exp(-((bend / 0.105) ** 2))
        # Up the arm the sleeve twists a little, down the fore-arm it slides into rings.
        arm = arm - 0.0042 * ridge(s.z * 30 + s.y * 24 * x + s.noise(0.12, 7) * 1.6) * smooth(1.10, 1.17, s.z) * smooth(1.36, 1.30, s.z)
        cuffed = (s.y - WRIST[1]) * 0.80 - x * (s.x - x * WRIST[0]) * 0.52
        arm = arm - 0.0050 * bump(cuffed + 0.018, 0.022)  # turned back cuff
        arm = cut(arm, s.limb([at(WRIST), at((0.050, 0.262, 1.182))], [0.033, 0.036]), 0.003)
        arms = arm if arms is None else join(arms, arm)
        hole = np.abs(x * s.x - 0.150 - 0.10 * (1.36 - s.z)) * 0.9
        body = body + 0.0040 * bump(hole, 0.006) * smooth(1.18, 1.24, s.z)  # where the sleeve is sewn in
    body = melt(body, arms, 0.034)
    # Closed left over right: an edge you could get your fingers under.
    lap = edge(s.z)
    front = (s.y > 0.02) * (s.z < 1.340)
    body = body - 0.0065 * smooth(lap + 0.004, lap - 0.003, s.x) * smooth(lap - 0.085, lap - 0.055, s.x) * front
    body = body + 0.0050 * bump(s.x - lap - 0.006, 0.005) * front
    # Pockets with flaps, set where hands would find them.
    for x in (-1, 1):
        u, v = x * s.x - 0.105, s.z - 0.870 - 0.10 * (x * s.x - 0.105)
        box = np.maximum(np.abs(u) - 0.062, np.abs(v) - 0.075)
        flap = np.maximum(np.abs(u) - 0.066, np.abs(v - 0.062) - 0.024 - 0.05 * np.clip(0.03 - np.abs(u), 0, 1))
        face = s.y > 0.02
        body = body - 0.0050 * smooth(0.003, -0.004, box) * face - 0.0055 * smooth(0.003, -0.004, flap) * face
    # A wide collar, standing at the back, laid open in front.
    collar = s.ring((0, -0.016, 1.418), (0.080, 0.074), 0.0125, 2.7)
    collar = cut(collar, s.ball((0, 0.105, 1.450), (0.060, 0.075, 0.085)), 0.008)
    for x in (-1, 1):
        leaf = s.limb([(x * 0.078, 0.010, 1.428), (x * 0.088, 0.070, 1.375), (x * 0.052, 0.112, 1.318)], [0.022, 0.030, 0.014])
        sheet = np.abs(s.y - (0.052 + 0.62 * (1.400 - s.z) + 0.10 * (0.08 - np.abs(s.x)))) - 0.0070
        collar = melt(collar, keep(leaf, sheet), 0.010)
    body = join(melt(body, collar, 0.005), body)
    body = body + s.noise(0.110, 5) * 0.0050 + s.noise(0.045, 6) * 0.0022 - 0.0030 * ridge(s.z * 26 + s.x * 17 + s.noise(0.10, 13) * 3.0) * smooth(0.95, 1.12, s.z)
    body = cut(body, s.ball((0, 0.0, 0.34), (0.180, 0.140, 0.30)), 0.008)  # hollow under the hem

    def dye(p, n):
        x, y, z = p[:, 0:1], p[:, 1:2], p[:, 2:3]
        c = OCHRE * (1 + g(p, 0.12) * 0.13 + g(p, 0.018, 3) * 0.09 + g(p, 0.007, 4) * 0.07)
        c = mix(c, c * np.array((0.42, 0.45, 0.60)), smooth(0.66, 0.42, z + 0.05 * g(p, 0.08, 9)) * 0.75)  # wet hem
        pale = np.array((0.47, 0.315, 0.135))
        rubbed = np.exp(-(((np.abs(x) - ELBOW[0]) ** 2 + (y + 0.055) ** 2 + (z - ELBOW[2]) ** 2) / 0.0035))
        c = mix(c, pale, np.clip(rubbed + smooth(0.30, 0.75, g(p, 0.06, 12)) * 0.45, 0, 1) * 0.55)
        stitch = lambda d: bump(d, 0.0038)
        front = (y > 0.02) & (z < 1.34)
        lap = edge(z)
        lines = stitch(x - lap - 0.005) * front * 1.2 + 0.6 * stitch(x - lap + 0.022) * front
        u, v = np.abs(x) - 0.105, z - 0.870 - 0.10 * (np.abs(x) - 0.105)
        box = np.maximum(np.abs(u) - 0.062, np.abs(v) - 0.075)
        flap = np.maximum(np.abs(u) - 0.066, np.abs(v - 0.062) - 0.024 - 0.05 * np.clip(0.03 - np.abs(u), 0, 1))
        lines = lines + (stitch(box) + stitch(flap) * 1.2) * (y > 0.02)
        lines = lines + stitch(np.abs(x) - 0.150 - 0.10 * (1.36 - z)) * smooth(1.18, 1.24, z) * 0.8
        c = c * (1 - 0.55 * np.clip(lines, 0, 1))
        grime = smooth(0.25, 0.8, g(p, 0.085, 19) + 0.45 * g(p, 0.03, 20)) * (0.35 + 0.65 * smooth(0.10, 0.04, np.minimum(np.abs(v - 0.05) + np.abs(u) * 0.3, np.abs(x - lap))))
        c = mix(c, c * np.array((0.50, 0.47, 0.45)), grime * 0.75)
        salt = smooth(0.62, 0.85, g(p, 0.045, 15)) * smooth(0.95, 0.55, z)
        return mix(c, np.array((0.46, 0.42, 0.36)), salt * 0.30) * dark(p, n)

    return s.mesh("coat", body, dye, faces=19000), s, body


def buttons(s, body):
    """Horn, sewn on through four holes, sitting on the cloth wherever that is."""
    out = None
    c = Clay((0.000, 0.080, 0.780), (0.062, 0.200, 1.325), 0.0022)
    for x, z in BUTTONS:
        i, k = (int(round((v - lo) / s.step)) for v, lo in ((x - 0.018, s.lo[0]), (z, s.lo[2])))
        column = body[i, :, k]
        y = s.lo[1] + s.step * np.max(np.nonzero(column < 0)[0]) + 0.0035
        r = np.hypot(c.x - (x - 0.018), c.z - z)
        disc = keep(r - 0.0125, np.abs(c.y - y) - 0.0026) - 0.0008
        disc = disc + 0.0014 * bump(r - 0.0080, 0.0020) * -1
        for a in (0.4, 1.97, 3.54, 5.11):
            disc = cut(disc, np.hypot(c.x - (x - 0.018) - 0.0030 * np.cos(a), c.z - z - 0.0030 * np.sin(a)) - 0.0012)
        out = disc if out is None else join(out, disc)
    return c.mesh("buttons", out, lambda p, n: HORN * (1.6 + g(p, 0.006) * 1.0), "PaintWet", faces=1100)


def scarf():
    s = Clay((-0.150, -0.150, 1.085), (0.150, 0.195, 1.530), 0.0046)
    turn = np.arctan2(s.x, s.y + 0.01)
    low = s.ring((0, -0.006, 1.425), (0.079, 0.074), 0.0250, 1.15)
    high = s.limb([(-0.078, -0.040, 1.466), (-0.076, 0.030, 1.458), (-0.030, 0.082, 1.440), (0.032, 0.086, 1.424), (0.078, 0.036, 1.436), (0.074, -0.040, 1.462), (0, -0.086, 1.474), (-0.078, -0.040, 1.466)],
                  [0.021, 0.024, 0.027, 0.028, 0.025, 0.021, 0.021, 0.021])
    knot = s.ball((0.022, 0.108, 1.405), (0.032, 0.024, 0.032))
    tails = None
    for x0, x1, x2, end, off in ((0.034, 0.056, 0.060, 1.130, 0.0), (0.004, -0.010, -0.016, 1.215, -0.010)):
        run = s.limb([(x0, 0.112, 1.392), (x1, 0.140 + off, 1.300), (x2, 0.142 + off, end)], [0.026, 0.033, 0.036])
        flat = keep(run, np.abs(s.y - (0.108 + (0.036 + off) * smooth(1.400, 1.300, s.z)) + 0.006 * np.sin(s.x * 70 + s.z * 12)) - 0.0085)
        fringe = end + 0.016 + 0.014 * ridge(s.x * 380) * -1 + 0.004 * np.sin(s.x * 55)
        flat = keep(flat, fringe - s.z)
        tails = flat if tails is None else join(tails, flat)
    wool = melt(melt(join(low, high), knot, 0.012), tails, 0.008)
    # Wide ribs that run along it, squeezed where it is wound.
    wound = smooth(1.37, 1.40, s.z)
    rib = mix(np.sin(s.x * 330), np.sin(s.z * 300 + turn * 2.4 + s.noise(0.06) * 1.6), wound)
    wool = wool - 0.0016 * rib + s.noise(0.032, 8) * 0.0034

    def knit(p, n):
        z = p[:, 2:3]
        c = CREAM * (1 + g(p, 0.006) * 0.15 + g(p, 0.05, 4) * 0.12)
        loops = 0.86 + 0.14 * np.sin(z * 900) * np.sin(p[:, 0:1] * 660)
        band = np.clip(bump(z - 1.180, 0.0085) * 1.3 + bump(z - 1.205, 0.0050) * 1.2, 0, 1)
        return mix(c, np.array((0.180, 0.040, 0.030)), band * smooth(1.30, 1.28, z)) * loops * dark(p, n)

    return s.mesh("scarf", wool, knit, "PaintWool", faces=9000)


def cap():
    """Rib knitted, its edge folded up twice, sitting on the tops of the ears."""
    s = Clay((-0.112, -0.138, 1.600), (0.112, 0.114, 1.770), 0.0027)
    turn = np.arctan2(s.x, s.y + 0.012)
    crown = s.ball((0.002, -0.018, 1.648), (0.0835, 0.1025, 0.086))
    crown = melt(crown, s.ball((0.006, -0.040, 1.716), (0.046, 0.054, 0.034)), 0.040)  # stands off the head
    tilt = s.z - 1.6335 - (s.y + 0.02) * 0.085 - 0.004 * np.sin(turn + 0.6)
    crease = 0.0034 * ridge(turn * 2 + 0.5 + s.z * 9) * smooth(1.690, 1.735, s.z)
    knit = keep(crown + crease - np.sin(turn * 58) * 0.0012, -tilt)
    fold = s.ball((0.001, -0.016, 1.648), (0.0905, 0.1100, 0.150)) - np.sin(turn * 58) * 0.0017
    fold = keep(fold, np.abs(tilt - 0.0215 - 0.002 * np.sin(turn * 3)) - 0.0225)
    hat = melt(knit, fold - 0.001, 0.0045) + s.noise(0.030, 3) * 0.0016
    hat = cut(hat, s.ball((0, -0.012, 1.618), (0.0770, 0.0970, 0.082)))

    def wool(p, n):
        turn = np.arctan2(p[:, 0:1], p[:, 1:2] + 0.012)
        return NAVY * (1 + g(p, 0.007) * 0.22 + g(p, 0.04, 6) * 0.14 + 0.34 * np.sin(turn * 58)) * (0.88 + 0.12 * np.sin(p[:, 2:3] * 1500)) * dark(p, n)

    return s.mesh("cap", hat, wool, "PaintWool", faces=9500)


def hair():
    """Under the cap, tied low: a dull mass beneath, and over it locks and
    single strands, swept back over the ears; some the wind has pulled out."""
    s = Clay((-0.108, -0.158, 1.440), (0.108, 0.098, 1.668), 0.0026)
    mass = keep(s.ball((0, -0.022, 1.614), (0.0745, 0.0880, 0.0880)), s.y - 0.010 + 0.45 * (1.625 - s.z))
    mass = melt(mass, s.ball((0, -0.108, 1.545), (0.034, 0.028, 0.030)), 0.020)
    mass = mass - np.sin(s.x * 520 + s.z * 160 + s.noise(0.026) * 4) * 0.0008
    mass = cut(mass, s.ball((0, -0.010, 1.470), (0.052, 0.050, 0.060)), 0.008)
    under = s.mesh("hair", mass, lambda p, n: HAIR * 0.62 * (1 + 0.35 * np.sin(p[:, 0:1] * 520 + p[:, 2:3] * 160)) * dark(p, n), "PaintWool", faces=2600)

    def on(turn, z, off):
        """On her head, `turn` from straight ahead, `off` metres out: over the
        ear, and behind it out to where the mass beneath lies."""
        k = np.sqrt(np.clip(1 - ((z - 1.632) / 0.105) ** 2, 0.2, 1))
        back = smooth(np.radians(80), np.radians(150), turn)
        off = off + 0.0065 * bump(turn - np.radians(97), 0.32) * smooth(1.632, 1.612, z) + 0.0045 * back
        return np.array(((0.0735 * k + off) * np.sin(turn), -0.012 + ((0.0930 + 0.004 * back) * k + off) * np.cos(turn), z))

    r, locks = np.random.default_rng(5), []
    tint = lambda: (HAIR * r.uniform(0.75, 1.55) if r.random() > 0.09 else np.array((0.24, 0.20, 0.165)) * r.uniform(0.7, 1.1))
    for side in (-1, 1):
        for i in range(190):            # swept back
            a0, a1 = np.radians(r.uniform(38, 92)), np.radians(r.uniform(150, 176))
            drop, off, wave = r.uniform(-0.030, 0.006), r.uniform(0.0025, 0.0065), r.uniform(0, 6.3)
            P = []
            for k in np.linspace(0, 1, 9):
                turn = a0 + (a1 - a0) * k
                z = 1.6620 - 0.044 * smooth(np.radians(35), np.radians(100), turn) - 0.066 * smooth(np.radians(85), np.radians(172), turn) + drop * np.sin(np.pi * min(k * 1.2, 1))
                q = on(turn, z + 0.0012 * np.sin(k * 9 + wave), off * (0.7 + 0.3 * np.sin(k * 7 + wave)))
                P.append(q * (side, 1, 1))
            P = np.array(P)
            wide = r.uniform(0.0012, 0.0042) * np.array([0.8, 1, 1, 1, 1, 1, 0.9, 0.7, 0.4])
            locks.append((P, P - (0, -0.012, 1.60), wide, tint() * np.linspace(1.0, 0.75, 9)[:, None]))
        for i in range(13):             # loose, before the ear and down the cheek
            a0 = np.radians(r.uniform(50, 84))
            low, blow, wave = r.uniform(1.500, 1.566), r.uniform(-0.12, 0.26), r.uniform(0, 6.3)
            P = []
            for k in np.linspace(0, 1, 9):
                turn = a0 + blow * k**1.5 + 0.035 * np.sin(k * 5 + wave)
                P.append(on(turn, 1.660 + (low - 1.660) * k, 0.0085 + 0.0080 * k * (0.5 + 0.5 * np.sin(k * 3 + wave))) * (side, 1, 1) * (1 - 0.10 * k * (low < 1.55), 1, 1))
            P = np.array(P)
            locks.append((P, P - (0, -0.012, 1.60), r.uniform(0.0006, 0.0017) * np.linspace(1, 0.35, 9), HAIR * r.uniform(0.8, 1.4)))
    for i in range(70):                 # wound into the knot at the back
        tip, spin = r.uniform(0.10, 0.98), r.uniform(0, 6.3)
        P = []
        for k in np.linspace(0, 1, 8):
            a, q = spin + 2.1 * k, np.sqrt(1 - (0.25 + 0.7 * tip * (0.6 + 0.4 * k)) ** 2)
            P.append((0.0365 * q * np.cos(a), -0.108 - 0.0300 * (0.25 + 0.7 * tip * (0.6 + 0.4 * k)), 1.545 + 0.0330 * q * np.sin(a)))
        P = np.array(P)
        locks.append((P, P - (0, -0.100, 1.545), r.uniform(0.0025, 0.0055) * np.array([0.5, 0.9, 1, 1, 1, 1, 0.9, 0.5]), tint()))
    return under, strands("hair", locks)


def hands():
    """Round a warm mug, right over left; no finger bent like its neighbour."""
    s = Clay((-0.108, 0.196, 1.110), (0.108, 0.350, 1.262), 0.0021)
    both, nails = None, None
    for x in (-1, 1):
        at = lambda a, b, c: (x * a, b, c - (0.005 if x < 0 else 0))
        h = melt(s.ball(at(0.0630, 0.2620, 1.1840), (0.0165, 0.0360, 0.0370)), s.limb([at(0.0860, 0.2120, 1.1690), at(0.0690, 0.2420, 1.1790)], [0.0235, 0.0245]), 0.018)
        h = melt(h, s.ball(at(0.0540, 0.2500, 1.2020), (0.0140, 0.0220, 0.0170)), 0.012)  # ball of the thumb
        for i, (long, thick) in enumerate(((0.94, 1.0), (1.03, 1.03), (0.98, 0.98), (0.80, 0.86))):
            z = 1.2120 - i * 0.0168 + 0.0015 * np.sin(i * 2.1 + x)
            k1 = at(0.0640, 0.2880, z)
            k2 = at(0.0545, 0.2880 + 0.0300 * long, z - 0.0005 - 0.0010 * i)
            k3 = at(0.0345, 0.2930 + 0.0440 * long, z - 0.0020)
            tip = at(0.0345 - 0.0205 * long, 0.2950 + 0.0465 * long, z - 0.0035)
            finger = s.limb([k1, k2, k3, tip], [0.0092 * thick, 0.0084 * thick, 0.0076 * thick, 0.0064 * thick])
            finger = melt(finger, s.ball(k1, 0.0106 * thick), 0.006)
            finger = melt(finger, s.ball(k2, 0.0091 * thick), 0.004)
            h = melt(h, finger, 0.0036)
        for i in range(3):  # tendons
            h = melt(h, s.limb([at(0.0790, 0.2420, 1.1990 - i * 0.0130), at(0.0745, 0.2860, 1.2070 - i * 0.0165)], [0.0030, 0.0036]), 0.009)
        thumb = s.limb([at(0.0560, 0.2440, 1.2070), at(0.0500, 0.2590, 1.2280), at(0.0330, 0.2580, 1.2420), at(0.0190, 0.2565, 1.2455)], [0.0125, 0.0102, 0.0092, 0.0074])
        h = melt(h, thumb, 0.007)
        both = h if both is None else join(both, h)

    def skin(p, n):
        c = SKIN * np.array((0.98, 0.92, 0.88)) * (1 + g(p, 0.010) * 0.10 + g(p, 0.004, 3) * 0.06)
        x, y, z = np.abs(p[:, 0:1]), p[:, 1:2], p[:, 2:3]
        cold = np.clip(bump(np.hypot(x - 0.066, y - 0.288), 0.011) + bump(np.hypot(x - 0.052, y - 0.319), 0.009) + smooth(0.030, 0.014, x), 0, 1)
        c = mix(c, np.array((0.52, 0.185, 0.130)), cold * 0.50)
        c = mix(c, c * 0.72, smooth(0.45, 0.8, g(p, 0.006, 11)) * 0.35)
        return c * dark(p, n)

    out = [s.mesh("hands", both, skin, "PaintSkin", faces=9500)]
    side = np.hypot(s.x, s.y - MUG[1])
    lip = s.z - 1.2380
    mug = keep(side - 0.0420 - 0.0006 * np.sin(s.z * 140), np.abs(s.z - 1.190) - 0.0480) - 0.0006
    mug = cut(mug, keep(side - 0.0378, 1.2200 - s.z), 0.0015)

    def enamel(p, n):
        r, z = np.hypot(p[:, 0:1], p[:, 1:2] - MUG[1]), p[:, 2:3]
        c = np.array((0.52, 0.50, 0.45)) * (1 + g(p, 0.02) * 0.05)
        c = np.where((z > 1.2335) | (smooth(0.72, 0.80, g(p, 0.012, 41)) > 0.5), NAVY * 1.3, c)
        return np.where((r < 0.0372) & (z < 1.2225), np.array((0.070, 0.022, 0.006)), c)

    out.append(s.mesh("mug", mug, enamel, "PaintWet", faces=1800))
    return out


def legs():
    s = Clay((-0.185, -0.125, -0.008), (0.185, 0.215, 0.560), 0.0062)
    cloth, boots = None, None
    for x in (-1, 1):
        out = 0.008 if x > 0 else 0.0
        leg = s.limb([(x * 0.083, -0.012, 0.215), (x * 0.080, 0.004, 0.55)], [0.055, 0.076])
        leg = leg - 0.0060 * ridge(s.z * 34 + s.x * 14 * x + s.noise(0.07, 5)) * smooth(0.40, 0.24, s.z)
        leg = keep(leg, 0.205 - s.z)
        shaft = s.limb([(x * 0.084, -0.022, 0.070), (x * 0.083, -0.012, 0.235)], [0.047, 0.066])
        foot = melt(s.limb([(x * 0.086, -0.045, 0.040), (x * (0.095 + out), 0.060, 0.038), (x * (0.104 + out), 0.135, 0.033)], [0.041, 0.043, 0.037]), shaft, 0.045)
        boot = keep(foot - 0.003 * ridge(s.y * 50 + s.z * 60) * bump(s.y - 0.035, 0.04) * (s.z < 0.12), s.z - 0.250)
        top = keep(np.abs(np.hypot(s.x - x * 0.083, s.y + 0.012) - 0.069) - 0.004, np.abs(s.z - 0.240) - 0.010) - 0.002
        sole = keep(foot - 0.0050, s.z - 0.020)
        boot = keep(join(boot, top, sole), -s.z)
        cloth = leg if cloth is None else join(cloth, leg)
        boots = boot if boots is None else join(boots, boot)
    leather = lambda p, n: np.where(p[:, 2:3] < 0.021, np.array((0.020, 0.017, 0.014)), mix(np.array((0.052, 0.033, 0.022)), np.array((0.20, 0.17, 0.13)), smooth(0.35, 0.8, g(p, 0.03, 4)) * smooth(0.14, 0.03, p[:, 2:3]) * 0.6)) * (1 + g(p, 0.012) * 0.25) * dark(p, n)
    return [s.mesh("trousers", cloth, lambda p, n: DENIM * (1 + g(p, 0.03) * 0.2 + g(p, 0.006, 2) * 0.15) * dark(p, n), faces=1800),
            s.mesh("boots", boots, leather, "PaintBoot", faces=3000)]
