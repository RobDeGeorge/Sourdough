"""Mara's head, to the measurements of a real one: docs/mara.md.
Metres; x to her left and right, y the way she faces, z up from her feet."""

import numpy as np
from land import mix, smooth
from sculpt import Clay, cut, join, keep, melt, noise3

SKIN = np.array((0.50, 0.275, 0.185))
EYE_X, EYE_Y, EYE_Z, BALL = 0.0312, 0.0655, 1.6040, 0.0121


def bump(d, wide):
    return np.exp(-((d / wide) ** 2))


def opening(x, z):
    """Above nought between the lids. `x` from the nose outwards."""
    t = np.clip((x - (EYE_X - 0.0155)) / 0.0300, 0, 1)
    # The upper lid peaks towards the nose, the lower sags towards the ear.
    top = EYE_Z + 0.0054 * np.sin(np.pi * t**0.80) ** 0.75 - 0.0018 + 0.0030 * t
    low = EYE_Z - 0.0046 * np.sin(np.pi * t**1.25) ** 0.85 - 0.0018 + 0.0030 * t
    return np.minimum(top - z, z - low)


def flesh():
    s = Clay((-0.100, -0.122, 1.385), (0.100, 0.122, 1.715), 0.0019)
    ax = np.abs(s.x)
    # Bone first.
    head = s.ball((0, -0.012, 1.632), (0.0735, 0.0945, 0.0790))
    head = melt(head, s.ball((0, 0.024, 1.640), (0.0590, 0.0600, 0.0500)), 0.030)  # forehead
    head = melt(head, s.ball((0, 0.036, 1.572), (0.0485, 0.0460, 0.0520)), 0.030)  # the middle of the face
    head = melt(head, s.ball((0, 0.046, 1.531), (0.0320, 0.0415, 0.0255)), 0.024)  # mouth and chin
    for side in (-1, 1):
        head = melt(head, s.limb([(side * 0.0530, -0.004, 1.586), (side * 0.0425, 0.010, 1.548), (side * 0.0350, 0.026, 1.530), (side * 0.0205, 0.050, 1.516), (0, 0.060, 1.5145)],
                                 [0.0100, 0.0095, 0.0098, 0.0100, 0.0105]), 0.026)  # jaw
        head = melt(head, s.ball((side * 0.0335, 0.0420, 1.5590), (0.0225, 0.0290, 0.0270)), 0.026)  # the flesh of the cheek
        head = melt(head, s.ball((side * 0.0370, 0.0570, 1.5780), (0.0190, 0.0185, 0.0155)), 0.018)
        head = melt(head, s.limb([(side * 0.0625, 0.008, 1.590), (side * 0.0530, 0.040, 1.586), (side * 0.0380, 0.058, 1.578)], [0.0060, 0.0085, 0.0095]), 0.024)  # cheekbone
        head = melt(head, s.limb([(side * 0.0100, 0.0775, 1.6190), (side * 0.0300, 0.0750, 1.6235), (side * 0.0480, 0.0600, 1.6190)], [0.0044, 0.0048, 0.0044]), 0.014)  # brow
    chin = s.ball((0, 0.0700, 1.5120), (0.0110, 0.0120, 0.0098))
    head = melt(head, chin, 0.014)
    # Sockets, then the lids lying on the ball.
    for side in (-1, 1):
        head = cut(head, s.ball((side * 0.0310, 0.0900, 1.6060), (0.0185, 0.0150, 0.0110)), 0.012)
        head = cut(head, s.ball((side * 0.0155, 0.0900, 1.6060), (0.0055, 0.0110, 0.0085)), 0.008)
        ball = np.sqrt((s.x - side * EYE_X) ** 2 + (s.y - EYE_Y) ** 2 + (s.z - EYE_Z) ** 2)
        head = melt(head, ball - (BALL + 0.0019), 0.0045)
        gap = opening(s.x * side, s.z)
        # Only in front, so nothing opens at the back of the head.
        head = np.where((s.y > EYE_Y) & (ball < 0.022), cut(head, keep(ball - 0.0205, -gap), 0.0009), head)
        head = head + 0.0012 * bump(gap + 0.0042, 0.0011) * (s.z > EYE_Z) * (ball < 0.019)  # the crease above
        head = head + 0.0009 * bump(gap + 0.0075, 0.0022) * (s.z < EYE_Z) * (s.y > 0.05) * (ball < 0.026)  # and the bag below
    # Nose.
    nose = s.limb([(0, 0.0780, 1.6120), (0, 0.0850, 1.5990), (0, 0.0935, 1.5830), (0, 0.0965, 1.5735)], [0.0052, 0.0058, 0.0066, 0.0080])
    nose = melt(nose, s.limb([(0, 0.0945, 1.5685), (0, 0.0800, 1.5620)], [0.0056, 0.0060]), 0.006)
    for side in (-1, 1):
        nose = melt(nose, s.ball((side * 0.0098, 0.0845, 1.5685), (0.0062, 0.0110, 0.0068)), 0.0075)
    head = melt(head, nose, 0.0085)
    for side in (-1, 1):
        head = cut(head, s.ball((side * 0.0064, 0.0880, 1.5600), (0.0026, 0.0050, 0.0030)), 0.0018)  # nostril
        head = head + 0.0008 * bump(np.sqrt((ax - 0.0175) ** 2 + (s.z - 1.5665) ** 2), 0.0026) * (s.y > 0.06)  # round the wing
    # Mouth: the lips roll out of the muzzle, the corners go in.
    line = 1.5405 + 6.5 * s.x**2 - 0.0008 * bump(s.x, 0.004)
    across = np.clip(1 - (ax / 0.0262) ** 2.4, 0, 1) * (s.y > 0.045)
    d = s.z - line
    bow = 0.0064 - 0.0012 * bump(s.x, 0.0028) + 0.0009 * bump(ax - 0.0060, 0.0040)
    head = head - 0.0043 * np.sqrt(across) * np.exp(-(((d - bow * 0.55) / (bow * 0.62)) ** 2))
    head = head - 0.0062 * np.sqrt(np.clip(1 - (ax / 0.0225) ** 2.2, 0, 1)) * (s.y > 0.045) * np.exp(-(((d + 0.0056) / 0.0052) ** 2))
    head = head + 0.0030 * bump(d, 0.0011) * np.clip(1 - (ax / 0.0275) ** 4, 0, 1) * (s.y > 0.045)
    head = head + 0.0024 * bump(d + 0.0132, 0.0042) * bump(s.x, 0.016) * (s.y > 0.045)  # under the lip
    head = head + 0.0010 * bump(s.x, 0.0026) * smooth(1.5470, 1.5500, s.z) * smooth(1.5590, 1.5560, s.z) * (s.y > 0.06)  # philtrum
    head = head + 0.0011 * bump(np.sqrt((ax - 0.0275) ** 2 + (s.z - 1.5435) ** 2), 0.0052) * (s.y > 0.045)  # corners
    # Years of weather: nose to mouth, beside the eyes, across the brow.
    for side in (-1, 1):
        fold = s.limb([(side * 0.0185, 0.074, 1.5690), (side * 0.0265, 0.068, 1.5560), (side * 0.0320, 0.060, 1.5410)], [0.0, 0.0, 0.0])
        head = head + 0.0013 * bump(fold, 0.0030)
        for up, to in ((0.0040, 0.0078), (0.0008, 0.0010), (-0.0024, -0.0055)):
            crow = s.limb([(side * 0.0490, 0.0560, EYE_Z + up), (side * 0.0590, 0.0400, EYE_Z + to)], [0.0, 0.0])
            head = head + 0.0004 * bump(crow, 0.0016)
    for z in (1.6330, 1.6400):
        head = head + 0.0005 * bump(s.z - z - 0.0016 * np.sin(s.x * 90), 0.0012) * bump(s.x, 0.030) * (s.y > 0.04)
    # Ears, mostly under the cap.
    for side in (-1, 1):
        ear = s.limb([(side * 0.0720, -0.008, 1.612), (side * 0.0775, -0.017, 1.604), (side * 0.0755, -0.013, 1.585), (side * 0.0690, -0.004, 1.572)], [0.0045, 0.0050, 0.0045, 0.0050])
        head = melt(head, s.ball((side * 0.0710, -0.0095, 1.5910), (0.0050, 0.0105, 0.0190)), 0.006)
        head = melt(head, ear, 0.004)
    # Neck, with the cords that run from behind the ears to the pit of the throat.
    neck = s.limb([(0, -0.030, 1.37), (0, -0.016, 1.540)], [0.0500, 0.0445])
    for side in (-1, 1):
        neck = melt(neck, s.limb([(side * 0.050, -0.018, 1.555), (side * 0.014, 0.022, 1.395)], [0.0085, 0.0080]), 0.014)
    head = melt(head, neck, 0.016)
    return s, keep(head, s.z - 1.670)  # the cap hides the rest


