#!/usr/bin/env python3
"""Which pictures changed, and where: compare.py <before dir> <after dir> <sheet.jpg>

Says how much of each picture changed, most first, and lays before, after and the
changed places side by side. Waves, grass and clouds always move a little: it looks at blurred,
small copies, and a few percent mean nothing. It cannot say whether a change is
better. It catches what vanished, and what changed though nobody meant it to.
A picture that is all one colour is a failure (exit 1)."""
import os, sys
import numpy as np
from PIL import Image, ImageDraw, ImageFilter

before, after, sheet = sys.argv[1:4]
W, H = 640, 360


def small(im):
    return np.asarray(im.resize((160, 90), Image.BOX).filter(ImageFilter.GaussianBlur(1)), dtype=np.int16)


rows, blank = [], []
names = sorted(n for n in os.listdir(after) if n.endswith(".png"))
if not names:
    sys.exit(f"FAIL  no pictures in {after}")
for name in names:
    new = Image.open(os.path.join(after, name)).convert("RGB")
    if small(new).reshape(-1, 3).std(axis=0).max() < 1.5:
        blank.append(name[:-4])
    was = os.path.join(before, name)
    if not os.path.isfile(was):
        continue
    old = Image.open(was).convert("RGB")
    moved = np.abs(small(new) - small(old)).max(axis=2) > 14
    rows.append((moved.mean() * 100, name[:-4], old, new, moved))
rows.sort(key=lambda r: -r[0])
for share, name, *_ in rows:
    print(f"changed {share:5.1f}%  {name}")
for name in blank:
    print(f"FAIL  {name} is all one colour")
gone = [n[:-4] for n in sorted(os.listdir(before)) if n.endswith(".png") and n not in names]
if gone:
    print("not taken this time: " + ", ".join(gone))
if rows:
    page = Image.new("RGB", (W * 3 + 8, (H + 22) * len(rows)), "white")
    draw = ImageDraw.Draw(page)
    for i, (share, name, old, new, moved) in enumerate(rows):
        y = i * (H + 22)
        draw.text((4, y + 5), f"{name}: before | after | changed {share:.1f}%", fill="black")
        new = new.resize((W, H))
        mask = Image.fromarray((moved * 170).astype("uint8")).resize((W, H))
        page.paste(old.resize((W, H)), (0, y + 22))
        page.paste(new, (W + 4, y + 22))
        page.paste(Image.composite(Image.new("RGB", (W, H), "red"), new.convert("L").convert("RGB"), mask), (W * 2 + 8, y + 22))
    page.save(sheet, quality=88)
    print(os.path.abspath(sheet))
sys.exit(1 if blank else 0)
