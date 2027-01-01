"""The dressed figure playing takes out of takes.bin, beside the stick figure of the recording itself: wrong axes show at once.
python3 -I takes_show.py FOLDER FIGURE(.json and 9.glb) TAKES.bin OUT TAKE[:from:to]...   -> OUT.mp4 and OUT.jpg. No game, no card.

Left the recording, right ours read back from the file; above from the side, below from ahead. The shoulder girdle is left
still here (bones.rs does it in the game), so a raised shoulder looks worse than there."""
import json, struct, subprocess, sys, numpy as np
from pathlib import Path
from PIL import Image, ImageDraw
sys.path.insert(0, str(Path(__file__).resolve().parent)); import takes as tk

def read(path):
    b = Path(path).read_bytes(); n = struct.unpack('<I', b[8:12])[0]; h = json.loads(b[12:12 + n]); return h, np.frombuffer(b, '<i2', offset=12 + n).reshape(-1, h['wide']).astype(float)

def rot(q):
    x, y, z, w = np.moveaxis(q / np.linalg.norm(q, axis=-1, keepdims=True), -1, 0)
    return np.stack([1 - 2 * (y * y + z * z), 2 * (x * y - z * w), 2 * (x * z + y * w), 2 * (x * y + z * w), 1 - 2 * (x * x + z * z), 2 * (y * z - x * w), 2 * (x * z - y * w), 2 * (y * z + x * w), 1 - 2 * (x * x + y * y)], -1).reshape(*x.shape, 3, 3)

def arc(a, b):
    a, b = tk.unit(a), tk.unit(b); c = np.cross(a, b); d = a @ b; K = np.array([[0, -c[2], c[1]], [c[2], 0, -c[0]], [-c[1], c[0], 0]]); return np.eye(3) + K + K @ K / (1 + d)

class Figure:
    def __init__(self, stem):
        d = json.load(open(stem + '.json')); self.names = d['bones']; self.up = d['parents']; self.made = np.array(d['made']); self.I = {n: i for i, n in enumerate(self.names)}; self.rest = tk.ours(stem + '.json')
        b = open(stem + '9.glb', 'rb').read(); n = struct.unpack('<I', b[12:16])[0]; j = json.loads(b[20:20 + n]); raw = b[28 + n:]
        def get(i):
            a = j['accessors'][i]; v = j['bufferViews'][a['bufferView']]; t = {5126: '<f4', 5123: '<u2', 5125: '<u4', 5121: 'u1'}[a['componentType']]; w = dict(SCALAR=1, VEC2=2, VEC3=3, VEC4=4)[a['type']]
            return np.frombuffer(raw, t, a['count'] * w, v.get('byteOffset', 0) + a.get('byteOffset', 0)).reshape(a['count'], w)
        V, F, C, J, W = [], [], [], [], []; at = 0; joints = j['skins'][0]['joints']; to = np.array([self.I[j['nodes'][k]['name']] for k in joints])
        for p in j['meshes'][0]['primitives']:
            A = p['attributes']; v = get(A['POSITION']); base = np.array(j['materials'][p['material']]['pbrMetallicRoughness'].get('baseColorFactor', [1, 1, 1, 1])[:3]); name = j['materials'][p['material']]['name']
            V.append(v); F.append(get(p['indices']).reshape(-1, 3) + at); J.append(to[get(A['JOINTS_0'])]); W.append(get(A['WEIGHTS_0'])); at += len(v); c = base * (get(A['COLOR_0'])[:, :3] if 'COLOR_0' in A else 1); C.append(np.broadcast_to(np.sqrt(np.clip(c if name != 'Hair' else c * .5, 0, 1)), (len(v), 3)))
        self.V, self.F, self.C, self.J, self.W = map(np.concatenate, (V, F, C, J, W))
    def skin(self, turn, hips):
        """turn: our 19, in the world."""
        r, m, I = self.rest, self.made, self.I; T = np.tile(np.eye(3), (len(m), 1, 1)); S = T.copy(); t = lambda n: turn[tk.N[n]]
        for n, k in (('hips', 'hips'), ('spine_1', 'spine'), ('spine_2', 'chest'), ('chest', 'chest'), ('neck_1', 'neck'), ('neck_2', 'head'), ('head', 'head')): T[I[n]] = t(k)
        for s in 'lr':
            for n in ('collar_', 'blade_', 'muscle_', 'shoulder_half_'): T[I[n + s]] = t('chest')
            for n in ('upper_', 'fore_', 'hand_', 'thigh_', 'shin_', 'foot_', 'toe_'): T[I[n + s]] = t(n + s)
            a = arc(m[I['fore_' + s]] - m[I['upper_' + s]], r['fore_' + s] - r['upper_' + s]); f = arc(a @ (m[I['hand_' + s]] - m[I['fore_' + s]]), r['hand_' + s] - r['fore_' + s]) @ a; S[I['upper_' + s]] = a
            for n in ('fore_', 'hand_', 'fore_twist_'): S[I[n + s]] = f
            T[I['fore_twist_' + s]] = t('fore_' + s)
            for i, n in enumerate(self.names):
                if n[0] == 'f' and n[1].isdigit() and n.endswith('_' + s): T[i], S[i] = t('hand_' + s), f
        M = T @ S
        for s in 'lr':
            for h, a, b in (('shoulder_half_', 'blade_', 'upper_'), ('elbow_half_', 'upper_', 'fore_'), ('hip_half_', 'hips', 'thigh_'), ('knee_half_', 'thigh_', 'shin_')):
                u, _, v = np.linalg.svd(M[I[a if a == 'hips' else a + s]] + M[I[b + s]]); M[I[h + s]] = u @ v
        for i, n in enumerate(self.names):
            if n == 'head': head = i
            elif self.up[i] == I['head'] or (i > I['head'] and self.up[i] != 0 and n.split('_')[0] in ('lip', 'nose', 'chin', 'tongue', 'jaw', 'corner', 'lid', 'low', 'brow', 'eye', 'cheek')): M[i] = M[I['head']]
        P = np.zeros_like(m); P[0] = hips
        for i in range(1, len(m)): u = self.up[i]; P[i] = P[u] + M[u] @ (m[i] - m[u])
        return np.einsum('vk,vkij,vkj->vi', self.W, M[self.J], self.V[:, None] - m[self.J]) + np.einsum('vk,vkj->vj', self.W, P[self.J])

