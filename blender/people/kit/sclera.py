"""The white of the eye, for <who>-e.png (docs/people-facts.md, 5): python3 sclera.py <folder with the pictures> <out folder>
<who>-e.png for the heads of the page, with the shade of the lids painted in; <who>-e-open.png without it, for bodies whose lids bring their own (eyewear.py).
It isn't white: a warm grey, redder towards both corners, with fine branching vessels that come from the corners and thin out before the iris. Each person their own; older: yellower and redder (Russell and others 2014).
The picture is seen from straight ahead, 512 dots across the whole eyeball, linear. Alpha (the iris) and the shade of the lids are kept; run twice it gives the same."""
import pathlib, sys, numpy as np
from PIL import Image, ImageDraw, ImageFilter
R = 12.2   # mm, half the picture
WHO = dict(mara=((.500, .428, .368), .85, 11), sailor=((.470, .390, .322), .75, 23), fisher=((.465, .380, .290), 1.35, 37))   # colour, how much red, seed
smooth = lambda a, b, x: (lambda t: t * t * (3 - 2 * t))(np.clip((x - a) / (b - a), 0, 1))
def vessels(red, seed, N, big=4):
    """How much blood, 0 to 1. Each vessel wanders inwards, forks once or twice and grows thinner."""
    rng = np.random.default_rng(seed); im = Image.new("L", (N * big, N * big)); d = ImageDraw.Draw(im); px = N * big / (2 * R)
    def go(p, way, wide, dark, left, forks):
        turn = rng.normal(0, .03)
        while left > 0 and np.hypot(*p) > 6.5:
            turn = .82 * turn + rng.normal(0, .045); way += turn; q = p + .28 * np.array((np.cos(way), np.sin(way))); f = dark * np.clip((np.hypot(*q) - 6.3) / 2.6, 0, 1)
            a, b = ((v * (1, -1) + R) * px for v in (p, q)); d.line((*a, *b), fill=int(255 * f), width=max(1, round(wide * px))); p = q; left -= .28; wide *= .985
            if forks and rng.random() < .07: go(p, way + rng.choice((-1, 1)) * rng.uniform(.35, .8), wide * .7, dark * .8, left * .7, forks - 1); forks -= 1
    for side in (0, np.pi):
        for _ in range(int(15 * red)): a = rng.normal(0, .42); p = 11.4 * np.array((np.cos(side + a), np.sin(side + a))); go(p, side + a + np.pi + rng.normal(0, .35), rng.uniform(.045, .13), rng.uniform(.30, .95), rng.uniform(2., 6.), 2)
    return np.asarray(im.resize((N, N), Image.LANCZOS).filter(ImageFilter.GaussianBlur(.7))).astype(float) / 255
def white(old, who, lids=True):
    tone, red, seed = WHO[who]; N = len(old); s = ((np.arange(N) + .5) / N * 2 - 1) * R; X, Y = np.meshgrid(s, -s); mid = np.abs(s) < 4; row = np.median(old[:, mid, 0], 1); shade = np.convolve(np.pad(row, 4, mode="edge"), np.ones(9) / 9, "valid"); shade = (shade / shade.max())[:, None, None] if lids else 1.
    rng = np.random.default_rng(seed + 1); cloud = np.asarray(Image.fromarray(rng.normal(size=(14, 14)).astype("f4")).resize((N, N), Image.BICUBIC)); c = np.array(tone) * (1 + .035 * cloud[..., None])
    to = (smooth(6.0, 12.5, np.abs(X)) * min(1, .50 * red))[..., None]; c = c + (np.array((.44, .205, .160)) - c) * to; v = (vessels(red, seed, N) * .50)[..., None]; return np.clip((c + (np.array((.36, .075, .060)) - c) * v) * shade, 0, 1)
if __name__ == "__main__":
    for w in WHO:
        e = np.asarray(Image.open(pathlib.Path(sys.argv[1]) / f"{w}-e.png").convert("RGBA")).astype(float) / 255; 
        for name, lids in (("e", True), ("e-open", False)): n = e.copy(); n[..., :3] = white(e, w, lids); Image.fromarray((n * 255 + .5).astype("u1"), "RGBA").save(pathlib.Path(sys.argv[2]) / f"{w}-{name}.png")
        print(w, "white by the iris", n[300, 90, :3].round(2), "corner", n[300, 20, :3].round(2))
