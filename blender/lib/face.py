"""Mara's head, to the measurements of a real one: docs/mara.md.
Metres; x to her left and right, y the way she faces, z up from her feet."""

import bpy
import numpy as np
from land import mix, smooth
from sculpt import Clay, cut, join, keep, melt, noise3, paint_material

SKIN = np.array((0.50, 0.275, 0.185))
EYE_X, EYE_Y, EYE_Z, BALL = 0.0312, 0.0655, 1.6040, 0.0121


def bump(d, wide):
    return np.exp(-((d / wide) ** 2))


def opening(x, z):
    """Above nought between the lids. `x` from the nose outwards."""
    t = np.clip((x - (EYE_X - 0.0155)) / 0.0300, 0, 1)
    # The upper lid peaks towards the nose, the lower sags towards the ear.
    top = EYE_Z + 0.0053 * np.sin(np.pi * t**0.80) ** 0.75 - 0.0018 + 0.0030 * t
    low = EYE_Z - 0.0046 * np.sin(np.pi * t**1.25) ** 0.85 - 0.0018 + 0.0030 * t
    return np.minimum(top - z, z - low)


def mouth(x):
    """Where the lips meet: level in the middle, the corners a little up."""
    return 1.5405 + 4.6 * x**2 - 0.0007 * bump(x, 0.004)


