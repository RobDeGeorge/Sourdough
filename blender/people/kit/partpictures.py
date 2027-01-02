"""The small pictures by which eyes, nose, mouth, ears and jaw of another head are chosen: only the part itself.
Run in the working folder, with a folder of pictures of all heads, shaved and without a beard: `<head>-front.png` (near:day) and `<head>-side.png` (near:side:day)."""
import glob, os, sys
from PIL import Image
OUT = 'assets/things/people/page/parts/'
# Left, top and width as parts of the picture's width, and how high it is for its width; as PART_WIDE and PART_HIGH in maker.rs, less the frame.
CUTS = {'eyes': ('front', (0.255, 0.505, 0.49), 30 / 62), 'nose': ('front', (0.36, 0.615, 0.28), 1.0), 'mouth': ('front', (0.335, 0.855, 0.33), 40 / 62), 'ears': ('side', (0.33, 0.64, 0.30), 1.0), 'jaw': ('front', (0.17, 0.80, 0.66), 44 / 62)}
if __name__ == '__main__':
    os.makedirs(OUT, exist_ok=True)
    for f in sorted(glob.glob(sys.argv[1] + '/*-front.png')):
        head = os.path.basename(f)[:-10]
        if '-' in head:
            continue
        for part, (side, (left, top, wide), high) in CUTS.items():
            i = Image.open(f'{sys.argv[1]}/{head}-{side}.png').convert('RGB')
            w = i.size[0]
            box = [round(v * w) for v in (left, top, left + wide, top + wide * high)]
            i.crop(box).resize((186, round(186 * high)), Image.LANCZOS).save(f'{OUT}{part}-{head}.jpg', quality=88)
