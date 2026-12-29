"""The shirt as it is worn under the waistcoat: without what nobody sees there, so that it cannot come through.
Adds Top_Shirt_Under, the same points with fewer triangles, as the last shape of wardrobe.glb: python3 under.py in.glb out.glb
Last of all scripts: it shares the points and ties of Top_Shirt."""
import json, struct, sys, numpy as np
F, OUT = sys.argv[1:3]; d = open(F, 'rb').read(); n = struct.unpack('<I', d[12:16])[0]; g = json.loads(d[20:20 + n]); o = 28 + n; body = bytearray(d[o:])
T = {5126: '<f4', 5123: '<u2', 5125: '<u4'}
def view(i):
    a = g['accessors'][i]; v = g['bufferViews'][a['bufferView']]; w = {'SCALAR': 1, 'VEC3': 3}[a['type']]; t = np.dtype(T[a['componentType']])
    return np.ndarray((a['count'], w), t, bytes(body), v.get('byteOffset', 0) + a.get('byteOffset', 0), (v.get('byteStride', w * t.itemsize), t.itemsize))
names = [m['name'] for m in g['meshes']]; assert 'Top_Shirt_Under' not in names, 'is in there already'
def mesh(name):
    p = g['meshes'][names.index(name)]['primitives'][0]; a = p['attributes']; return view(a['POSITION']).astype(float), view(a['NORMAL']).astype(float), view(p['indices']).astype(int).reshape(-1, 3), p
P, N, I, prim = mesh('Top_Shirt'); V, _, K, _ = mesh('Top_Waistcoat')
A, B, C = V[K[:, 0]], V[K[:, 1]], V[K[:, 2]]; e1, e2 = B - A, C - A; fn = np.cross(e1, e2); fn /= np.linalg.norm(fn, axis=1)[:, None] + 1e-12; mid = (A + B + C) / 3; big = np.linalg.norm(np.stack([A, B, C]) - mid, axis=2).max(0)
covered = np.zeros(len(P), bool)
for i, (p, r) in enumerate(zip(P, N)):   # from 12 mm inside to 45 mm outside the shirt a piece of the waistcoat lies across
    q = np.where(np.linalg.norm(mid - p, axis=1) < .05 + big)[0]
    if not len(q): continue
    s = p - .012 * r; h = np.cross(r, e2[q]); det = (e1[q] * h).sum(1); ok = np.abs(det) > 1e-14; f = 1 / np.where(ok, det, 1); t = s - A[q]; u = f * (t * h).sum(1); c = np.cross(t, e1[q]); v = f * (c @ r); far = f * (e2[q] * c).sum(1)
    covered[i] = (ok & (u >= -.02) & (v >= -.02) & (u + v <= 1.02) & (far > 0) & (far < .057) & (np.abs(fn[q] @ r) > .5)).any()
free = P[~covered]; deep = np.array([c and np.min(((free - p) ** 2).sum(1)) > .016 ** 2 for p, c in zip(P, covered)])   # 16 mm stay under every edge
stay = I[~deep[I].all(1)]; print('covered', covered.sum(), 'deep', deep.sum(), 'of', len(P), '| triangles', len(I), '->', len(stay))
body = body[:g['buffers'][0]['byteLength']]; body += b'\0' * (-len(body) % 4); at = len(body); a = g['accessors'][prim['indices']]; raw = stay.astype(T[a['componentType']]).tobytes(); body += raw + b'\0' * (-len(raw) % 4)
g['bufferViews'].append(dict(buffer=0, byteLength=len(raw), byteOffset=at, target=34963)); g['accessors'].append(dict(bufferView=len(g['bufferViews']) - 1, componentType=a['componentType'], count=stay.size, type='SCALAR')); g['buffers'][0]['byteLength'] = len(body)
g['meshes'].append(dict(name='Top_Shirt_Under', primitives=[dict(prim, indices=len(g['accessors']) - 1)])); old = next(i for i, q in enumerate(g['nodes']) if q['name'] == 'Top_Shirt'); g['nodes'].append(dict(g['nodes'][old], name='Top_Shirt_Under', mesh=len(g['meshes']) - 1))
for q in [*g['nodes'], *g['scenes']]:
    l = q.get('children', q.get('nodes', []))
    if old in l: l.append(len(g['nodes']) - 1)
js = json.dumps(g, separators=(',', ':')).encode(); js += b' ' * (-len(js) % 4)
open(OUT, 'wb').write(struct.pack('<4sII', b'glTF', 2, 28 + len(js) + len(body)) + struct.pack('<I4s', len(js), b'JSON') + js + struct.pack('<I4s', len(body), b'BIN\0') + bytes(body))
