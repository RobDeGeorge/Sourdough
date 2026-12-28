"""The labels for the bottles on the shelf (note 73). None of these makers exists.
    python3 blender/booze_labels.py blender/booze_labels.png
One picture of 1024 x 512; where each lies is in `AT` of booze.py: x, y, width, height in pixels from the upper left."""
import sys
import numpy as np
from PIL import Image, ImageDraw, ImageFilter, ImageFont

S = 3  # drawn larger, then made small
SERIF, BOLD, SLANT = ("/usr/share/fonts/liberation/LiberationSerif-%s.ttf" % k for k in ("Regular", "Bold", "Italic"))
PEN = "/home/kora/.local/share/fonts/VictorMono/VictorMonoNerdFont-Italic.ttf"
r = np.random.default_rng(73)


def noise(w, h, cells, seed):
    g = np.random.default_rng(seed).random((max(2, h * cells // w), cells)) * 255
    return np.asarray(Image.fromarray(g.astype(np.uint8)).resize((w, h), Image.BICUBIC), float) / 255 - 0.5


def paper(w, h, tone, seed, worn=0.3):
    """Old paper: blotched, browner at the edge, with scuffs where the print is gone."""
    y, x = np.mgrid[0:h, 0:w]
    edge = np.minimum(np.minimum(x, w - 1 - x), np.minimum(y, h - 1 - y)) / w
    a = np.ones((h, w, 3)) * tone
    a *= (1 + 0.16 * noise(w, h, 5, seed) + 0.10 * noise(w, h, 30, seed + 1) + 0.05 * noise(w, h, 160, seed + 2))[..., None]
    a *= (1 - 0.30 * np.exp(-edge / 0.02) - 0.14 * np.exp(-edge / 0.09))[..., None] ** np.array([0.7, 1.0, 1.5])
    scuff = np.clip((noise(w, h, 26, seed + 3) + 0.6 * noise(w, h, 90, seed + 4) - 0.52 + worn * 0.35 + 0.35 * np.exp(-edge / 0.03)) * 6, 0, 1)
    return a, scuff


def finish(w, h, tone, seed, draw, worn=0.3):
    W, H = w * S, h * S
    a, scuff = paper(W, H, np.array(tone, float), seed, worn)
    print_ = Image.new("RGB", (W, H), (255, 255, 255))
    draw(ImageDraw.Draw(print_), W, H, print_)
    ink = np.asarray(print_.filter(ImageFilter.GaussianBlur(S * 0.35)), float) / 255
    ink = 1 - (1 - ink) * (1 - 0.85 * scuff[..., None])
    a = a * ink + scuff[..., None] * 14
    return Image.fromarray(np.clip(a, 0, 255).astype(np.uint8)).resize((w, h), Image.LANCZOS)


def mid(d, W, y, text, font, size, fill, space=0):
    f = ImageFont.truetype(font, int(size * S))
    wide = sum(d.textlength(c, font=f) + space * S for c in text) - space * S
    x = (W - wide) / 2
    for c in text:
        d.text((x, y * S), c, font=f, fill=fill)
        x += d.textlength(c, font=f) + space * S


def pen(im, x, y, text, size, fill, lean=0.0, thick=1):
    """By hand: no letter as high as the last, none quite on the line."""
    f = ImageFont.truetype(PEN, int(size * S))
    for k, c in enumerate(text):
        g = Image.new("L", (int(size * S * 1.6),) * 2, 0)
        ImageDraw.Draw(g).text((size * S * 0.4, size * S * 0.15), c, font=f, fill=255, stroke_width=thick)
        g = g.rotate(r.normal(0, 3.5), resample=Image.BICUBIC)
        q = 1 + r.normal(0, 0.05)
        g = g.resize((int(g.width * q * 0.92), int(g.height * q)))
        im.paste(fill, (int(x * S - size * S * 0.4), int((y + r.normal(0, size * 0.035) - lean * k) * S)), g)
        x += size * 0.50 * (0.70 if c in "il.,'" else 1) + r.normal(0, size * 0.015)


def whiskey(d, W, H, im):
    ink, red = (38, 28, 26), (138, 34, 24)
    for k, t in ((8, 3), (14, 1)):
        d.rectangle([k * S, k * S, W - k * S, H - k * S], outline=ink, width=t * S)
    mid(d, W, 26, "THE OLD KEEPER'S", SERIF, 24, ink, 3)
    mid(d, W, 58, "Saltmarsh", BOLD, 68, red)
    d.line([60 * S, 142 * S, W - 60 * S, 142 * S], fill=ink, width=2 * S)
    # A lighthouse on its rock, two beams.
    c = W / 2
    d.polygon([(c - 15 * S, 262 * S), (c + 15 * S, 262 * S), (c + 9 * S, 186 * S), (c - 9 * S, 186 * S)], fill=ink)
    d.rectangle([c - 12 * S, 180 * S, c + 12 * S, 186 * S], fill=ink)
    d.rectangle([c - 7 * S, 166 * S, c + 7 * S, 181 * S], outline=ink, width=2 * S)
    d.polygon([(c - 10 * S, 166 * S), (c + 10 * S, 166 * S), (c, 154 * S)], fill=ink)
    for s in (-1, 1):
        for q in range(5):
            d.line([(c + s * 14 * S, 173 * S), (c + s * 118 * S, (152 + q * 10) * S)], fill=red, width=S)
    d.polygon([(c - 70 * S, 270 * S), (c - 34 * S, 256 * S), (c + 20 * S, 260 * S), (c + 78 * S, 270 * S)], fill=ink)
    for q in range(3):
        d.line([(x_ * S, (277 + q * 6 + 2 * np.sin(x_ / 9 + q)) * S) for x_ in range(80 + 12 * q, W // S - 80 - 12 * q, 3)], fill=ink, width=S)
    mid(d, W, 302, "SINGLE MALT WHISKY", BOLD, 23, ink, 1)
    mid(d, W, 338, "twelve winters in the cask", SLANT, 24, ink)
    mid(d, W, 374, "peat · smoke · sea air", SLANT, 20, red)


def rum(d, W, H, im):
    pen(im, 34, 18, "Dark Rum", 74, (30, 30, 62), 0.6, 4)
    pen(im, 46, 118, "from the wreck,", 38, (30, 30, 62), 0.2, 2)
    pen(im, 46, 164, "last barrel", 38, (30, 30, 62), 0.3, 2)
    pen(im, 150, 226, "not for Tuesdays!", 28, (120, 26, 22), 0.4, 2)
    d.line([(int(40 + 3 * k) * S, int(106 - 0.05 * k + 2 * np.sin(k / 6)) * S) for k in range(0, 100)], fill=(30, 30, 62), width=3 * S)


def herb(d, W, H, im):
    ink = (26, 52, 34)
    d.rectangle([7 * S, 7 * S, W - 7 * S, H - 7 * S], outline=ink, width=2 * S)
    mid(d, W, 18, "Heath & Thorn", SLANT, 27, ink)
    c = W / 2
    d.line([(c, 178 * S), (c + 3 * S, 70 * S)], fill=ink, width=3 * S)
    for k in range(9):
        y = (165 - k * 11) * S
        for s in (-1, 1):
            tip = (c + s * (34 - 2.6 * k) * S, y - 17 * S)
            d.line([(c + 1 * S, y), tip], fill=ink, width=2 * S)
            d.ellipse([tip[0] - 4 * S, tip[1] - 4 * S, tip[0] + 4 * S, tip[1] + 4 * S], fill=(96, 40, 84))
    mid(d, W, 192, "HERB LIQUEUR", BOLD, 18, ink, 1)
    mid(d, W, 220, "bitter, then kind", SLANT, 19, ink)


def tag(d, W, H, im):
    pen(im, 40, 12, "for colds", 32, (44, 30, 26), 0.1, 2)
    pen(im, 40, 50, "(or fog)", 30, (44, 30, 26), -0.1, 2)
    d.ellipse([9 * S, 40 * S, 23 * S, 54 * S], outline=(60, 40, 30), width=3 * S)


sheet = Image.new("RGB", (1024, 512), (255, 255, 255))
sheet.paste(finish(360, 420, (226, 208, 168), 3, whiskey, 0.30), (0, 0))
sheet.paste(finish(440, 280, (214, 190, 146), 11, rum, 0.10), (372, 0))
sheet.paste(finish(200, 260, (205, 208, 178), 19, herb, 0.25), (820, 0))
sheet.paste(finish(230, 96, (190, 158, 112), 27, tag, 0.0), (372, 292))
sheet.save(sys.argv[1])
