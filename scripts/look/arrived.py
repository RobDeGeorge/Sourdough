#!/usr/bin/env python3
"""How long after the start the world is all there: arrived.py <pictures of the start> <settled 1> <settled 2> <began> [<live's file>] <file to write>

The start's pictures (start-01.png ...) and the settled ones show the same view. Smoke, clouds and leaves differ between
the two settled ones as well: a picture of the start is whole when it differs from the last by hardly more than they do.
It only tells and never fails. Finer than the pace of the pictures, some 3 s, it cannot say."""
import os, sys
import numpy as np
from PIL import Image, ImageFilter

folder, one, two, began, live, to = sys.argv[1:7]
MORE = 2.0  # percent of the picture


def small(path):
    return np.asarray(Image.open(path).convert("RGB").resize((160, 90), Image.BOX).filter(ImageFilter.GaussianBlur(1)), dtype=np.int16)


def differs(a, b):
    return float((np.abs(a - b).max(axis=2) > 14).mean() * 100)


last = small(two)
usual = differs(small(one), last)
shots = sorted(n for n in os.listdir(folder) if n.startswith("start-") and n.endswith(".png"))
seen = [(os.path.getmtime(os.path.join(folder, n)) - float(began), differs(small(os.path.join(folder, n)), last)) for n in shots]
if not seen:
    sys.exit("NOTE  no pictures of the start were taken")
print("after the start, how much is not yet as it stays: " + ", ".join(f"{t:.0f} s {d:.0f}%" for t, d in seen) + f" (two settled ones: {usual:.0f}%)")
# Whole from there on: one that is whole by chance between two that are not does not count.
whole = None
for t, d in reversed(seen):
    if d > usual + MORE:
        break
    whole = t
was = open(live).read().strip() if live and os.path.isfile(live) else ""
beside = f"; live, in its own check: {was}" if was else ""
said = f"{whole:.0f} s" if whole is not None else f"later than {seen[-1][0]:.0f} s"
open(to, "w").write(said + "\n")
grown = whole is None or (was.endswith(" s") and was[0].isdigit() and whole > float(was[:-2]) + 4)
print(f"{'NOTE  ' if grown else ''}all of it is there {said} after the start{beside}")
