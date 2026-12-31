"""Makes the moles in the skin of the three lighter and duller: light goes through skin and comes out red, and a dark spot
in it shone like a drop of blood. Run it after new pictures of skin; a second run finds nothing left to do."""
import sys
from pathlib import Path
import numpy as np
from PIL import Image

for name in sys.argv[1:] or ('mara', 'sailor', 'fisher'):
    file = Path(__file__).resolve().parents[3] / f'assets/things/people/skin/islander-{name}.png'; a = np.array(Image.open(file).convert('RGB')).astype(float); high, wide = a.shape[:2]
    spots = []
    for y in range(int(.30 * high), int(.75 * high)):
        for x in range(int(.30 * wide), int(.70 * wide)):
            around = np.median(np.r_[a[[y - 6, y + 6], x - 6:x + 7].reshape(-1, 3), a[y - 6:y + 7, [x - 6, x + 6]].reshape(-1, 3)], axis=0)
            if a[y, x].sum() < around.sum() * .57: spots.append((y, x, around))
    b = a.copy()
    for y, x, around in spots:
        for v in range(y - 1, y + 2):
            for u in range(x - 1, x + 2):
                if a[v, u].sum() < around.sum() * .93: b[v, u] = a[v, u] + (around * (.66, .71, .72) - a[v, u]) * .9 if a[v, u].sum() < around.sum() * .7 else np.maximum(a[v, u], around * .8)
    Image.fromarray(b.round().astype('u1')).save(file); print(name, len(spots), 'points of moles')
