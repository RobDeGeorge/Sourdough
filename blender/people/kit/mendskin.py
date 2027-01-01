"""Mends the pictures of a head made anew, after pagehead.py: python3 mendskin.py <head>, as sailor2
Jr's painted heads were seen from the front and the sides. Where nobody looked there are no pores, so it shines like glass, and what colour
there is was drawn out in stripes: down the neck where the picture meets itself, behind the ears, on the crown. Those places get pores
from beside, and the even colour of the skin round them. Then skin/<head>-y.png: the colour without its lines, and in the
fourth number where lines are, so that they can go with the years (src/ui/desktop/skin.rs)."""
import sys, numpy as np
from PIL import Image
new = sys.argv[1]; D = f'assets/things/people/skin/{new}-'
step = lambda a, b, x: (lambda t: t * t * (3 - 2 * t))(np.clip((x - a) / (b - a), 0, 1))
skin = np.asarray(Image.open(D + 'skin.png').convert('RGB')).astype(np.float32); high = np.asarray(Image.open(D + 'height.png').convert('L')).astype(np.float32); h, w = high.shape
u, v = (np.arange(w) + .5)[None] / w, (np.arange(h) + .5)[:, None] / h; side = np.abs(u - .5)
def blur(x, broad):   # round the head without an end, and mirrored over the crown
    up = np.r_[0:h, h - 1:-1:-1]; fall = np.exp(-2 * (np.pi * broad) ** 2 * (np.fft.fftfreq(2 * h)[:, None] ** 2 + np.fft.rfftfreq(w) ** 2)); return np.fft.irfft2(np.fft.rfft2(x[up]) * fall, s=(2 * h, w))[:h].astype(np.float32)
# Eyes are open there: they have no pores either, and need none.
eye = (((side - .078) / .062) ** 2 + ((v - .405) / .055) ** 2) < 1
bare = (blur(np.abs(high - 128), 5) < 2.0) & ~eye & ~((side < .075) & (v > .56) & (v < .72))
bare = np.clip(blur(bare.astype(np.float32), 5) * 2.2, 0, 1); bare = step(.15, .85, blur(bare, 7) * 1.25)
# Pores: a piece of the back of the head, mirrored from piece to piece. skin.rs takes the same one where it takes lines away.
x0, y0, pw, ph = int(.895 * w), int(.16 * h), int(.07 * w), int(.14 * h)
there = lambda n, many: (lambda k: np.where(k < many, k, 2 * many - 1 - k))(np.arange(n) % (2 * many))
def pores(p): q = p[y0:y0 + ph, x0:x0 + pw]; return q[there(h, ph)][:, there(w, pw)]
ear = ((side > .24) & (side < .385) & (v > .34) & (v < .60)).astype(np.float32)
high2 = high * (1 - bare) + (128 + (pores(high) - 128) * (.85 - .45 * ear)) * bare
# Behind the ears the stripes reach further than the bare place.
out = np.clip(bare + ear * step(.02, .30, blur(bare, 12)), 0, 1); keep = 1 - np.clip(out * 1.6, 0, 1); keep[eye] = 0; keep *= 1 - ear * .9; part = blur(keep, 46)
fine = skin - np.stack([blur(skin[..., i], 9) for i in range(3)], -1); grain = pores(fine)
even = np.stack([blur(skin[..., i] * keep, 46) / part.clip(1e-3) for i in range(3)], -1); mid = np.median(skin, (0, 1)); sure = step(.01, .08, part)[..., None]; even = even * sure + mid * (1 - sure)
skin2 = skin * (1 - out[..., None]) + (even + grain) * out[..., None]
# Lines: brow, between the eyes, beside and under them, from the nose to the mouth, before the ears, on the neck.
at = lambda a, b, ra, rb, soft=.45: step(1 + soft, 1 - soft, np.sqrt(((side - a) / ra) ** 2 + ((v - b) / rb) ** 2))
where = np.max([at(0, .235, .16, .095), at(0, .335, .042, .06), at(.158, .39, .045, .075), at(.080, .455, .072, .024), at(.074, .61, .034, .105), at(.262, .44, .020, .09), at(.30, .67, .11, .09), at(0, .76, .10, .035)], 0)
less = np.max([at(0, .50, .052, .062, .2), at(0, .645, .066, .042, .2), eye.astype(np.float32), at(.300, .455, .030, .10, .2)], 0); where = np.clip(where, 0, 1) * (1 - np.clip(blur(less.astype(np.float32), 4), 0, 1))
soft = np.stack([blur(skin2[..., i], 20) for i in range(3)], -1)
small = lambda x: x.reshape(h // 4, 4, w // 4, 4).mean((1, 3)); Image.fromarray(np.dstack([small(soft[..., i]) for i in range(3)] + [small(where * 255)]).clip(0, 255).round().astype(np.uint8), 'RGBA').save(D + 'y.png')
Image.fromarray(skin2.clip(0, 255).round().astype(np.uint8)).save(D + 'skin.png'); Image.fromarray(high2.clip(0, 255).round().astype(np.uint8)).save(D + 'height.png')
# The shine that was carried over has spots on the ears, strong and small: as round them.
s = np.asarray(Image.open(D + 's.png').convert('RGB')).astype(np.float32); sh, sw = s.shape[:2]; a = np.abs((np.arange(sw) + .5) / sw - .5)[None]; b = ((np.arange(sh) + .5) / sh)[:, None]; e = (a > .22) & (a < .40) & (b > .28) & (b < .60)
mids = np.median(s[e], 0); spot = e & (s[..., 2] > mids[2] + 25); s[spot] = mids; Image.fromarray(s.astype(np.uint8)).save(D + 's.png')
# Everybody made anew wears the hair of the first of them: the scalp is dark wherever that lies.
c = np.asarray(Image.open(D + 'c.png').convert('RGBA')).copy(); c[..., 1] = np.maximum(c[..., 1], np.asarray(Image.open('assets/things/people/skin/mara2-c.png').convert('RGBA'))[..., 1]); Image.fromarray(c).save(D + 'c.png')
print(new, 'bare', round(float((bare > .5).mean()), 3), 'lines', round(float((where > .5).mean()), 3), 'spots of shine', int(spot.sum()))
