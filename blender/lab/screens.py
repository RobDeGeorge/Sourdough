"""What the three screens in the laboratory show, side by side in one picture: python3 blender/lab/screens.py"""
import math, pathlib
import numpy as np
from PIL import Image, ImageDraw, ImageFilter

W, H, S = 768, 432, 2
sheet = Image.new("RGB", (3 * W * S, H * S), (2, 9, 13))
d = ImageDraw.Draw(sheet)
C, DIM, AMBER, BLUE, PALE = (70, 214, 245), (16, 66, 82), (255, 146, 40), (60, 140, 255), (205, 240, 248)


def at(k, *q):
    return [((x + k * W) * S, y * S) for x, y in q]


def line(k, q, c, w=2):
    d.line(at(k, *q), fill=c, width=int(w * S), joint="curve")


def ring(k, x, y, a, b, c, w=2):
    line(k, [(x + a * math.cos(t), y + b * math.sin(t)) for t in np.linspace(0, 2 * math.pi, 90)], c, w)


for k in range(3):
    for x in range(0, W + 1, 48):
        line(k, [(x, 0), (x, H)], (6, 24, 31), 1)
    for y in range(0, H + 1, 48):
        line(k, [(0, y), (W, y)], (6, 24, 31), 1)
    for x, y, a, b in ((14, 14, 1, 1), (W - 14, 14, -1, 1), (14, H - 14, 1, -1), (W - 14, H - 14, -1, -1)):
        line(k, [(x + 26 * a, y), (x, y), (x, y + 26 * b)], C, 2)
# Left: how hard each of the robot's joints works over four steps.
t = np.linspace(0, 1, 260)
for q in range(5):
    y0 = 66 + q * 72
    wave = np.sin(t * 8 * math.pi + q * 1.1) * 15 + np.sin(t * 24 * math.pi + q) * 5 * (q % 2 + 0.4)
    line(0, [(44, y0), (640, y0)], DIM, 1)
    line(0, list(zip(44 + t * 596, y0 - wave)), AMBER if q == 3 else C, 2.4)
    ring(0, 694, y0, 17, 17, DIM, 5)
    part = (0.72, 0.45, 0.6, 0.93, 0.3)[q]
    line(0, [(694 + 17 * math.sin(a), y0 - 17 * math.cos(a)) for a in np.linspace(0, part * 2 * math.pi, 40)], AMBER if q == 3 else C, 5)
# Middle: the robot walking, seen from the side, four moments of one step; the last one bright.
for q in range(5):
    x, f, c = 110 + q * 132, q / 4 * math.pi * 1.5, PALE if q == 4 else (30, 110 + q * 14, 132 + q * 16)
    hip, w = (x, 226 + 5 * math.cos(2 * f)), 4 if q == 4 else 2.5
    chest = (x + 7, hip[1] - 88)
    line(1, [hip, chest], c, w); ring(1, chest[0] + 5, chest[1] - 36, 17, 21, c, w); line(1, [chest, (chest[0] + 4, chest[1] - 15)], c, w)
    for s in (0, math.pi):
        a, b = 0.42 * math.sin(f + s), 0.42 * math.sin(f + s) - 0.35 - 0.3 * math.cos(f + s)
        knee = (hip[0] + 66 * math.sin(a), hip[1] + 66 * math.cos(a)); foot = (knee[0] + 66 * math.sin(b), knee[1] + 66 * math.cos(b))
        line(1, [hip, knee, foot, (foot[0] + 18, foot[1] + 2)], c, w)
        a = -0.45 * math.sin(f + s)
        elbow = (chest[0] + 46 * math.sin(a), chest[1] + 46 * math.cos(a)); hand = (elbow[0] + 42 * math.sin(a + 0.5), elbow[1] + 42 * math.cos(a + 0.5))
        line(1, [chest, elbow, hand], c, w)
        for p in (knee, elbow):
            ring(1, *p, 5, 5, AMBER if q == 4 else c, 2)
line(1, [(40, 366), (728, 366)], C, 2)
for x in range(40, 729, 43):
    line(1, [(x, 366), (x - 9, 376)], DIM, 2)
# Right: two portals, one in the floor and one high in the wall, and the way of what falls in.
line(2, [(60, 372), (560, 372)], C, 2); line(2, [(706, 40), (706, 372)], C, 2)
ring(2, 170, 372, 58, 12, BLUE, 6); ring(2, 706, 116, 11, 56, AMBER, 6)
line(2, [(170, y) for y in (70, 356)], PALE, 2)
s = np.linspace(0, 1, 60)
path = list(zip(694 - s * 450, 116 + 250 * s**2))
for a, b in zip(path[::2], path[1::2]):
    line(2, [a, b], PALE, 2)
for y in (110, 190, 290):
    line(2, [(162, y - 9), (170, y), (178, y - 9)], PALE, 2)
line(2, [(230, 70), (230, 372)], DIM, 1)
for y in range(70, 373, 25):
    line(2, [(224, y), (236, y)], DIM, 1)
glow = sheet.filter(ImageFilter.GaussianBlur(9 * S))
out = np.clip(np.asarray(sheet, float) + 0.55 * np.asarray(glow, float), 0, 255).astype(np.uint8)
Image.fromarray(out).resize((1536, 288), Image.LANCZOS).save(pathlib.Path(__file__).with_suffix(".png"))
