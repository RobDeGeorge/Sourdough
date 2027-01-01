"""Skin on the lids, and lower lashes: python3 lidskin.py <head>, once, after mendskin.py, evenears.py and evenmouth.py.
Round the eye a head made anew has no pores and one smeared color (mendskin.py left the eyes out), so its lids looked like plastic. Here they get
fine folds along the edge, pores, the crease over the upper lid, a dark line where the lashes stand, and the moist pink edge of the lower lid.
The head's strip of upper lashes (UPPER points, src/world/bones.rs) gets that of the lower ones after it. With a third word: a picture of before and after.
CREASE=2.4 before it all puts the crease so many mm over the edge, where a head shows none of its own to find; CREASE=0 makes none, where it has one painted."""
import os, sys, json, struct, numpy as np
from PIL import Image
new = sys.argv[1]; P = 'assets/things/people/'; FILE = f'{P}page/{new}.glb'; UPPER, LOW = 240, 24
b = open(FILE, 'rb').read(); n = struct.unpack('<I', b[12:16])[0]; J = json.loads(b[20:20 + n]); B = b[28 + n:]
def read(i):
    a = J['accessors'][i]; v = J['bufferViews'][a['bufferView']]; t = {5126: '<f4', 5123: '<u2', 5125: '<u4', 5121: 'u1'}[a['componentType']]; c = {'SCALAR': 1, 'VEC2': 2, 'VEC3': 3, 'VEC4': 4}[a['type']]; z = np.dtype(t).itemsize
    return np.ndarray((a['count'], c), t, B, v.get('byteOffset', 0) + a.get('byteOffset', 0), (v.get('byteStride') or z * c, z))
mesh = {m['name']: m['primitives'][0] for m in J['meshes']}
part = lambda name: (read(mesh[name]['attributes']['POSITION']).astype(float), read(mesh[name]['indices']).reshape(-1, 3).astype(int))
V, F = part('head.001'); U = read(mesh['head.001']['attributes']['TEXCOORD_0']).astype(float); NV = read(mesh['head.001']['attributes']['NORMAL']).astype(float)
if read(mesh['lashes']['attributes']['POSITION']).shape[0] != UPPER: sys.exit(f'{new}: has its lower lashes already')
step = lambda a, b, x: (lambda t: t * t * (3 - 2 * t))(np.clip((x - a) / (b - a), 0, 1)); bell = lambda x, w: np.exp(-(x / w) ** 2)
def raster(Q, faces, what, W, H, depth=None):
    """`what` of the points over a picture, `Q` being where they lie in it; the smallest `depth` wins."""
    out = np.full((H, W, what.shape[1]), np.nan); z = np.full((H, W), 9.)
    for f in faces:
        x, y = Q[f, 0], Q[f, 1]; x0, x1, y0, y1 = max(int(x.min()), 0), min(int(x.max()) + 1, W - 1), max(int(y.min()), 0), min(int(y.max()) + 1, H - 1); d = (y[1] - y[2]) * (x[0] - x[2]) + (x[2] - x[1]) * (y[0] - y[2])
        if x1 < x0 or y1 < y0 or abs(d) < 1e-9: continue
        gx, gy = np.meshgrid(np.arange(x0, x1 + 1), np.arange(y0, y1 + 1)); a = ((y[1] - y[2]) * (gx - x[2]) + (x[2] - x[1]) * (gy - y[2])) / d; c = ((y[2] - y[0]) * (gx - x[2]) + (x[0] - x[2]) * (gy - y[2])) / d; e = 1 - a - c; q = np.zeros_like(a) if depth is None else a * depth[f[0]] + c * depth[f[1]] + e * depth[f[2]]
        k = (a >= -.01) & (c >= -.01) & (e >= -.01) & (q < z[gy, gx]); z[gy[k], gx[k]] = q[k]; out[gy[k], gx[k]] = (a[..., None] * what[f[0]] + c[..., None] * what[f[1]] + e[..., None] * what[f[2]])[k]
    return out, z
def noise(x, y, seed):
    g = np.random.default_rng(seed).standard_normal((256, 256)); i, j = np.floor(x).astype(int), np.floor(y).astype(int); u, v = step(0, 1, x - i), step(0, 1, y - j); at = lambda a, c: g[(j + c) % 256, (i + a) % 256]
    return (at(0, 0) * (1 - u) + at(1, 0) * u) * (1 - v) + (at(0, 1) * (1 - u) + at(1, 1) * u) * v