def flesh():
    s = Clay((-0.100, -0.122, 1.385), (0.100, 0.122, 1.715), 0.0019)
    ax = np.abs(s.x)
    # Bone first.
    head = s.ball((0, -0.012, 1.632), (0.0735, 0.0945, 0.0790))
    head = melt(head, s.ball((0, 0.024, 1.640), (0.0590, 0.0600, 0.0500)), 0.030)  # forehead
    head = melt(head, s.ball((0, 0.036, 1.572), (0.0485, 0.0460, 0.0520)), 0.030)  # the middle of the face
    head = melt(head, s.ball((0, 0.046, 1.532), (0.0290, 0.0415, 0.0250)), 0.024)  # mouth and chin
    for side in (-1, 1):
        head = melt(head, s.limb([(side * 0.0485, -0.004, 1.588), (side * 0.0370, 0.011, 1.552), (side * 0.0265, 0.028, 1.535), (side * 0.0135, 0.050, 1.522), (0, 0.060, 1.5200)],
                                 [0.0100, 0.0095, 0.0098, 0.0100, 0.0105]), 0.026)  # jaw
        head = melt(head, s.ball((side * 0.0315, 0.0420, 1.5600), (0.0208, 0.0290, 0.0260)), 0.026)  # the flesh of the cheek
        head = melt(head, s.ball((side * 0.0370, 0.0570, 1.5780), (0.0190, 0.0185, 0.0155)), 0.018)
        head = melt(head, s.limb([(side * 0.0625, 0.008, 1.590), (side * 0.0530, 0.040, 1.586), (side * 0.0380, 0.058, 1.578)], [0.0060, 0.0085, 0.0095]), 0.024)  # cheekbone
        head = melt(head, s.limb([(side * 0.0100, 0.0775, 1.6190), (side * 0.0300, 0.0750, 1.6235), (side * 0.0480, 0.0600, 1.6190)], [0.0030, 0.0034, 0.0032]), 0.014)  # brow
    chin = s.ball((0, 0.0695, 1.5180), (0.0100, 0.0115, 0.0092))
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
    nose = s.limb([(0, 0.0780, 1.6120), (0, 0.0850, 1.5990), (0, 0.0935, 1.5830), (0, 0.0965, 1.5735)], [0.0050, 0.0054, 0.0060, 0.0071])
    nose = melt(nose, s.limb([(0, 0.0945, 1.5685), (0, 0.0800, 1.5620)], [0.0056, 0.0060]), 0.006)
    for side in (-1, 1):
        nose = melt(nose, s.ball((side * 0.0088, 0.0845, 1.5685), (0.0052, 0.0105, 0.0062)), 0.0075)
    head = melt(head, nose, 0.0085)
    for side in (-1, 1):
        head = cut(head, s.ball((side * 0.0062, 0.0875, 1.5595), (0.0034, 0.0056, 0.0036)), 0.0034)  # nostril: a soft hollow, for a hole is finer than the clay
        head = head + 0.0008 * bump(np.sqrt((ax - 0.0175) ** 2 + (s.z - 1.5665) ** 2), 0.0026) * (s.y > 0.06)  # round the wing
    # Mouth: the lips roll out of the muzzle, the corners go in.
    line = mouth(s.x)
    d, front = s.z - line, s.y > 0.045
    across = np.sqrt(np.clip(1 - (ax / 0.0238) ** 2.2, 0, 1)) * front
    # Two soft rolls that fade into the skin: no edge of their own, or they look moulded.
    head = head - 0.0036 * across * np.exp(-(((d - 0.0026) / 0.0030) ** 2))
    head = head - 0.0056 * np.sqrt(np.clip(1 - (ax / 0.0192) ** 2.0, 0, 1)) * front * np.exp(-(((d + 0.0040) / 0.0042) ** 2))
    head = head + 0.0030 * bump(d, 0.0020) * np.clip(1 - (ax / 0.0245) ** 4, 0, 1) * front
    head = head + 0.0019 * bump(d + 0.0112, 0.0042) * bump(s.x, 0.016) * (s.y > 0.045)  # under the lip
    head = head + 0.0010 * bump(s.x, 0.0026) * smooth(1.5470, 1.5500, s.z) * smooth(1.5590, 1.5560, s.z) * (s.y > 0.06)  # philtrum
    head = head + 0.0007 * bump(np.sqrt((ax - 0.0250) ** 2 + (s.z - 1.5445) ** 2), 0.0046) * (s.y > 0.045)  # corners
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
    # Wind and salt: cheeks, the tip of the nose, ears, chin; paler round the mouth and on the brow.
    red = (0.85 * bump(np.hypot((x - 0.041) / 1.5, z - 1.5770), 0.0125) + 1.0 * bump(np.hypot(x / 1.2, z - 1.5700), 0.0110) * (y > 0.082)
           + 0.30 * bump(np.hypot(x, z - 1.509), 0.012)) * front + 0.9 * smooth(0.0690, 0.0740, x) * (y < 0.02)
    patch = 1 + 0.55 * g(0.007, 5) + 0.35 * g(0.0028, 15)
    c = mix(c, np.array((0.50, 0.140, 0.095)), np.clip(red * patch, 0, 1) * 0.62)
    c = mix(c, np.array((0.53, 0.335, 0.225)), 0.35 * front * bump(np.hypot(x / 1.4, z - 1.648), 0.020))
    c = c * (1 + 0.10 * g(0.0024, 41) * front)      # pores
    c = mix(c, c * np.array((0.70, 0.60, 0.62)), 0.50 * front * bump(np.hypot((x - EYE_X) / 1.5, z - EYE_Z), 0.0095))  # tired eyes
    freckle = smooth(0.42, 0.66, g(0.0030, 21)) * front * bump(z - 1.582, 0.022) * bump(x, 0.050)
    c = mix(c, c * np.array((0.66, 0.52, 0.42)), freckle * 0.75)
    d = z - mouth(x)
    taper = np.sqrt(np.clip(1 - (x / 0.0238) ** 2.2, 0, 1)) + 1e-4
    high = 0.0058 - 0.0011 * bump(x, 0.0028) + 0.0007 * bump(x - 0.0060, 0.0040)
    # The red fades out over a millimetre or two: chapped, never painted.
    lip = smooth(1.30, 0.55, np.where(d > 0, d / (high * taper), -d / (0.0080 * taper)) + 0.12 * g(0.0020, 9)) * (x < 0.0236) * (y > 0.055)
    crack = 1 - 0.16 * smooth(0.2, 0.9, np.sin(x * 4200 + 2 * g(0.004, 12)))
    c = mix(c, np.array((0.410, 0.125, 0.105)) * crack * (1 + g(0.003, 8) * 0.12), lip * 0.80)
    c = mix(c, np.array((0.10, 0.030, 0.026)), bump(d, 0.0013) * (x < 0.0234) * (y > 0.055) * 0.85)
    # Under the brows only a shadow; the hairs are their own (below).
    t = np.clip((x - 0.0115) / 0.0380, 0, 1)
    under = bump(z - arch(t) - 0.0010, 0.0030 * (1 - 0.40 * t)) * smooth(0.0085, 0.0170, x) * smooth(0.0530, 0.0400, x) * (y > 0.040)
    c = mix(c, np.array((0.110, 0.066, 0.045)), np.clip(under * (0.85 + 0.25 * g(0.0022, 33)), 0, 1))
    lash = np.where(z > EYE_Z - 0.001, bump(opening(x, z) + 0.0007, 0.0014), 0.45 * bump(opening(x, z) + 0.0003, 0.0007))
    c = mix(c, np.array((0.030, 0.018, 0.014)), lash * (y > 0.055) * (np.abs(x - EYE_X) < 0.0170) * 0.88)
    hollow = 0.80 + 0.20 * np.clip(n[:, 2:3] + 0.6, 0, 1)
    # Dark only where the skin looks down, so none of it creeps round to the front.
    nostril = bump(np.hypot(np.hypot(x - 0.0062, (y - 0.0885) / 1.7), (z - 1.5605) / 1.3), 0.0032) * smooth(0.05, -0.45, n[:, 2:3])
    return mix(c, np.array((0.11, 0.036, 0.026)), nostril * 0.80) * hollow


def arch(t):
    """Height of the brow, t from the nose (0) to the temple (1): level, then
    a low bend past the middle, then down."""
    return 1.6188 + 0.0092 * np.sin(np.pi * np.clip(t, 0, 1) ** 1.05 * 0.74)


