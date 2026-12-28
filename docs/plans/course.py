"""The plan of the course in the clearing (note 60), to scale on the real ground: course.png. Reads the heights that
.tmp/jr/camp/map.py wrote from the land's tiles."""
import sys
import numpy as np
from PIL import Image, ImageDraw, ImageFont
from pathlib import Path

D = np.load(sys.argv[1])
X, Z, P, H = D["X"], D["Z"], D["P"], D["H"]
face = lambda size, bold=False: ImageFont.truetype(sys.argv[3 if bold else 2], size)
W, HT = 1800, 2700
im = Image.new("RGB", (W, HT), (246, 242, 234))
d = ImageDraw.Draw(im)
INK, SOFT, RED, WOOD, ROCK = (38, 35, 31), (100, 92, 80), (176, 48, 30), (134, 88, 46), (118, 116, 112)
d.text((60, 44), "A course in the clearing", INK, face(58, True))
d.text((60, 118), "Note 60. About 60 metres, made of pine trunks, rock and rope. Nothing of it is built. Ground and paths are the real ones.", SOFT, face(25))

A, B = np.array([-64.0, 60.0]), np.array([-97.0, 66.0])
way = (B - A) / np.linalg.norm(B - A)
side = np.array([-way[1], way[0]])
at = lambda s, o=0.0: A + way * s + side * o


def high(p):
    i, j = (X[0] - p[0]) / 0.5, (p[1] - Z[0]) / 0.5
    a, b = int(np.clip(i, 0, len(X) - 2)), int(np.clip(j, 0, len(Z) - 2))
    u, v = i - a, j - b
    return (H[a, b] * (1 - v) + H[a, b + 1] * v) * (1 - u) + (H[a + 1, b] * (1 - v) + H[a + 1, b + 1] * v) * u


# ---- from above: north to the left, so that one runs from left to right ----
S, L, T = 27.0, 60, 190
north, south, east0, east1 = -61.0, -123.0, 49.0, 81.0
px = lambda p: (L + (north - p[0]) * S, T + (east1 - p[1]) * S)
w, h = int((north - south) * S), int((east1 - east0) * S)
xs, zs = north - (np.arange(w) + 0.5) / S, east1 - (np.arange(h) + 0.5) / S
ii, jj = np.clip((X[0] - xs) / 0.5, 0, len(X) - 1.01), np.clip((zs - Z[0]) / 0.5, 0, len(Z) - 1.01)


def grid(F):
    a, b = ii.astype(int), jj.astype(int)
    u, v = (ii - a)[None], (jj - b)[:, None]
    return (F[a][:, b].T * (1 - u) + F[a + 1][:, b].T * u) * (1 - v) + (F[a][:, b + 1].T * (1 - u) + F[a + 1][:, b + 1].T * u) * v


ground, path = grid(H), np.clip(grid(P) * 2.4 - 0.4, 0, 1)
shade = np.clip(1 + (np.gradient(ground, axis=1) - np.gradient(ground, axis=0)) * S * 0.55, 0.62, 1.25)
rgb = np.array([172, 184, 128]) * (0.80 + 0.024 * (ground - 5))[..., None]
rgb = rgb + (np.array([214, 178, 146]) - rgb) * path[..., None]
lines = np.abs((ground + 0.5) % 1 - 0.5) / (np.hypot(*np.gradient(ground)) + 1e-4) < 0.8
rgb = np.where(lines[..., None], rgb * 0.86, rgb) * shade[..., None]
im.paste(Image.fromarray(np.clip(rgb, 0, 255).astype(np.uint8)), (L, T))


def box(s0, s1, o0, o1, fill, wide=2):
    d.polygon([px(at(s, o)) for s, o in ((s0, o0), (s1, o0), (s1, o1), (s0, o1))], fill=fill, outline=INK, width=wide)


def log(s, o0, o1, r=0.2):
    box(s - r, s + r, o0, o1, WOOD)


END = 57.0
run = [px(at(s)) for s in np.arange(0, END + 0.1, 0.5)]
for k in range(0, len(run) - 1, 2):
    d.line([run[k], run[k + 1]], fill=(255, 252, 240), width=5)