def look(side):
    f = dict(side=[-1., 0, 0], ahead=[.35, -.05, 1.])[side]; f = tk.unit(np.array(f)); r = tk.unit(np.cross(f, [0, 1., 0])); return r, np.cross(r, f), f

def draw(img, V, F, C, view, mid, k, x0):
    r, u, f = view; h, w = img.shape[:2]; X = np.c_[(V - mid) @ r * k + x0, h / 2 - (V - mid) @ u * k, (V - mid) @ f]; q = V[F]; n = tk.unit(np.cross(q[:, 1] - q[:, 0], q[:, 2] - q[:, 0])); lit = .35 + .65 * np.clip(n @ tk.unit(-f + .9 * u - .5 * r), 0, 1)
    keep = n @ f < .15; Z = np.full((h, w), 1e9); col = C[F].mean(1) * lit[:, None] * 255
    for t in np.flatnonzero(keep):
        a, b, c = X[F[t]]; xa, xb = int(max(0, min(a[0], b[0], c[0]))), int(min(w - 1, max(a[0], b[0], c[0]) + 1)); ya, yb = int(max(0, min(a[1], b[1], c[1]))), int(min(h - 1, max(a[1], b[1], c[1]) + 1)); e = (b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1])
        if xb < xa or yb < ya or abs(e) < 1e-9: continue
        gx, gy = np.meshgrid(np.arange(xa, xb + 1), np.arange(ya, yb + 1)); wb = ((gx - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (gy - a[1])) / e; wc = ((b[0] - a[0]) * (gy - a[1]) - (gx - a[0]) * (b[1] - a[1])) / e; z = (1 - wb - wc) * a[2] + wb * b[2] + wc * c[2]; S = Z[ya:yb + 1, xa:xb + 1]; m = (wb >= 0) & (wc >= 0) & (wb + wc <= 1) & (z < S); S[m] = z[m]; img[ya:yb + 1, xa:xb + 1][m] = col[t]

STICK = [('hips', 'spine'), ('spine', 'chest'), ('chest', 'neck'), ('neck', 'head')] + [(a + s, b + s) for s in 'lr' for a, b in (('upper_', 'fore_'), ('fore_', 'hand_'), ('thigh_', 'shin_'), ('shin_', 'foot_'), ('foot_', 'toe_'))] + [('chest', 'upper_l'), ('chest', 'upper_r'), ('hips', 'thigh_l'), ('hips', 'thigh_r')]

def main(folder, stem, bin_, out, *which):
    fig = Figure(stem); h, rows = read(bin_); p, files = tk.person(folder, stem + '.json', h['who']); W, H, k = 420, 420, 175; film = subprocess.Popen(['ffmpeg', '-v', 'error', '-y', '-f', 'rawvideo', '-pix_fmt', 'rgb24', '-s', f'{2 * W}x{2 * H}', '-r', '30', '-i', '-', '-pix_fmt', 'yuv420p', '-crf', '20', out + '.mp4'], stdin=subprocess.PIPE); sheet = []
    for name in which:
        name, a, b, *_ = (name + '::').split(':'); t = next(x for x in h['takes'] if name in x['name']); f = next(f for f in files if name in f.name); I, P = tk.lay(p, f)['theirs']; row = rows[t['from']:t['from'] + t['rows']]; a, b = int(a or 0), int(b or t['rows']); own = []
        for i in range(a, b):
            q = row[i]; R = tk.ry(q[2] / 1e4); root = np.array([q[0], 0, q[1]]) / 1e3; turn = np.einsum('ij,njk->nik', R, rot(q[6:82].reshape(19, 4) / 32767)); hips = root + R @ (q[3:6] / 1e4); V = fig.skin(turn, hips); mid = root + [0, .95, 0]; page = []
            for side in ('side', 'ahead'):
                view = look(side); r, u, _ = view; img = np.full((H, 2 * W, 3), (202, 208, 214), float); y = H / 2 - (np.array([0, 0, 0]) - [0, .95, 0]) @ u * k; img[int(y):] = (176, 178, 172)
                for m in np.arange(-3, 3.1, .5):  # marks on the ground, every half metre, so that a slipping foot shows
                    for o in (0, W): x = ((np.round(mid @ r * 2) / 2 + m) - mid @ r) * k + W / 2; img[int(y):int(y) + 9, int(np.clip(x, 0, W - 2)) + o:int(np.clip(x, 0, W - 2)) + o + 2] = 90
                draw(img, V, fig.F, fig.C, view, mid, k, W * 1.5); im = Image.fromarray(img.clip(0, 255).astype('u1')); d = ImageDraw.Draw(im); at = lambda n: ((P[i, I[tk.THEIRS[n]]] - mid) @ r * k + W / 2, H / 2 - (P[i, I[tk.THEIRS[n]]] - mid) @ u * k)
                for m, n in STICK: d.line([at(m), at(n)], fill=(190, 60, 40) if n.endswith('_l') else (40, 80, 170) if n.endswith('_r') else (30, 30, 30), width=5)
                x, y_ = at('head'); d.ellipse([x - 13, y_ - 30, x + 13, y_], outline=(30, 30, 30), width=4); d.text((8, 6), f'{t["name"]} {i / 30:.2f} s   left: the recording, right: ours', fill=(20, 20, 20)); d.text((W + 8, H - 16), 'down: ' + ' '.join(n for j, n in enumerate(('heel l', 'ball l', 'heel r', 'ball r')) if int(q[82]) >> j & 1), fill=(20, 20, 20)); page.append(np.array(im))
            page = np.concatenate(page); film.stdin.write(page.tobytes()); own.append(page)
        sheet.append(np.concatenate([own[j] for j in np.linspace(0, len(own) - 1, 6).astype(int)], 1))
    film.stdin.close(); film.wait(); Image.fromarray(np.concatenate(sheet)).resize((2520, 420 * len(sheet)), Image.LANCZOS).save(out + '.jpg', quality=88)

if __name__ == '__main__': main(*sys.argv[1:])