def strands(name, hairs, material="PaintWool", ridge=0.0):
    """Flat ribbons, one for each hair or lock: (points, which way is out,
    widths, colours), all of one length. With `ridge` a lock is a low roof whose
    edges go that deep into what it lies on: a flat one, seen edge on, is a row of teeth."""
    v, f, c = [], [], []
    for P, out, wide, tint in hairs:
        P, first = np.asarray(P, float), len(v)
        along = np.gradient(P, axis=0)
        side = np.cross(along, np.broadcast_to(out, P.shape))
        side /= np.linalg.norm(side, axis=1)[:, None] + 1e-9
        for q, e, w, col in zip(P, side, np.broadcast_to(wide, len(P)), np.broadcast_to(tint, (len(P), 3))):
            v += [q - e * w / 2, q + e * w / 2]
            c += [col, col]
        if ridge:
            o = np.broadcast_to(out, P.shape) / np.linalg.norm(np.broadcast_to(out, P.shape), axis=1)[:, None]
            v[first:] = [q for i in range(len(P)) for q in (v[first + 2 * i] - o[i] * ridge, P[i], v[first + 2 * i + 1] - o[i] * ridge)]
            c[first:] = [q for i in range(len(P)) for q in (c[first + 2 * i] * 0.45, c[first + 2 * i], c[first + 2 * i] * 0.45)]
            f += [(first + 3 * i + k, first + 3 * i + k + 1, first + 3 * i + k + 4, first + 3 * i + k + 3) for i in range(len(P) - 1) for k in (0, 1)]
            continue
        f += [(first + 2 * i, first + 2 * i + 1, first + 2 * i + 3, first + 2 * i + 2) for i in range(len(P) - 1)]
    me = bpy.data.meshes.new(name)
    me.from_pydata([tuple(q) for q in v], [], f)
    me.shade_smooth()
    layer = me.color_attributes.new("Color", "FLOAT_COLOR", "POINT")
    layer.data.foreach_set("color", np.c_[np.clip(c, 0, 1), np.ones(len(c))].astype(np.float32).ravel())
    me.color_attributes.active_color_index = me.color_attributes.render_color_index = 0
    me.materials.append(paint_material(material))
    return me


def brows(skin_mesh):
    """Short hairs of their own, lying on that skin: upright by the nose, then
    combed outwards; thick in the middle, thin at the tail."""
    at = np.empty(len(skin_mesh.vertices) * 3)
    skin_mesh.vertices.foreach_get("co", at)
    at = at.reshape(-1, 3)
    at = at[at[:, 1] > 0.03]

    def on(x, z):
        d = np.hypot(at[:, 0] - x, at[:, 2] - z)
        near = np.argsort(d)[:4]
        return np.average(at[near, 1], weights=1 / (d[near] + 1e-4))

    r, hairs = np.random.default_rng(8), []
    for side in (-1, 1):
        for i in range(60):
            t = r.beta(1.15, 1.35)
            x = 0.0110 + 0.0375 * t
            z = arch(t) + r.uniform(-1, 1) * 0.0019 * (1 - 0.50 * t)
            lean = np.clip(0.35 + 1.25 * t + r.normal(0, 0.16), 0.15, 1.75)     # from upright to level and down
            long = r.uniform(0.0045, 0.0075) * (1 - 0.25 * t)
            way = np.array((np.sin(lean), np.cos(lean)))
            pts = []
            for k in (0, 0.5, 1.0):
                a, b = x + way[0] * long * k, z + way[1] * long * k * (1 - 0.25 * k)
                pts.append((side * a, on(side * a, b) + 0.0003 + 0.0007 * k * (1 - 0.5 * k), b))
            tint = np.array((0.105, 0.066, 0.044)) * r.uniform(0.80, 1.35)
            hairs.append((pts, (0, 1, 0), (0.00095, 0.00085, 0.00040), tint))
    return strands("brows", hairs)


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
        c = np.where(r < 0.0061, mix(np.array((0.055, 0.095, 0.100)), np.array((0.150, 0.190, 0.165)), ray * smooth(0.0056, 0.0030, r)), c)
        c = mix(c, np.array((0.014, 0.022, 0.026)), bump(r - 0.0060, 0.0007))
        c = np.where(r < 0.0023, 0.004, c)
        return c * mix(1.0, 0.45, smooth(0.0008, 0.0046, dz))  # the upper lid shades it

    return s.mesh("eyes", both, iris, "PaintWet", faces=2600)


def shut():
    """The lids closed, for a blink."""
    s = Clay((-0.054, 0.046, 1.584), (0.054, 0.086, 1.624), 0.0011)
    both = None
    for side in (-1, 1):
        lid = keep(s.ball((side * EYE_X, EYE_Y, EYE_Z), BALL + 0.0019), -opening(s.x * side, s.z) - 0.0050)
        both = lid if both is None else join(both, lid)

    def paint(p, n):
        x = np.abs(p[:, 0:1])
        t = np.clip((x - (EYE_X - 0.0155)) / 0.0300, 0, 1)
        low = EYE_Z - 0.0040 * np.sin(np.pi * t**1.25) ** 0.85 - 0.0012 + 0.0030 * t
        return mix(SKIN * 0.84, np.array((0.030, 0.018, 0.014)), bump(p[:, 2:3] - low, 0.0013) * 0.9)

    return s.mesh("lids", both, paint, "PaintSkin", faces=1600)


def head():
    s, shape = flesh()
    return s.mesh("head", shape, skin, "PaintSkin", faces=23000)