log(0, -1.7, -1.4); log(0, 1.4, 1.7)
log(5, -1.6, 1.6, 0.22)
log(9, -1.6, 1.6, 0.18)
box(12, 18, 1.5, 2.0, ROCK)
box(16.5, 23, -2.0, -1.5, ROCK)
for s, o, r in ((14, -0.5, 0.45), (16, 0.4, 0.5), (18.2, -0.4, 0.4), (20, 0.5, 0.5), (21.8, -0.3, 0.42)):
    x, y = px(at(s, o)); d.ellipse((x - r * S, y - r * S, x + r * S, y + r * S), fill=ROCK, outline=INK, width=2)
box(25.5, 28.5, -1.7, 1.7, WOOD)
box(33, 35.5, -1.7, 1.7, WOOD)
box(24.7, 25.5, 1.9, 2.9, WOOD)
x, y = px(at(25.3, -3.2)); r = 0.8 * S
d.ellipse((x - r, y - r, x + r, y + r), fill=ROCK, outline=INK, width=2)
cut = [px(at(s, o)) for s, o in ((22.8, -1.5), (25.3, -3.2), (33.1, -1.2))]
for a_, b_ in zip(cut, cut[1:]):
    n = 12
    for k in range(0, n, 2):
        p, q = (np.array(a_) + (np.array(b_) - np.array(a_)) * t / n for t in (k, k + 1))
        d.line([tuple(p), tuple(q)], fill=RED, width=5)
log(41, -2.0, 2.0, 0.2)
x, y = px(at(END)); d.ellipse((x - 16, y - 16, x + 16, y + 16), fill=(206, 160, 60), outline=INK, width=3)
marks = [(0, 1), (5, 2), (9, 3), (17.5, 4), (25.5, 5), (30.7, 6), (38.5, 7), (END, 8)]


def number(x, y, n, hue=INK):
    d.ellipse((x - 21, y - 21, x + 21, y + 21), fill=hue)
    d.text((x, y), str(n), (255, 255, 255), face(25, True), anchor="mm")


for s, n in marks:
    number(*px(at(s, 4.2 if n == 5 else 3.5)), n)
number(*px(at(24.6, -5.2)), 9, RED)
x0, y0 = L + 28, T + h - 34
d.line([(x0, y0), (x0 + 10 * S, y0)], fill=INK, width=5); d.text((x0 + 10 * S + 12, y0), "10 m", INK, face(23), anchor="lm")
d.text((L + w - 20, T + h - 44), "south, downhill  →", INK, face(23), anchor="ra")
d.text((L + 20, T + 18), "←  north, lighthouse", INK, face(23))
y = T + h + 10
d.text((L, y), "From above. The pale line is the way; red dashes are the short cut. The footpath runs through under the gap at 6.", SOFT, face(22))

# ---- from the side, heights as they are ----
T2 = y + 70
d.text((60, T2), "From the side", INK, face(34, True))
K, X0, Y0 = 27.6, 70, T2 + 235
g = lambda s: high(at(s))
top = g(0)
v = lambda s, z: (X0 + s * K, Y0 - (z - top) * K)
base = [v(s, g(s)) for s in np.arange(0, 60.1, 0.25)]
d.polygon(base + [(base[-1][0], Y0 + 175), (base[0][0], Y0 + 175)], fill=(172, 178, 124))
d.line(base, fill=(92, 100, 60), width=4)


def block(s0, s1, z0, z1, fill):
    a, b = v(s0, g((s0 + s1) / 2) + z1), v(s1, g((s0 + s1) / 2) + z0)
    d.rectangle((*a, *b), fill=fill, outline=INK, width=2)


def round_(s, z, r):
    x, y = v(s, g(s) + z); d.ellipse((x - r * K, y - r * K, x + r * K, y + r * K), fill=WOOD, outline=INK, width=2)


block(-0.12, 0.12, 0, 2.6, WOOD)
round_(5, 0.70, 0.22); block(4.93, 5.07, 0, 0.5, WOOD)
round_(9, 1.43, 0.18); block(8.94, 9.06, 0, 1.25, WOOD)
block(12, 18, 0, 3.4, (160, 158, 152)); block(16.5, 23, 0, 3.4, ROCK)
block(25.5, 28.5, 0, 2.6, WOOD)
low = g(28.5) + 2.6 - 0.4
a, b = v(33, low), v(35.5, g(35.5)); d.rectangle((*a, *b), fill=WOOD, outline=INK, width=2)
round_(41, 1.45, 0.2)
block(END - 0.08, END + 0.08, 0, 2.2, WOOD); round_(END, 2.0, 0.24)
c = np.linspace(28.5, 33.1, 20); q = (c - 28.5) / 4.6
d.line([v(s, g(28.5) + 2.6 + 4 * 0.75 * k * (1 - k) - 0.4 * k) for s, k in zip(c, q)], fill=RED, width=4)
for s in (2.4, 24.2):  # somebody 1.75 m tall
    a, b = v(s, g(s) + 1.75), v(s, g(s)); d.rounded_rectangle((a[0] - 7, a[1], b[0] + 7, b[1]), 7, fill=(60, 84, 120))
