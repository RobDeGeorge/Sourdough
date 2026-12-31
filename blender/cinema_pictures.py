"""The pictures on the cinema's screens and its two posters, from pictures the game took of itself.

    python3 -I blender/cinema_pictures.py <folder of the pictures>

Nothing but our own world is shown. Screens 1280 x 720, posters 512 x 768; the names are what src/world/cinema.rs loads.
"""
import sys
from pathlib import Path
from PIL import Image, ImageDraw, ImageFilter, ImageFont

FROM, TO = Path(sys.argv[1]), Path(__file__).resolve().parent.parent / "assets/cinema"
TO.mkdir(exist_ok=True)
# Name, file, and the corner and width of the part that is shown, in 16 to 9.
SHOWN = [
    ("tower", "pics-milky-6e85057b/milky-c.png", None), ("sunset", "pics-sea-6e85057b/sunsetbeach.png", None),
    ("bow", "pics-sky-on-69d95c36/bow-evening.png", None), ("dawn", "pics-sky-on-7829ae8d/dawn-sea-of-light.png", (80, 155, 1000)),
    ("skimmer", "pics-wake-5e32e331/water-00-09-015.jpg", None), ("house", "pics-roof-ebd7e08b/roof-side.png", None),
    ("crystal", "pics-crystal2-85bcc2dd/near.png", None), ("gallery", "pics-sea-6e85057b/sunsettower.png", None),
    ("tent", "pics-home2-e7c7ffac/home-back.png", None), ("wolf", "pics-wolf-run-2bc48e7a/gallop-4.png", None),
    ("moon", "pics-sea-6e85057b/moontower.png", None), ("dock", "pics-sky-on-7829ae8d/day3-golden.png", (140, 155, 1000)),
]
for name, file, part in SHOWN:
    im = Image.open(FROM / file).convert("RGB")
    if part: x, y, w = part; im = im.crop((x, y, x + w, y + w * 9 // 16))
    im.resize((1280, 720), Image.LANCZOS).save(TO / f"{name}.jpg", quality=86)
font = lambda size: ImageFont.truetype(str(TO.parent / "fonts/victor_mono/Bold.ttf"), size)
for name, file, x, big, small, ink in (("poster_island", "pics-sky-on-7829ae8d/d-opposite.png", 60, "MINDTIDE", "an island with two moons", (250, 226, 190)),
                                       ("poster_skimmer", "pics-wake-5e32e331/water-00-09-015.jpg", 400, "THE SKIMMER", "faster than the tide", (240, 240, 235))):
    im = Image.open(FROM / file).convert("RGB"); h = 560 if "island" in name else 600; y = 720 - h; w = h * 2 // 3
    im = im.crop((x, y, x + w, y + h)).resize((512, 768), Image.LANCZOS).filter(ImageFilter.MedianFilter(5))
    shade = Image.new("L", (1, 768)); [shade.putpixel((0, k), int(max(0, 1 - k / 260) * 150)) for k in range(768)]
    im.paste((14, 18, 34), (0, 0, 512, 768), shade.resize((512, 768))); d = ImageDraw.Draw(im)
    size = 80
    while d.textlength(big, font(size)) > 440: size -= 2
    d.text((256, 78), big, ink, font(size), anchor="mm"); d.text((256, 84 + size * .8), small, ink, font(24), anchor="mm"); d.rectangle((14, 14, 497, 753), outline=ink, width=2)
    im.save(TO / f"{name}.jpg", quality=88)
