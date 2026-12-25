"""Mara, who keeps the light. Rebuilds her in place in the open .blend.

    blender --background blender/areas/twinmoon_cove.blend --python blender/people.py
"""

import os
import sys
import traceback
from pathlib import Path

import bpy
import numpy as np
from mathutils import Matrix, Vector

sys.path.insert(0, str(Path(__file__).resolve().parent / "lib"))
from land import mix, smooth
from sculpt import Clay, cut, join, keep, melt, noise3, paint_material

BLUE, WOOL, SKIN = np.array((0.030, 0.050, 0.085)), np.array((0.42, 0.33, 0.20)), np.array((0.46, 0.255, 0.165))
OIL, HAIR, BOOT = np.array((0.42, 0.205, 0.030)), np.array((0.115, 0.085, 0.070)), np.array((0.030, 0.026, 0.024))


def grain(p, size, seed=1):
    return noise3(p[:, 0] / size, p[:, 1] / size, p[:, 2] / size, seed)[:, None]


def cavity(p, n):
    """Undersides are a little darker, as if the light had been there for years."""
    return 0.80 + 0.20 * np.clip(n[:, 2:3] + 0.6, 0, 1)


def mara():
    parts = []
    # A long oilskin coat over a heavy jersey, collar up, sleeves pushed by the cold.
    s = Clay((-0.40, -0.34, 0.24), (0.40, 0.40, 1.52), 0.0085)
    turn = np.arctan2(s.x, s.y)
    down = np.clip((1.06 - s.z) / 0.77, 0, 1)
    fold = np.sin(turn * 7 + 1.3 + s.noise(0.3, 2) * 1.6) * 0.5 + np.sin(turn * 12 - 0.6 + s.z * 3) * 0.28
    wide = mix(0.158, 0.265, down**1.15) + fold * 0.024 * down**0.7
    deep = mix(0.128, 0.215, down**1.15) + fold * 0.024 * down**0.7
    q = np.hypot(s.x / wide, (s.y + 0.012 - 0.02 * down) / deep)
    skirt = keep((q - 1) * np.minimum(wide, deep) * 0.9, keep(s.z - 1.08, 0.290 + 0.018 * np.sin(turn * 3) - s.z))
    chest = melt(s.ball((0, 0.0, 1.20), (0.180, 0.132, 0.235)), s.ball((0, -0.030, 1.31), (0.170, 0.105, 0.120)), 0.05)
    yoke = s.limb([(-0.135, -0.012, 1.375), (0.135, -0.012, 1.375)], [0.066, 0.066])
    body = melt(melt(chest, yoke, 0.07), skirt, 0.06)
    for x in (-1, 1):
        arm = s.limb([(x * 0.172, -0.010, 1.372), (x * 0.238, 0.005, 1.225), (x * 0.232, 0.040, 1.105), (x * 0.150, 0.165, 1.135), (x * 0.082, 0.235, 1.172)],
                     [0.066, 0.063, 0.060, 0.052, 0.050])
        # Cloth bunches at the elbow.
        near = np.exp(-(((s.x - x * 0.23) ** 2 + (s.y - 0.045) ** 2 + (s.z - 1.12) ** 2) / 0.010))
        body = melt(body, arm + np.sin(s.z * 95 + s.y * 60) * 0.0035 * near, 0.028)
    body += s.noise(0.085, 5) * 0.0045 + s.noise(0.035, 6) * 0.0016
    # A belt cinches it; a flap closes it down the front.
    belt = np.exp(-(((s.z - 1.045) / 0.020) ** 2))
    body += belt * 0.007
    flap = smooth(0.012, 0.0, np.abs(s.x - 0.028 - 0.01 * np.sin(s.z * 7))) * (s.y > 0) * (s.z < 1.36)
    body += flap * 0.0055
    collar = cut(keep(s.ring((0, -0.004, 1.430), (0.094, 0.082), 0.022, 2.6), 1.39 - s.z), s.ball((0, 0.13, 1.47), (0.055, 0.09, 0.09)), 0.01)
    body = melt(body, collar, 0.018)
    # Hollow under the hem, so it hangs instead of standing on a block.
    body = cut(body, s.ball((0, 0.0, 0.21), (0.215, 0.165, 0.24)), 0.01)

    def coat(p, n):
        c = OIL * (1.0 + grain(p, 0.10) * 0.10 + grain(p, 0.02, 3) * 0.05)
        c = mix(c, c * 0.50, smooth(0.62, 0.34, p[:, 2:3]) * (0.55 + 0.45 * grain(p, 0.07, 9)))  # wet hem
        worn = smooth(0.35, 0.75, grain(p, 0.05, 12)) * 0.35
        c = mix(c, np.array((0.50, 0.33, 0.13)), worn)
        strap = np.abs(p[:, 2:3] - 1.045) < 0.017
        c = np.where(strap, BOOT * 2.2, c)
        seam = (np.abs(p[:, 0:1] - 0.028 - 0.01 * np.sin(p[:, 2:3] * 7)) < 0.006) & (p[:, 1:2] > 0.03) & (p[:, 2:3] < 1.36)
        return np.where(seam, c * 0.55, c) * cavity(p, n)

    parts.append(s.mesh("coat", body, coat, faces=9000))

    # Boots and trouser legs.
    s = Clay((-0.20, -0.14, -0.01), (0.20, 0.24, 0.52), 0.0085)
    legs = None
    for x in (-1, 1):
        shaft = s.limb([(x * 0.080, -0.01, 0.07), (x * 0.078, -0.015, 0.33), (x * 0.078, 0, 0.50)], [0.052, 0.066, 0.060])
        foot = melt(s.ball((x * 0.088, 0.060, 0.040), (0.046, 0.115, 0.050)), s.ball((x * 0.096, 0.115, 0.035), (0.043, 0.058, 0.042)), 0.03)
        boot = keep(melt(shaft, foot, 0.045) + s.noise(0.05, 3) * 0.003, -s.z)
        legs = boot if legs is None else join(legs, boot)
    parts.append(s.mesh("boots", legs, lambda p, n: BOOT * (1 + grain(p, 0.03) * 0.3) * np.where(p[:, 2:3] < 0.018, 0.5, 1) * cavity(p, n), "PaintBoot", faces=1500))

    # Head and neck.
    s = Clay((-0.115, -0.13, 1.38), (0.115, 0.155, 1.735), 0.0034)
    skull = s.ball((0, -0.008, 1.612), (0.0735, 0.092, 0.094))
    jaw = s.ball((0, 0.030, 1.552), (0.050, 0.052, 0.056))
    head = melt(skull, jaw, 0.035)
    head = melt(head, s.ball((0, 0.063, 1.512), (0.020, 0.018, 0.015)), 0.020)  # chin
    for x in (-1, 1):
        head = melt(head, s.ball((x * 0.037, 0.052, 1.571), (0.024, 0.022, 0.021)), 0.022)  # cheek
        head = cut(head, s.ball((x * 0.0300, 0.095, 1.6045), (0.0190, 0.0115, 0.0125)), 0.014)  # socket
        head = melt(head, s.limb([(x * 0.012, 0.079, 1.6235), (x * 0.030, 0.076, 1.6275), (x * 0.047, 0.062, 1.6225)], [0.0040, 0.0040, 0.0030]), 0.012)  # brow
        head = melt(head, s.limb([(x * 0.074, -0.002, 1.605), (x * 0.077, -0.012, 1.585), (x * 0.070, -0.002, 1.568)], [0.010, 0.010, 0.006]), 0.005)
        # Lids, half closed against the wind.
        lid = cut(s.ball((x * 0.0295, 0.0700, 1.603), 0.0128), s.limb([(x * 0.0170, 0.084, 1.6000), (x * 0.0290, 0.086, 1.6012), (x * 0.0430, 0.078, 1.6002)], [0.0030, 0.0062, 0.0030]), 0.0008)
        head = melt(head, lid, 0.004)
    nose = s.limb([(0, 0.080, 1.6085), (0, 0.097, 1.5830), (0, 0.1005, 1.5755)], [0.0048, 0.0066, 0.0080])
    nose = melt(nose, s.ball((-0.0095, 0.088, 1.5735), 0.0062), 0.006)
    nose = melt(nose, s.ball((0.0095, 0.088, 1.5735), 0.0062), 0.006)
    head = melt(head, nose, 0.010)
    # Lips follow whatever the cheeks and chin left there: two swells and a parting.
    front, smile = smooth(0.045, 0.060, s.y), 1.5450 + s.x**2 * 6.0
    reach = np.exp(-((s.x / 0.0265) ** 4)) * front
    head -= 0.0034 * np.exp(-(((s.z - smile - 0.0038) / 0.0036) ** 2)) * reach
    head -= 0.0040 * np.exp(-(((s.z - smile + 0.0048) / 0.0044) ** 2)) * np.exp(-((s.x / 0.021) ** 4)) * front
    head += 0.0036 * np.exp(-(((s.z - smile) / 0.0017) ** 2)) * np.exp(-((s.x / 0.0300) ** 6)) * front
    head += 0.0016 * np.exp(-(((np.abs(s.x) - 0.0300) / 0.0045) ** 2 + ((s.z - 1.5510) / 0.0050) ** 2)) * front
    for x in (-1, 1):  # a line from nose to mouth, and the crinkle by the eye
        head = cut(head, s.limb([(x * 0.0165, 0.0855, 1.571), (x * 0.0265, 0.0745, 1.549)], [0.0002, 0.0001]), 0.0025)
    neck = s.limb([(0, -0.022, 1.38), (0, -0.014, 1.53)], [0.046, 0.041])
    head = melt(head, neck, 0.030)

    def skin(p, n):
        x, y, z = np.abs(p[:, 0:1]), p[:, 1:2], p[:, 2:3]
        c = SKIN * (1 + grain(p, 0.02) * 0.05)
        ruddy = np.exp(-(((x - 0.038) / 0.017) ** 2 + ((z - 1.573) / 0.016) ** 2)) * (y > 0.03) + np.exp(-((x / 0.012) ** 2 + ((z - 1.577) / 0.012) ** 2)) * (y > 0.08) * 0.8
        c = mix(c, np.array((0.50, 0.165, 0.110)), np.clip(ruddy, 0, 1) * 0.5)
        smile = 1.5450 + x**2 * 6.0
        mouth = np.exp(-((x / 0.027) ** 4 + ((z - smile) / 0.0058) ** 4)) * (y > 0.058)
        c = mix(c, np.array((0.36, 0.105, 0.085)), mouth * 0.75)
        c = mix(c, c * 0.25, np.exp(-(((z - smile) / 0.0011) ** 2 + (x / 0.028) ** 4)) * (y > 0.058))
        brow = np.exp(-(((z - 1.6268 + (x - 0.031) ** 2 * 14) / 0.0030) ** 2)) * smooth(0.010, 0.016, x) * smooth(0.051, 0.043, x) * (y > 0.055)
        c = mix(c, HAIR * 1.5, brow * 0.62)
        shade = np.exp(-(((x - 0.0295) / 0.018) ** 2 + ((z - 1.603) / 0.011) ** 2)) * (y > 0.05)
        return mix(c, c * 0.62, shade * 0.35) * cavity(p, n)

    parts.append(s.mesh("head", head, skin, "PaintSkin", faces=7500))
    s = Clay((-0.050, 0.055, 1.583), (0.050, 0.10, 1.622), 0.0011)
    eyes = join(*(s.ball((x * 0.0295, 0.0702, 1.6025), 0.0119) for x in (-1, 1)))

    def eye(p, n):
        r = np.hypot(np.abs(p[:, 0:1]) - 0.0295 + 0.0006, p[:, 2:3] - 1.6010)
        c = np.where(r < 0.0062, np.array((0.055, 0.085, 0.085)), np.array((0.42, 0.38, 0.35)))
        c = np.where(r < 0.0030, 0.004, c)
        return np.where((r > 0.0056) & (r < 0.0068), c * 0.35, c)

    parts.append(s.mesh("eyes", eyes, eye, "PaintWet", faces=1600))

    # A knitted cap with a turned-up rib, and hair under it gathered low at the back.
    s = Clay((-0.125, -0.175, 1.47), (0.125, 0.125, 1.76), 0.0042)
    turn = np.arctan2(s.x, s.y)
    crown = s.ball((0, -0.016, 1.640), (0.0865, 0.104, 0.092))
    tilt = s.z - 1.637 + (s.y + 0.02) * -0.20
    cap = keep(crown + np.sin(turn * 26) * 0.0016, -tilt)
    band = keep(s.ball((0, -0.014, 1.640), (0.0935, 0.1115, 0.110)) + np.sin(turn * 26) * 0.0026, np.abs(tilt - 0.012) - 0.021)
    cap = melt(cap, band, 0.006)
    parts.append(s.mesh("cap", cap, lambda p, n: BLUE * (1 + grain(p, 0.008) * 0.18 + np.sin(np.arctan2(p[:, 0:1], p[:, 1:2]) * 26 + np.pi) * 0.16), "PaintWool", faces=3400))
    hair = keep(s.ball((0, -0.020, 1.606), (0.0815, 0.094, 0.100)), join(s.y - 0.012, -s.z + 9))
    hair = melt(hair, s.ball((0, -0.118, 1.555), (0.040, 0.034, 0.036)), 0.022)
    for x in (-1, 1):
        hair = melt(hair, s.limb([(x * 0.073, 0.022, 1.630), (x * 0.0745, 0.018, 1.600), (x * 0.071, 0.010, 1.578)], [0.0075, 0.0055, 0.002]), 0.008)
    # A few locks the wind has pulled out from under the rib.
    for x, drop in ((-1, 0.0), (1, 0.010)):
        hair = melt(hair, s.limb([(x * 0.018, 0.086, 1.652), (x * 0.047, 0.076, 1.640), (x * 0.070, 0.044, 1.618), (x * 0.077, 0.026, 1.585 - drop)], [0.0055, 0.0080, 0.0085, 0.0030]), 0.006)
    hair += np.sin(s.x * 260 + s.z * 190 + s.noise(0.03) * 3) * 0.0011
    hair = cut(hair, s.ball((0, -0.01, 1.46), (0.06, 0.06, 0.07)), 0.01)
    parts.append(s.mesh("hair", hair, lambda p, n: mix(HAIR, HAIR * 2.6, smooth(0.0, 0.9, np.sin(p[:, 0:1] * 260 + p[:, 2:3] * 190) * 0.5 + grain(p, 0.012) * 0.6)), "PaintWool", faces=2600))

    # A thick scarf, wound once, one end down the front.
    s = Clay((-0.16, -0.16, 1.08), (0.16, 0.20, 1.55), 0.0060)
    turn = np.arctan2(s.x, s.y)
    wrap = s.ring((0, 0.004, 1.452 + 0), (0.078, 0.080), 0.031, 1.25)
    over = s.limb([(-0.085, 0.02, 1.470), (-0.03, 0.098, 1.445), (0.05, 0.095, 1.420), (0.09, 0.01, 1.430)], [0.026, 0.032, 0.032, 0.026])
    tail = s.limb([(0.030, 0.108, 1.425), (0.050, 0.142, 1.33), (0.058, 0.150, 1.22)], [0.030, 0.036, 0.040])
    tail = keep(tail, np.abs(s.y - (0.108 + 0.044 * smooth(1.425, 1.30, s.z))) - 0.014)
    tail = keep(tail, 1.205 + np.sin(s.x * 420) * 0.007 - s.z)
    scarf = melt(melt(wrap, over, 0.012), tail, 0.012)
    scarf += np.sin(s.z * 170 + turn * 3 + s.noise(0.05) * 2.0) * 0.0020 + s.noise(0.03, 8) * 0.003

    def knit(p, n):
        stripe = (np.abs(p[:, 2:3] - 1.245) < 0.009) | (np.abs(p[:, 2:3] - 1.272) < 0.006)
        return np.where(stripe, np.array((0.23, 0.045, 0.035)), WOOL * (1 + grain(p, 0.007) * 0.14 + grain(p, 0.05, 4) * 0.12)) * cavity(p, n)

    parts.append(s.mesh("scarf", scarf, knit, "PaintWool", faces=3800))

    # Hands round a warm mug.
    s = Clay((-0.105, 0.20, 1.125), (0.105, 0.36, 1.255), 0.0030)
    hands = None
    for x in (-1, 1):
        h = melt(s.ball((x * 0.063, 0.262, 1.183), (0.021, 0.034, 0.034)), s.limb([(x * 0.084, 0.228, 1.170), (x * 0.068, 0.250, 1.180)], [0.024, 0.024]), 0.018)
        for i in range(4):
            z = 1.206 - i * 0.0155
            h = melt(h, s.limb([(x * 0.060, 0.278, z), (x * 0.049, 0.312, z + 0.001), (x * (0.017 + 0.003 * i), 0.334, z)], [0.0086, 0.0082, 0.0066]), 0.004)
        h = melt(h, s.limb([(x * 0.058, 0.252, 1.205), (x * 0.045, 0.262, 1.226), (x * 0.026, 0.262, 1.234)], [0.0105, 0.0090, 0.0072]), 0.006)
        hands = h if hands is None else join(hands, h)
    parts.append(s.mesh("hands", hands, lambda p, n: mix(SKIN, np.array((0.50, 0.18, 0.12)), 0.18 + 0.2 * smooth(0.30, 0.335, p[:, 1:2])) * cavity(p, n), "PaintSkin", faces=3400))
    side = np.hypot(s.x, s.y - 0.293)
    mug = keep(side - 0.0405, np.abs(s.z - 1.190) - 0.048)
    mug = cut(mug, keep(side - 0.0355, 1.222 - s.z))
    chip = lambda p: (np.abs(p[:, 2:3] - 1.236) < 0.004)
    tea = lambda p: (np.hypot(p[:, 0:1], p[:, 1:2] - 0.293) < 0.034) & (p[:, 2:3] < 1.2235)
    parts.append(s.mesh("mug", mug, lambda p, n: np.where(tea(p), np.array((0.09, 0.03, 0.008)), np.where(chip(p), BLUE * 1.5, np.array((0.50, 0.48, 0.44)) * (1 + grain(p, 0.02) * 0.05))), "PaintWet", faces=1000))
    return parts