D = f'{P}skin/{new}-'; skin = np.asarray(Image.open(D + 'skin.png').convert('RGB')).astype(float); high = np.asarray(Image.open(D + 'height.png').convert('L')).astype(float); h, w = high.shape
light = lambda v: np.where(v < 10.31, v / 3294.6, ((v / 255 + .055) / 1.055) ** 2.4); dark = lambda v: 255 * np.where(v < .0031308, v * 12.92, 1.055 * np.maximum(v, 1e-6) ** (1 / 2.4) - .055)
old = (skin.copy(), high.copy()); S, HX, HY = 5e-5, .021, .016; lower = []
def front(Q, c): return np.c_[(Q[:, 0] - c[0] + HX) / S, (HY - Q[:, 1] + c[1]) / S]
def near(Q, f, c, r): T = Q[f]; return f[(np.linalg.norm(T - c, axis=2) < r).any(1) & (T[..., 2] < c[2] + .004).all(1)]
seen = []
for side, name in enumerate(('eyes', 'eyes.001')):
    E, EF = part(name); c = np.linalg.lstsq(np.c_[2 * E, np.ones(len(E))], (E ** 2).sum(1), rcond=None)[0][:3]; W, H = int(2 * HX / S), int(2 * HY / S); out = np.sign(c[0])   # `out`: toward the ear
    near_skin = near(V, F, c, .034); skinned, z = raster(front(V, c), near_skin, np.c_[V, NV], W, H, V[:, 2]); _, ball = raster(front(E, c), EF, E, W, H, E[:, 2]); hole = (ball < z) & (ball < 5)
    xs = np.flatnonzero(hole.any(0)); top = np.array([np.flatnonzero(hole[:, x])[0] for x in xs]); low = np.array([np.flatnonzero(hole[:, x])[-1] for x in xs])
    rim = np.array([skinned[y - 2, x, :3] for x, y in zip(xs, top)] + [skinned[y + 2, x, :3] for x, y in zip(xs, low)]); rim_low = np.r_[np.zeros(len(xs)), np.ones(len(xs))]; good = ~np.isnan(rim[:, 0]); rim, rim_low = rim[good], rim_low[good]
    # The crease: going up from the edge, past the rim's own underside, the first place where the skin turns to face downwards.
    def turns(x, y): n = skinned[max(y - 240, 0):y, x, 4][::-1]; face = np.flatnonzero(n > .15); under = np.flatnonzero(n[face[0]:] < -.02) if len(face) else []; return face[0] + under[0] if len(under) else 0
    crease = np.array([turns(x, y) for x, y in zip(xs, top)], float); crease = np.where(crease == 0, np.nan, crease); mid = np.nanmedian(crease) if np.isfinite(crease).any() else 90.
    crease = np.convolve(np.pad(np.where(np.isnan(crease), mid, crease), 30, 'edge'), np.ones(61) / 61, 'valid')
    said = os.environ.get('CREASE'); crease = crease if said is None else np.full(len(xs), float(said) / 1000 / S)
    # What every dot of the picture lies on; the lining of the lids has the same dots, so the foremost.
    there, _ = raster(U * (w, h) - .5, near_skin, V, w, h, V[:, 2]); ys, xx = np.nonzero(~np.isnan(there[..., 0])); X = there[ys, xx]; far = np.full(len(X), 9.); which = np.zeros(len(X), int)
    for at in np.array_split(np.arange(len(X)), max(1, len(X) // 2000)): q = np.linalg.norm(X[at][:, None] - rim[None], axis=2); which[at] = q.argmin(1); far[at] = q.min(1)
    d, below = far * 1000, rim_low[which]; s = (X[:, 0] - c[0]) * out * 1000; up = (X[:, 1] - c[1]) * 1000; t = np.clip((X[:, 0] - c[0] + HX) / S, xs[0], xs[-1]) - xs[0]
    fold = (np.interp(t, np.arange(len(xs)), top) * -S + HY) * 1000 + np.interp(t, np.arange(len(xs)), crease) * S * 1000; over = up - fold; wide = 1 - step(.85, 1.08, np.abs(s - (xs.mean() * S - HX) * out * 1000) / (len(xs) * S * 500))
    # Only where there is nothing: pores of its own stay.
    k = np.exp(-np.linspace(-2, 2, 25) ** 2); k /= k.sum(); blur = lambda q: np.apply_along_axis(np.convolve, 0, np.apply_along_axis(np.convolve, 1, q, k, 'same'), k, 'same')
    y0, y1, x0, x1 = max(ys.min() - 30, 0), ys.max() + 30, max(xx.min() - 30, 0), xx.max() + 30; lot = blur(np.abs(old[1][y0:y1, x0:x1] - 128))[ys - y0, xx - x0]; empty = (1 - step(3., 8., lot)) * (1 - step(11, 15, d)); usual = np.abs(old[1][ys, xx] - 128)[(d > 9) & (lot > 8)].mean()
    wide = wide * (said is None or float(said) > 0)
    bend = noise(s / 3.1, d / 2.2, 1) * .35; lines = noise(s / 3.4, d / .72 + bend * 1.6, 2) * .9 + noise(s / 1.5 + d / 1.3, d / 1.2 - s / 2.8, 3) * .45 + noise(s / .55, d / .55, 4) * .5; lines *= (.35 + .65 * step(.6, 2., d)); groove = bell(over, .45) * (1 - below) * wide
    high[ys, xx] += empty * lines * usual * .85 - groove * 34 - bell(over - 1.0, .3) * (1 - below) * wide * 8
    veins = noise(s / 4, d / 3, 5) * .035; grain = (lines * .030 + veins)[:, None] * (1., 1.25, 1.2); col = light(skin[ys, xx]) * (1 + empty[:, None] * grain)
    lay = lambda col, much, by: col * (1 + np.clip(much, 0, 1)[:, None] * (np.array(by) - 1))
    col = lay(col, (1 - step(2, 7, d)) * .6, (.97, .92, .92)); col = lay(col, groove, (.62, .50, .47)); col = lay(col, bell(over, 1.6) * (1 - below) * wide * .5, (.86, .76, .74))
    inner = 1 - step(-10.5, -7.5, s)   # the corner by the nose, where no lashes stand
    col = lay(col, (1 - step(.35, 1.25, d)) * (1 - below), (.42, .32, .30)); col = lay(col, bell(d - 1.25, .40) * below * (1 - inner), (.66, .55, .53)); col = lay(col, (1 - step(.5, 1.1, d)) * below, (1.06, .84, .82)); col = lay(col, inner * (1 - step(.8, 2.6, d)), (1.04, .74, .72))
    skin[ys, xx] = dark(col.clip(0, 1))
    # Lower lashes: they stand a millimeter under the edge, from a quarter of the way to the outer corner.
    for i in np.linspace(.20, .96, LOW):
        x = int(xs[0] + (len(xs) - 1) * (i if out > 0 else 1 - i)); y = low[x - xs[0]] + 22; root = skinned[y, x, :3]; way = (root - c) * (1, 0, 1); way /= np.linalg.norm(way); lower.append([root, root + way * .0015 - (0, .0008, 0), root + way * .003 - (0, .0020, 0)])
    seen.append((c, hole)); print(new, name, 'edge', len(rim), 'crease mm', round(float(crease.mean() * S * 1000), 1), 'empty', round(float(empty.mean()), 2), 'usual relief', round(float(usual), 1))
if len(sys.argv) > 2:   # the left one from in front, before and after, with the light from above
    c, hole = seen[0]; H, W = hole.shape; q, z = raster(front(V, c), near(V, F, c, .034), np.c_[U * (w, h) - .5, NV], W, H, V[:, 2]); q = np.nan_to_num(q); gx, gy = q[..., 0].clip(0, w - 2), q[..., 1].clip(0, h - 2); px, py = gx.astype(int), gy.astype(int); fx, fy = gx - px, gy - py; rows = []
    of = lambda p: sum(p[py + j, px + i] * (k if p.ndim == 2 else k[..., None]) for i, j, k in ((0, 0, (1 - fx) * (1 - fy)), (1, 0, fx * (1 - fy)), (0, 1, (1 - fx) * fy), (1, 1, fx * fy)))
    for a, r in (old, (skin, high)):
        bump = of(r) / 255 * 2.5e-4; ry, rx = np.gradient(bump, S); N = q[..., 2:] + np.stack([-rx, ry, 0 * rx], -1); N /= np.linalg.norm(N, axis=-1, keepdims=True) + 1e-9; L = np.array((-.4, .55, -.73)); col = light(of(a)) * (.35 + 1.1 * np.clip(N @ L, 0, 1))[..., None]; col[hole] = .55; rows.append(dark(col.clip(0, 1)))
    Image.fromarray(np.concatenate(rows, 1).clip(0, 255).astype(np.uint8)).save(sys.argv[2], quality=92)
if len(sys.argv) > 3: sys.exit()   # only to look
Image.fromarray(skin.clip(0, 255).round().astype(np.uint8)).save(D + 'skin.png'); Image.fromarray(high.clip(0, 255).round().astype(np.uint8)).save(D + 'height.png')
A = mesh['lashes']['attributes']; more = bytearray(B); more += bytes(-len(more) % 4)
for key, add in (('POSITION', np.array(lower).reshape(-1, 3)), ('NORMAL', None), ('COLOR_0', None)):
    a = J['accessors'][A[key]]; had = read(A[key]); q = np.r_[had, add.astype(had.dtype) if add is not None else np.repeat(had[:1], LOW * 6, 0)]; J['bufferViews'].append(dict(buffer=0, byteOffset=len(more), byteLength=q.nbytes)); more += q.tobytes(); more += bytes(-len(more) % 4)
    a.update(bufferView=len(J['bufferViews']) - 1, count=len(q)); a.pop('byteOffset', 0)
    if key == 'POSITION': a['min'], a['max'] = q.min(0).tolist(), q.max(0).tolist()
J['buffers'][0]['byteLength'] = len(more); js = json.dumps(J, separators=(',', ':')).encode(); js += b' ' * (-len(js) % 4)
open(FILE, 'wb').write(struct.pack('<4sII', b'glTF', 2, 28 + len(js) + len(more)) + struct.pack('<I4s', len(js), b'JSON') + js + struct.pack('<I4s', len(more), b'BIN\0') + more)
