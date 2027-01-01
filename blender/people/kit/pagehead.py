"""A new head for the character page: python3 pagehead.py <who> <Jr's workshop: .tmp/jr/gnm> <Jr's skins: .tmp/jr/skins-for-page>
Reads the head on the islanders' body (graft.py: suit.npz, face.npz) and the page's old head, and writes
  page/<who>2.glb       skin, two eyes, lashes, as the older heads have them; under the collar it is their neck
  kit.folk              one more head: the base body's points as this head's, worked out from what each point was made of
  skin/<who>2-*.png     its pictures: skin, stubble, height (Jr), a b c d r (Jr, carried over), s (carried over here), eyes as before
With --like <head> it is somebody the page never had: <who>.glb and so on, with eyes, lashes, collar and shine from that head.
Hair, hats and beards need no files: the game moves the older head's by how far the base points lie apart (kit.rs)."""
import json, os, re, shutil, struct, subprocess, sys, numpy as np
from pathlib import Path
who, G, S = sys.argv[1], Path(sys.argv[2]), Path(sys.argv[3]) / sys.argv[1]; like = sys.argv[sys.argv.index('--like') + 1] if '--like' in sys.argv else who; new = who + '2' if like == who else who; A = Path('assets/things/people'); T = G / 'three' / who
step = lambda a, b, x: (lambda t: t * t * (3 - 2 * t))(np.clip((x - a) / (b - a), 0, 1))
KIND = {5121: 'u1', 5123: '<u2', 5125: '<u4', 5126: '<f4'}; WIDE = {'SCALAR': 1, 'VEC2': 2, 'VEC3': 3, 'VEC4': 4}
raw = (A / f'page/{like}.glb').read_bytes(); k = struct.unpack('<I', raw[12:16])[0]; g = json.loads(raw[20:20 + k]); raw = raw[28 + k:]
def get(i):
    c = g['accessors'][i]; v = g['bufferViews'][c['bufferView']]; w = WIDE[c['type']]; t = np.dtype(KIND[c['componentType']])
    return np.ndarray((c['count'], w), t, raw, v.get('byteOffset', 0) + c.get('byteOffset', 0), (v.get('byteStride', w * t.itemsize), t.itemsize)).copy()
old = [{**{n: get(i) for n, i in m['primitives'][0]['attributes'].items()}, 'F': get(m['primitives'][0]['indices']).astype(int).reshape(-1, 3)} for m in g['meshes']]

z, f = np.load(T / 'game/suit.npz'), np.load(T / 'game/face.npz', allow_pickle=True); P = z['P'].copy()
# The neck all collars were made for: a tube, so wide in every direction. Shoulders under the collar are drawn in to it.
MID, LOW = .014, 1.4365
ring = old[0]['POSITION']; ring = ring[(ring[:, 1] > 1.44) & (ring[:, 1] < 1.475)]; way = np.arctan2(ring[:, 0], ring[:, 2] - MID); far = np.hypot(ring[:, 0], ring[:, 2] - MID); by = np.argsort(way); way, far = way[by], far[by]
q = np.arctan2(P[:, 0], P[:, 2] - MID); r = np.hypot(P[:, 0], P[:, 2] - MID); tube = np.interp(q, np.r_[way - 2 * np.pi, way, way + 2 * np.pi], np.r_[far, far, far]); w = step(1.520, 1.452, P[:, 1]) * (P[:, 1] > 1.42) * (1 - step(-.040, -.058, P[:, 2]) * step(1.478, 1.488, P[:, 1])); to = r * (1 - w) + tube * w
P[:, 0], P[:, 2] = np.sin(q) * to, np.cos(q) * to + MID
F = z['F']; F = F[(P[F][:, :, 1] > LOW).all(1)]
one, back = np.unique(z['P'].round(7), axis=0, return_inverse=True); back = back.ravel(); n = np.cross(P[F[:, 1]] - P[F[:, 0]], P[F[:, 2]] - P[F[:, 0]]); N = np.zeros((len(one), 3)); [np.add.at(N, back[F[:, i]], n) for i in range(3)]; N = N[back]; N /= np.linalg.norm(N, axis=1)[:, None] + 1e-15
if np.median((N * z['N'])[P[:, 1] > 1.55].sum(1)) < 0: N, F = -N, F[:, ::-1]
use, F = np.unique(F, return_inverse=True); F = F.reshape(-1, 3); inside = np.clip(np.maximum(f['inside'], f['lining']), 0, 1)[use][:, None]
print(who, len(use), 'points,', len(F), 'triangles; inside of mouth and nose', int((inside > .5).sum()))
head = dict(POSITION=P[use], NORMAL=N[use], TEXCOORD_0=z['U'][use], COLOR_0=np.c_[1 - inside * (1 - np.array([[.16, .065, .052]])), np.ones(len(use))], F=F)
names = list(map(str, f['names'])); at = f['middle'][[names.index('eye_l'), names.index('eye_r')]]; radius = float(np.load(T / 'bent.npz')['radius'].mean()); parts = [head]; was = []
for m, eye in zip(old[1:3], at):
    p = m['POSITION'].astype(float); mid = (p.min(0) + p.max(0)) / 2; r = np.ptp(p[:, 1]) / 2; mid[2] = p[:, 2].min() + r; was.append((mid, r)); parts.append({**m, 'POSITION': eye + (p - mid) * radius / r, 'COLOR_0': np.ones((len(p), 4))})