for s, n in marks:
    number(v(s, 0)[0], Y0 - 5.0 * K, n)
d.text((60, Y0 + 205), "Heights and lengths to the same scale. Blue is you, 1.75 m tall.", SOFT, face(22))

# ---- what is what ----
rows = [
    ("1", "Start", "Two pine posts 2.6 m high, a rope between. The clock starts as you run through."),
    ("2", "Vault", "A trunk across, top at 0.9 m. Run at it and go over with one hand. Slow way: jump it, as you can today."),
    ("3", "Under", "A trunk with 1.25 m clear below. Slide under it at full speed. Slow way: crouch."),
    ("4", "Two walls", "Rock, 6 m each, 3.4 m high, 3 m apart, one after the other. Run along the right one, spring across, run along the left. Boulders between slow down whoever stays on the ground."),
    ("5", "Climb", "A wall of trunks 2.6 m high. Jump, catch the edge, pull yourself up. Slow way: three log steps at the side."),
    ("6", "The gap", "4.5 m from deck to deck, over the footpath. A running jump today carries about 6 m. The second deck is 40 cm lower."),
    ("7", "The slide", "Off the deck and down the hill: {DROP}"),
    ("8", "Finish", "A ship's bell on a post. Hit it and the clock stops. It shows your time and your best."),
    ("9", "Short cut", "From the end of the second wall onto a rock 2.6 m high and 1.6 m wide, then 7 m across to the second deck. It saves the climb and needs the double jump."),
]
y = Y0 + 262


def wrapped(x, y, words, font, wide, fill=INK, lead=31):
    line = ""
    for word in words.split():
        if d.textlength(line + " " + word, font) > wide:
            d.text((x, y), line, fill, font); y += lead; line = word
        else:
            line = (line + " " + word).strip()
    d.text((x, y), line, fill, font)
    return y + lead


drop = g(35.5) - min(g(q_) for q_ in np.arange(36, 50, 0.5))
foot = next(q_ for q_ in np.arange(36, 50, 0.5) if g(q_) < g(35.5) - 0.93 * drop)
for n, name, words in rows:
    words = words.replace("{DROP}", f"{drop:.0f} m lower in {foot - 35.5:.0f} m. Halfway a trunk with 1.25 m clear, so you stay down.")
    number(82, y + 17, n, RED if n == "9" else INK)
    d.text((125, y), name, INK, face(25, True))
    y = wrapped(300, y, words, face(24), 1430) + 13
y += 14
for title, words in (
    ("Time", "Running flat out without obstacles is 7 seconds. My guess is 12 for a very good run and 25 for a first try; the real numbers come from running it."),
    ("Nothing blocks you", "Every obstacle has a slow way round. Falling costs time, never more: it is grass below."),
    ("What must be made", "Posts and rope, three trunks, two rock walls, boulders, two decks, one standing rock, the bell. Pines on the slope must leave a lane free, 5 m wide."),
    ("In which order", "First vault, low trunk, hill and climb, with the slide and the climbing. Then the walls and the gap. Then bell, clock and short cut."),
):
    d.text((60, y), title, INK, face(25, True))
    y = wrapped(330, y, words, face(24), 1400) + 10
print("lane:", {s: round(float(g(s)), 1) for s in range(38, 60, 2)})
print("ends at", y, "ground along the way:", [round(float(g(s)), 1) for s in range(0, 60, 4)], "end", at(END).round(1), "decks", at(28.5).round(1), at(36).round(1))
im = im.crop((0, 0, W, int(y + 30)))
im.save(sys.argv[4])

q_ = [s for s in np.arange(20, 36, 0.25) if P[int(round((X[0] - at(s)[0]) / 0.5)), int(round((at(s)[1] - Z[0]) / 0.5))] > 0.4]
print("the path crosses at", q_, "slide", drop, foot)
