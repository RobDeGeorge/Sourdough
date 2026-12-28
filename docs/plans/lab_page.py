"""One page for each look of the laboratory (note 68): outside, inside, and what it means.
    python3 docs/plans/lab_page.py <folder with the pictures> <folder for the pages>"""
import sys
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont

FROM, TO = Path(sys.argv[1]), Path(sys.argv[2])
F = lambda size, bold=False: ImageFont.truetype(f"/usr/share/fonts/liberation/LiberationSans-{'Bold' if bold else 'Regular'}.ttf", size)
LOOKS = {
    1: ("Under the hill", "Half sunk into the meadow, with turf on top and ivy over the edge. A round glowing door at the end of a way down.",
        ["From the redwoods you see little more than a green mound with three glass eyes in it", "Quiet: it fits the island best, and the portal room feels like deep below", "Most work: the ground itself has to be dug and heaped"]),
    2: ("Glass and concrete", "A broad roof that floats over glass, and one closed tower for the portals with a line of light right round it.",
        ["You see the robots standing in their bays from the meadow, best at night", "Bright inside by day, with the redwoods in every window", "Least work, and the easiest to add rooms to later"]),
    3: ("Landed on six legs", "Round and white, more than three metres over the meadow, with a ring of windows and a ramp with lit edges.",
        ["The boldest: it looks as if it had just landed, like your ship", "The best view: over the cliff to the sea and into the trees", "One robot less, and the smallest portal room of the three"]),
}
SIZE = {1: "About 12 by 18 m", 2: "About 12 by 18 m", 3: "15 m across"}
for k, (title, words, points) in LOOKS.items():
    page = Image.new("RGB", (1920, 2050), (20, 23, 27))
    d = ImageDraw.Draw(page)
    d.text((50, 34), f"Laboratory, look {k} of 3: {title}", font=F(54, True), fill=(240, 238, 230))
    d.text((50, 106), words, font=F(28), fill=(176, 186, 190))
    out = Image.open(FROM / f"{k}-out.png").convert("RGB").resize((1920, 1080))
    page.paste(out.crop((0, 40, 1920, 1000)), (0, 165))
    d.text((50, 1140 - 60), "As you come up from the cliff steps, in the evening", font=F(26), fill=(255, 255, 255), stroke_width=2, stroke_fill=(0, 0, 0))
    inside = Image.open(FROM / f"{k}-within.png").convert("RGB").resize((1280, 720))
    page.paste(inside, (0, 1140))
    d.text((50, 1140 + 672), "Inside, with the roof taken off", font=F(26), fill=(255, 255, 255), stroke_width=2, stroke_fill=(0, 0, 0))
    y = 1160
    for head, lines in (("What is special", points), ("In all three", ["Robots in charging bays, to fetch for practice", "Stands for the portal gun and the laser rifle", "A white room to try portals: blue and orange", f"{SIZE[k]}. No tree is felled, the nearest stands more than 4 m off", "Lit by glowing surfaces, no lamp is needed"])):
        d.text((1320, y), head, font=F(32, True), fill=(120, 214, 240))
        y += 50
        for line in lines:
            now, first = "", True
            for w in line.split() + [None]:
                if w is None or d.textlength(now + " " + w, font=F(25)) > 520:
                    if first:
                        d.ellipse([1322, y + 11, 1331, y + 20], fill=(120, 214, 240))
                    d.text((1346, y), now, font=F(25), fill=(222, 222, 216))
                    y, now, first = y + 33, w or "", False
                else:
                    now = (now + " " + w).strip()
            y += 9
        y += 22
    d.text((50, 1890), "Drawn at the real place beside the redwoods (your note 68), with the real ground, pines and redwoods, but no birches.", font=F(25), fill=(150, 158, 162))
    d.text((50, 1930), "The robots and weapons stand in for the ones you will pick. The game will look a little different. Nothing is built before your Yes.", font=F(25), fill=(150, 158, 162))
    page = page.crop((0, 0, 1920, 1985))
    page.save(TO / f"lab-{k}.jpg", quality=90)