print('eyes from', [m.round(4).tolist() for m, _ in was], round(was[0][1], 4), 'to', at.round(4).tolist(), radius)
lash = old[3]; assert len(f['lash_P']) == len(lash['POSITION']); parts.append({**lash, 'POSITION': f['lash_P'], 'COLOR_0': lash['COLOR_0'] / 65535.})

# The file: every material asks for a relief of its own where the skin has one, or no slopes would be made for it.
import io; from PIL import Image
flat = io.BytesIO(); Image.new('RGB', (4, 4), (128, 128, 255)).save(flat, 'PNG'); blob, views, acc, meshes = b'', [], [], []
def put(b):
    global blob; blob += b'\0' * (-len(blob) % 4); views.append(dict(buffer=0, byteOffset=len(blob), byteLength=len(b))); blob += b; return len(views) - 1
def add(a, kind, t, bounds=False):
    a = np.ascontiguousarray(a); acc.append(dict(bufferView=put(a.tobytes()), componentType=t, count=len(a), type=kind, **(dict(min=a.min(0).tolist(), max=a.max(0).tolist()) if bounds else {}), **(dict(normalized=True) if t == 5123 and kind != 'SCALAR' else {}))); return len(acc) - 1
for m, name, mat in zip(parts, ('head.001', 'eyes', 'eyes.001', 'lashes'), (0, 1, 1, 2)):
    a = dict(POSITION=add(m['POSITION'].astype('<f4'), 'VEC3', 5126, True), NORMAL=add(m['NORMAL'].astype('<f4'), 'VEC3', 5126), COLOR_0=add((np.clip(m['COLOR_0'], 0, 1) * 65535 + .5).astype('<u2'), 'VEC4', 5123))
    if 'TEXCOORD_0' in m: a['TEXCOORD_0'] = add(m['TEXCOORD_0'].astype('<f4'), 'VEC2', 5126)
    meshes.append(dict(name=name, primitives=[dict(attributes=a, indices=add(m['F'].reshape(-1, 1).astype('<u4' if len(m['POSITION']) > 65535 else '<u2'), 'SCALAR', 5125 if len(m['POSITION']) > 65535 else 5123), material=mat)]))
plain = lambda name, rough, **more: dict(name=name, doubleSided=True, pbrMetallicRoughness=dict(metallicFactor=0, roughnessFactor=rough), **more)
j = dict(asset=dict(version='2.0'), scene=0, scenes=[dict(nodes=[0, 1, 2, 3])], nodes=[dict(mesh=i, name=n) for i, n in enumerate(('Head', 'Eye_0', 'Eye_1', 'Lashes'))], meshes=meshes, accessors=acc, materials=[plain(f'PaintSkin_{new}', .52, normalTexture=dict(index=0)), plain(f'PaintWet_{new}', .1), plain('PaintWool', .85)],
         textures=[dict(source=0)], images=[dict(bufferView=put(flat.getvalue()), mimeType='image/png')], bufferViews=views); blob += b'\0' * (-len(blob) % 4); j['buffers'] = [dict(byteLength=len(blob))]
s = json.dumps(j, separators=(',', ':')).encode(); s += b' ' * (-len(s) % 4); (A / f'page/{new}.glb').write_bytes(struct.pack('<III', 0x46546C67, 2, 28 + len(s) + len(blob)) + struct.pack('<II', len(s), 0x4E4F534A) + s + struct.pack('<II', len(blob), 0x004E4942) + blob)

# The base body as this head: from the old one, moved until what is made of it lies where the new skin is.
b = (A / 'kit.folk').read_bytes(); k = struct.unpack('<I', b[:4])[0]; info, b = json.loads(b[4:4 + k]), b[4 + k:]; many = info['points']; info['heads'] = [h for h in info['heads'] if h['id'] != new]
if 'grown' in info: b = b[:info['grown']]; info['heads'] = [h for h in info['heads'] if h['points'] < info['grown']]
own = next(h for h in info['heads'] if h['id'] == like); H = np.frombuffer(b, '<f4', many * 3, own['points']).reshape(-1, 3).astype(float); H = np.c_[H[:, 0], H[:, 2], -H[:, 1]]; B = H.copy()
of, share = z['of'], z['by'].copy(); up = P[:, 1] > 1.40; of, share, goal = of[up], share[up], P[up]
for turn in range(60):
    off = goal - (B[of] * share[:, :, None]).sum(1); add_, much = np.zeros_like(B), np.zeros(many); np.add.at(add_, of, off[:, None] * share[:, :, None]); np.add.at(much, of, share); hit = much > 1e-6; B[hit] += add_[hit] / much[hit][:, None]