NECK = np.array((0.0, -0.010, 1.47))  # what the head turns about


def one(name, parts, about=(0, 0, 0)):
    """Join meshes into one, measured from a point."""
    objects = []
    for me in parts:
        o = bpy.data.objects.new(me.name, me)
        bpy.context.scene.collection.objects.link(o)
        objects.append(o)
    with bpy.context.temp_override(active_object=objects[0], object=objects[0], selected_objects=objects, selected_editable_objects=objects):
        bpy.ops.object.join()
    me = objects[0].data
    bpy.data.objects.remove(objects[0])
    me.name = name
    me.transform(Matrix.Translation(-Vector(about)))
    me.color_attributes.active_color_index = me.color_attributes.render_color_index = 0
    return me


def lids():
    """Closed eyes, shown for a moment now and then."""
    s = Clay((-0.050, 0.050, 1.580), (0.050, 0.10, 1.625), 0.0012)
    shut = join(*(s.ball((x * 0.0295, 0.0702, 1.6025), 0.01265) for x in (-1, 1)))
    line = lambda p: np.abs(p[:, 2:3] - 1.5975 - 6 * (np.abs(p[:, 0:1]) - 0.0295) ** 2) < 0.0007
    return s.mesh("lids", shut, lambda p, n: np.where(line(p), SKIN * 0.22, SKIN * 0.86), "PaintSkin", faces=900)


