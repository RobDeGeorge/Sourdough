"""Puts the pictures of blender/ship2.py on one sheet: python blender/ship2_sheet.py"""
import pathlib
from PIL import Image, ImageDraw, ImageFont
D = pathlib.Path(__file__).resolve().parent.parent / "assets_src/models/ship2/pictures"
import glob
find = lambda bold: next(iter(sorted(glob.glob(f"/usr/share/fonts/**/*Sans{'-Bold' if bold else ''}.ttf", recursive=True))), None)
face = lambda n, bold=False: ImageFont.truetype(find(bold), n) if find(bold) else ImageFont.load_default(n)
W, w, h, gap = 2400, 591, 460, 12
SHIPS = (("strider", "A  Strider", "walks on four legs, over rocks and through surf; leaps on two jets"), ("skimmer", "B  Skimmer", "rides 1 m above ground and water, like a motor sledge for two; leans into curves"), ("drifter", "C  Drifter", "slow airship; you walk about on deck, steer at the wheel, warm up at the stove"))
row = Image.open(D / "all-row.jpg").convert("RGB"); row = row.resize((W, row.height * W // row.width), Image.LANCZOS)
s = Image.new("RGB", (W, row.height + 3 * (h + 78) + 10), (24, 26, 30)); s.paste(row, (0, 0)); d = ImageDraw.Draw(s); y = row.height
for key, name, words in SHIPS:
    d.text((14, y + 18), name, (240, 232, 214), face(40, True)); d.text((330, y + 27), words, (190, 188, 180), face(29)); y += 74
    for k, v in enumerate(("angle", "front", "side", "above")): i = Image.open(D / f"{key}-{v}.jpg").convert("RGB").resize((w, h), Image.LANCZOS); s.paste(i, (k * (w + gap), y))
    y += h + 4
s.save(D.parent / "sheet.jpg", quality=88)