def skin(p, n):
    x, y, z = np.abs(p[:, 0:1]), p[:, 1:2], p[:, 2:3]
    g = lambda size, seed=1: noise3(p[:, 0] / size, p[:, 1] / size, p[:, 2] / size, seed)[:, None]
    front = smooth(0.030, 0.055, y)
    c = SKIN * (1 + g(0.016) * 0.07 + g(0.005, 3) * 0.05)
    red = 0.62 * bump(np.hypot((x - 0.040) / 1.35, z - 1.5760), 0.0125) + 0.70 * bump(np.hypot(x, z - 1.5710), 0.0125) * (y > 0.080) + 0.25 * bump(np.hypot(x, z - 1.509), 0.012)
    c = mix(c, np.array((0.52, 0.170, 0.115)), np.clip(red * front * (1 + 0.5 * g(0.007, 5)), 0, 1) * 0.55)
    c = mix(c, c * np.array((0.66, 0.60, 0.62)), 0.55 * front * bump(np.hypot((x - EYE_X) / 1.5, z - EYE_Z), 0.0095))  # tired eyes
    freckle = smooth(0.52, 0.72, g(0.0036, 21)) * front * bump(z - 1.580, 0.020)
    c = mix(c, c * np.array((0.66, 0.52, 0.42)), freckle * 0.55)
    line = 1.5405 + 6.5 * x**2 - 0.0008 * bump(x, 0.004)
    d = z - line
    bow = 0.0086 - 0.0016 * bump(x, 0.0028) + 0.0010 * bump(x - 0.0060, 0.0040)
    taper = np.clip(1 - (x / 0.0262) ** 2.4, 0, 1)
    lip = smooth(1.12, 0.88, np.where(d > 0, d / (bow * np.sqrt(taper) + 1e-5), -d / (0.0108 * np.sqrt(taper) + 1e-5))) * (x < 0.0262) * (y > 0.055)
    c = mix(c, np.array((0.42, 0.135, 0.112)) * (1 + g(0.003, 8) * 0.12), lip * 0.72)
    c = mix(c, np.array((0.10, 0.030, 0.026)), bump(d, 0.0010) * (x < 0.0265) * (y > 0.055) * 0.85)
    # Brows: hairs that lie outwards, thinner towards the ear.
    t = np.clip((x - 0.0120) / 0.0360, 0, 1)
    arch = 1.6250 + 0.0042 * np.sin(np.pi * np.clip(t, 0, 1) ** 1.3 * 0.72)
    hair = bump(z - arch, 0.0040 * (1 - 0.50 * t)) * smooth(0.0105, 0.0150, x) * smooth(0.0530, 0.0440, x) * (y > 0.040)
    hair = 1.35 * hair * (0.80 + 0.20 * np.sin((x * 0.8 - z) * 4200))
    c = mix(c, np.array((0.085, 0.055, 0.040)), np.clip(hair, 0, 1) * 0.80)
    lash = np.where(z > EYE_Z - 0.001, bump(opening(x, z) + 0.0004, 0.0009), 0.45 * bump(opening(x, z) + 0.0003, 0.0007))
    c = mix(c, np.array((0.030, 0.018, 0.014)), lash * (y > 0.055) * (np.abs(x - EYE_X) < 0.0170) * 0.88)
    hollow = 0.80 + 0.20 * np.clip(n[:, 2:3] + 0.6, 0, 1)
    nostril = bump(np.hypot(np.hypot(x - 0.0062, (y - 0.0900) / 1.6), z - 1.5600), 0.0034)
    return mix(c, np.array((0.07, 0.022, 0.016)), nostril * 0.85) * hollow


