#!/usr/bin/env python3
"""How long after the start tower, house and rock are there: arrived.py <pictures of the start> <settled 1> <settled 2> <began> <live's file, may be missing> <file to write>

All pictures (start-01.png ...) show the spot `path` of spots.json. Looked at are only the boxes below, for the clouds
alone change more of the picture than a missing tower does. A thing is there once its box looks as it does at the end.
It only tells and never fails. Finer than the pace of the pictures, some 3 s, it cannot say."""
import os, sys
import numpy as np
from PIL import Image, ImageFilter

# Left, top, right, bottom, in parts of the picture: on the thing itself, clear of smoke and sky.
BOXES = {"tower": (0.40, 0.03, 0.49, 0.30), "house": (0.61, 0.51, 0.70, 0.62), "rock": (0.08, 0.70, 0.30, 0.78)}
STILL = 25  # percent of a box that may differ, for shadows and leaves

folder, one, two, began, live, to = sys.argv[1:7]


def small(path):
    return np.asarray(Image.open(path).convert("RGB").resize((320, 180), Image.BOX).filter(ImageFilter.GaussianBlur(1)), dtype=np.int16)


def differs(a, b, box):
    l, t, r, u = (round(v * n) for v, n in zip(box, (320, 180, 320, 180)))
    return float((np.abs(a - b).max(axis=2)[t:u, l:r] > 14).mean() * 100)


last, before = small(two), small(one)
shots = sorted(n for n in os.listdir(folder) if n.startswith("start-") and n.endswith(".png"))
if not shots:
    sys.exit("NOTE  no pictures of the start were taken")
when = [os.path.getmtime(os.path.join(folder, n)) - float(began) for n in shots]
seen = [small(os.path.join(folder, n)) for n in shots]
was = {}
if os.path.isfile(live):
    was = {k: float(v) for k, v in (line.split() for line in open(live)) if v != "never"}
told, note = [], False
with open(to, "w") as out:
    for name, box in BOXES.items():
        if differs(before, last, box) > STILL:
            told.append(f"{name}: not to be judged, its box in arrived.py shows something that moves")
            note = True
            continue
        # There from then on: one that looks right by chance between two that do not does not count.
        there = None
        for t, picture in reversed(list(zip(when, seen))):
            if differs(picture, last, box) > STILL:
                break
            there = t
        beside = f" (live {was[name]:.0f})" if name in was else ""
        first = there is not None and there == when[0]
        told.append(f"{name} " + (f"not yet at {when[-1]:.0f} s" if there is None else f"{'before ' if first else ''}{there:.0f} s") + beside)
        note |= there is None or (name in was and there > was[name] + 4)
        print(name, "never" if there is None else f"{there:.1f}", file=out)
print(f"{'NOTE  ' if note else ''}there after the start: " + ", ".join(told))