off = np.linalg.norm(goal - (B[of] * share[:, :, None]).sum(1), axis=1) * 1e3; print('base points: skin lies off by mm', np.median(off).round(3), np.percentile(off, 99).round(3))
for name, eye, (mid, r) in zip(('eye_l', 'eye_r'), at, was):
    i = np.frombuffer(b, '<u2', info['groups'][name]['many'], info['groups'][name]['at']); c = H[i].mean(0); side = np.argmin(np.abs(at[:, 0] - c[0])); r_ = np.linalg.norm(H[i] - c, axis=1).mean(); B[i] = at[side] + (H[i] - c) * radius / was[side][1]
info['heads'].append({**own, 'id': new, 'points': len(b)}); b += np.c_[B[:, 0], -B[:, 2], B[:, 1]].astype('<f4').tobytes(); s = json.dumps(info, separators=(',', ':')).encode(); s += b' ' * (-len(s) % 4); (A / 'kit.folk').write_bytes(struct.pack('<I', len(s)) + s + b)

# Its pictures. How it shines is carried over as Jr carries the masks: every dot asks the nearest place of the old skin.
for l in 'abdr': shutil.copy(S / f'{who}-{l}.png', A / f'skin/{new}-{l}.png')
shutil.copy(next(p for p in (S / f'{who}-h-c.png', S / f'{who}-f-c.png', S / f'{who}-c.png') if p.exists()), A / f'skin/{new}-c.png')
for l in ('skin', 'stubble', 'height'): shutil.copy(S / f'{who}-{l}.png', A / f'skin/{new}-{l}.png')
# Nose and ears are darker and redder in it than the cheeks, as a camera's light left them: by lamp that looks like a stain. Broad differences
# are taken back by more than half, in the picture going round; pores and freckles are finer than that, and the lips keep their colour.
def even(file, lips, broad=22.0, much=0.62):
    p = np.asarray(Image.open(file).convert('RGB')).astype(np.float32) / 255; p = np.where(p <= 0.04045, p / 12.92, ((p + 0.055) / 1.055) ** 2.4)
    h, w = p.shape[:2]; up = np.r_[0:h, h - 1:-1:-1]; fall = np.exp(-2 * (np.pi * broad) ** 2 * (np.fft.fftfreq(2 * h)[:, None] ** 2 + np.fft.rfftfreq(w) ** 2))
    blur = lambda x: np.fft.irfft2(np.fft.rfft2(x[up]) * fall, s=(2 * h, w))[:h]
    m = np.asarray(Image.open(lips).convert('RGBA').getchannel('A').resize((w, h), Image.BILINEAR)).astype(np.float32) / 255; keep = 1 - blur(np.clip(m * 3, 0, 1)).clip(0, 1); part = blur(keep).clip(0.05, 1)
    for i in range(3):
        wide = blur(p[..., i] * keep) / part; p[..., i] *= (np.median(p[..., i]) / wide.clip(0.01)) ** (much * keep)
    red = p[..., 0] / p[..., 1].clip(0.01); most = np.median(red) * 1.22; p[..., 0] *= np.where(red > most, (most + (red - most) * 0.25) / red, 1) * keep + (1 - keep)   # ears glowed
    p = p.clip(0, 1); p = np.where(p <= 0.0031308, p * 12.92, 1.055 * p ** (1 / 2.4) - 0.055); Image.fromarray((p * 255 + 0.5).astype(np.uint8)).save(file)
even(A / f'skin/{new}-skin.png', A / f'skin/{new}-a.png')
for l in 'ei': shutil.copy(A / f'skin/{like}-{l}.png', A / f'skin/{new}-{l}.png')
if '--shape' in sys.argv: sys.exit()   # the pictures are there already
code = (G / 'carry.py').read_text(); plainest = np.median(np.asarray(Image.open(A / f'skin/{like}-s.png').convert('RGBA')).reshape(-1, 4), 0).tolist()
code = code.replace("for l in 'abcdr':", "for l in 's':").replace('r=[128]*4)', f'r=[128]*4,s={plainest})'); assert "for l in 's'" in code and 's=[' in code
tmp = Path(os.environ.get('WORK', '.')); (tmp / 'shine').mkdir(exist_ok=True); (tmp / 'carry_s.py').write_text(code)
subprocess.run([sys.executable, str(tmp / 'carry_s.py'), str(A / f'page/{like}.glb'), str(A / 'skin'), like, str(T / 'skin/where.npz'), str(T / 'face.json'), str(tmp / 'shine')], check=True)
Image.open(tmp / f'shine/{like}-s.png').convert('RGB').save(A / f'skin/{new}-s.png')