def build():
    """Body, head and eyelids. The head and lids are measured from the neck."""
    for name, rough in (("PaintWet", 0.22), ("PaintSkin", 0.55), ("PaintBoot", 0.42), ("PaintWool", 0.98), ("Paint", 0.6)):
        paint_material(name, rough)
    parts = mara()
    above = {"head", "eyes", "cap", "hair"}
    split = lambda up: [m for m in parts if (m.name.split(".")[0] in above) == up]
    return one("Mara", split(False)), one("Mara_Head", split(True), NECK), one("Mara_Lids", [lids()], NECK)


if __name__ == "__main__":
    try:
        body, head, shut = build()
        old = bpy.data.objects["Mara_Keeper"]
        old.data = body
        for name, me in (("Mara_Head", head), ("Mara_Lids", shut)):
            o = bpy.data.objects.get(name)
            if o is None:
                o = bpy.data.objects.new(name, me)
                bpy.data.collections["World"].objects.link(o)
            o.data = me
            o["solid"] = "none"
            o.matrix_world = old.matrix_world @ Matrix.Translation(Vector(NECK))
        bpy.ops.outliner.orphans_purge(do_recursive=True)
        bpy.context.preferences.filepaths.save_version = 0
        bpy.ops.wm.save_mainfile(compress=True)
        print(f"created Mara: {len(body.polygons) + len(head.polygons)} faces")
    except Exception:
        traceback.print_exc()
        print("PROBLEM: Mara was not rebuilt")
        sys.stdout.flush()
        os._exit(1)
