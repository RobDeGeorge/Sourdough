"""Round the mouth the painted skin is greenish: python3 evenmouth.py <head>. What is greener there than the cheeks beside it gets
their color, as light or dark as it was. Lips are pinker than any skin, so they stay as they are. Does nothing when run again."""
import sys, numpy as np
from PIL import Image
f = f'assets/things/people/skin/{sys.argv[1]}-skin.png'; q = np.asarray(Image.open(f).convert('RGB')).astype(np.float32); h, w = q.shape[:2]
side = np.abs((np.arange(w) + .5) / w - .5)[None]; v = ((np.arange(h) + .5) / h)[:, None]; step = lambda a, b, x: (lambda t: t * t * (3 - 2 * t))(np.clip((x - a) / (b - a), 0, 1))
light = q @ np.float32([.30, .59, .11]); hue = q / light.clip(8)[..., None]; cheek = np.median(hue[(side > .10) & (side < .15) & (v > .60) & (v < .70)], 0)
near = step(1.15, .85, np.sqrt((side / .105) ** 2 + ((v - .648) / .062) ** 2)); green = hue[..., 1] / hue[..., 0] - cheek[1] / cheek[0]; pink = hue[..., 2] / hue[..., 1] - cheek[2] / cheek[1]; much = near * step(-.006, .010, green) * step(.03, .0, pink)
new = cheek * light[..., None]; Image.fromarray((q + (new - q) * much[..., None]).clip(0, 255).round().astype(np.uint8)).save(f); print(sys.argv[1], 'cheek', cheek.round(2), 'mended', round(float((much > .5).mean()), 4))
