"""Behind the ears a head's picture is pulled wide, and each pore becomes a groove: python3 evenears.py <head>, once, after mendskin.py.
How wide a dot of the picture lies on the head is asked of the head itself; where that is far more than elsewhere, about the ears, pores
and grain are laid flat."""
import sys, json, struct, numpy as np
from PIL import Image, ImageDraw, ImageFilter
new = sys.argv[1]; P = 'assets/things/people/'
b = open(f'{P}page/{new}.glb', 'rb').read(); n = struct.unpack('<I', b[12:16])[0]; j = json.loads(b[20:20 + n]); B = b[28 + n:]
def read(i, kind, wide):
    a = j['accessors'][i]; v = j['bufferViews'][a['bufferView']]; at = v.get('byteOffset', 0) + a.get('byteOffset', 0); size = np.dtype(kind).itemsize * wide; step = v.get('byteStride') or size
    return np.stack([np.frombuffer(B, kind, wide, at + k * step) for k in range(a['count'])])
p = next(m for m in j['meshes'] if m['name'].startswith('head'))['primitives'][0]; A = p['attributes']; assert j['accessors'][A['TEXCOORD_0']]['componentType'] == 5126 == j['accessors'][A['POSITION']]['componentType']
X, U = read(A['POSITION'], '<f4', 3), read(A['TEXCOORD_0'], '<f4', 2); I = read(p['indices'], {5123: '<u2', 5125: '<u4'}[j['accessors'][p['indices']]['componentType']], 1).reshape(-1, 3)
W, H = 1024, 512; du = np.stack([U[I[:, 1]] - U[I[:, 0]], U[I[:, 2]] - U[I[:, 0]]], -1) * np.array([W, H])[None, :, None]; dx = np.stack([X[I[:, 1]] - X[I[:, 0]], X[I[:, 2]] - X[I[:, 0]]], -1)
whole = np.abs(np.linalg.det(du)) > 1e-4; wide = np.zeros(len(I)); wide[whole] = np.linalg.svd(dx[whole] @ np.linalg.inv(du[whole]), compute_uv=False)[:, 0]
usual = np.median(wide[whole]); mask = Image.new('L', (W, H)); pen = ImageDraw.Draw(mask); side = np.abs(U[I].mean(1)[:, 0] - .5); high = U[I].mean(1)[:, 1]
for t in np.flatnonzero(whole & (wide > 1.8 * usual) & (side > .20) & (side < .42) & (high > .28) & (high < .64)): pen.polygon([tuple(q) for q in U[I[t]] * (W, H)], fill=int(255 * np.clip((wide[t] / usual - 1.8) / 1.4, .3, 1)))
mask = mask.filter(ImageFilter.MaxFilter(5)).filter(ImageFilter.GaussianBlur(3))
for file, blur in (('height', 0), ('skin', 14)):
    f = f'{P}skin/{new}-{file}.png'; i = Image.open(f); i = i.convert('L' if file == 'height' else 'RGB'); m = np.asarray(mask.resize(i.size, Image.BICUBIC)).astype(np.float32) / 255 * .92; q = np.asarray(i).astype(np.float32)
    flat = 128. if not blur else np.asarray(i.filter(ImageFilter.GaussianBlur(blur))).astype(np.float32); m = m if not blur else m[..., None]
    Image.fromarray((q + (flat - q) * m).clip(0, 255).round().astype(np.uint8)).save(f)
print(new, 'usual mm a dot', round(usual * 1000, 2), 'laid flat', round(float((np.asarray(mask) > 100).mean()), 4)); mask.save(sys.argv[2]) if len(sys.argv) > 2 else None