def brows(skin_mesh):
    """Hairs of their own, lying on that skin: painted ones wash out when it is thinned."""
    at = np.empty(len(skin_mesh.vertices) * 3)
    skin_mesh.vertices.foreach_get("co", at)
    at = at.reshape(-1, 3)
    at = at[at[:, 1] > 0.03]

    def on(x, z):
        d = np.hypot(at[:, 0] - x, at[:, 2] - z)
        near = np.argsort(d)[:4]
        return np.average(at[near, 1], weights=1 / (d[near] + 1e-4)) + 0.0002

    s, r, all_ = Clay((-0.058, 0.040, 1.612), (0.058, 0.100, 1.640), 0.00085), np.random.default_rng(8), None
    for side in (-1, 1):
        for i in range(30):
            t = (i + r.uniform(-0.4, 0.4)) / 29
            x = 0.0125 + 0.0365 * t
            z = 1.6246 + 0.0040 * np.sin(np.pi * np.clip(t, 0, 1) ** 1.2 * 0.80) + r.uniform(-0.0022, 0.0022) * (1 - 0.6 * t)
            long = r.uniform(0.0055, 0.0085)
            up = 0.0022 * (1 - 1.7 * t)
            hair = s.limb([(side * x, on(side * x, z), z), (side * (x + long * 0.9), on(side * (x + long * 0.9), z + up), z + up)], [0.00090, 0.00055])
            all_ = hair if all_ is None else join(all_, hair)
    return s.mesh("brows", all_, lambda p, n: np.array((0.095, 0.060, 0.042)) * (1 + 0.5 * noise3(p[:, 0] * 400, p[:, 1] * 400, p[:, 2] * 400)[:, None]), "PaintWool", faces=2600)


def eyes():
    s = Clay((-0.050, 0.050, 1.589), (0.050, 0.084, 1.619), 0.0009)
    both = None
    for side in (-1, 1):
        ball = s.ball((side * EYE_X, EYE_Y, EYE_Z), BALL)
        ball = melt(ball, s.ball((side * EYE_X, EYE_Y + 0.0060, EYE_Z), 0.0070), 0.0015)  # the cornea stands out
        both = ball if both is None else join(both, ball)

    def iris(p, n):
        dx, dz = np.abs(p[:, 0:1]) - EYE_X, p[:, 2:3] - EYE_Z
        r, turn = np.hypot(dx, dz), np.arctan2(dz, dx)
        ray = 0.5 + 0.5 * np.sin(turn * 23 + 2 * np.sin(turn * 7))
        c = np.array((0.50, 0.44, 0.40)) * np.ones_like(r)
        c = mix(c, np.array((0.46, 0.20, 0.16)), smooth(0.0085, 0.0145, np.abs(dx)) * 0.55)
        c = np.where(r < 0.0058, mix(np.array((0.055, 0.095, 0.100)), np.array((0.150, 0.190, 0.165)), ray * smooth(0.0056, 0.0030, r)), c)
        c = mix(c, np.array((0.014, 0.022, 0.026)), bump(r - 0.0057, 0.0007))
        c = np.where(r < 0.0023, 0.004, c)
        return c * mix(1.0, 0.45, smooth(0.0008, 0.0046, dz))  # the upper lid shades it

    return s.mesh("eyes", both, iris, "PaintWet", faces=2600)


def shut():
    """The lids closed, for a blink."""
    s = Clay((-0.052, 0.050, 1.586), (0.052, 0.086, 1.622), 0.0011)
    both = None
    for side in (-1, 1):
        lid = keep(s.ball((side * EYE_X, EYE_Y, EYE_Z), BALL + 0.0014), -opening(s.x * side, s.z) - 0.0022)
        both = lid if both is None else join(both, lid)

    def paint(p, n):
        x = np.abs(p[:, 0:1])
        t = np.clip((x - (EYE_X - 0.0155)) / 0.0300, 0, 1)
        low = EYE_Z - 0.0040 * np.sin(np.pi * t**1.25) ** 0.85 - 0.0012 + 0.0030 * t
        return mix(SKIN * 0.84, np.array((0.030, 0.018, 0.014)), bump(p[:, 2:3] - low, 0.0009) * 0.9)

    return s.mesh("lids", both, paint, "PaintSkin", faces=1600)


def head():
    s, shape = flesh()
    return s.mesh("head", shape, skin, "PaintSkin", faces=17000)
