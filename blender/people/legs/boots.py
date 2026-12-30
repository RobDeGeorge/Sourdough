"""The laced boot's shaft goes inside the pants, and the rubber boot gets a clean red band: python3 boots.py in.glb out.glb
Once only, after hems.py: narrower hems had let the shaft out behind. Under the pants the shaft hangs on the shin as they do, or a bent foot would push it out."""
import json, struct, sys, numpy as np
F, OUT = sys.argv[1:3]; d = open(F, 'rb').read(); n = struct.unpack('<I', d[12:16])[0]; g = json.loads(d[20:20 + n]); o = 28 + n
T = {5126: '<f4', 5125: '<u4', 5123: '<u2', 5121: 'u1'}; K = {'SCALAR': 1, 'VEC2': 2, 'VEC3': 3, 'VEC4': 4, 'MAT4': 16}
def view(a):
    v = g['bufferViews'][a['bufferView']]; t = np.dtype(T[a['componentType']]); k = K[a['type']]
    return np.array(np.ndarray((a['count'], k), t, d, o + v.get('byteOffset', 0) + a.get('byteOffset', 0), (v.get('byteStride', k * t.itemsize), t.itemsize)))
data = [view(a) for a in g['accessors']]; bone = [g['nodes'][i]['name'] for i in g['skins'][0]['joints']]; step = lambda a, b, x: (lambda t: t * t * (3 - 2 * t))(np.clip((x - a) / (b - a), 0, 1))
prim = {m['name']: m['primitives'][0] for m in g['meshes']}; get = lambda name, what: data[prim[name]['indices'] if what == 'indices' else prim[name]['attributes'][what]]
def normals(P, I):
    _, at = np.unique(P.round(5), axis=0, return_inverse=True); at = at.reshape(-1); q = P[I]; f = np.cross(q[:, 1] - q[:, 0], q[:, 2] - q[:, 0]); s = np.zeros((at.max() + 1, 3)); [np.add.at(s, at[I[:, k]], f) for k in range(3)]; s = s[at]; return s / (np.linalg.norm(s, axis=1)[:, None] + 1e-12)
# 1. the laced boot
FROM, IN, AIR = .098, .118, .012
P = get('Feet_Laced', 'POSITION').astype(float); J, W = get('Feet_Laced', 'JOINTS_0'), get('Feet_Laced', 'WEIGHTS_0'); C = get('Bottom_Work_Cuffs', 'POSITION').astype(float); new = P.copy()
for side, shin in ((1, 'shin_r'), (-1, 'shin_l')):
    c = C[C[:, 0] * side > 0]
    for i in np.where((P[:, 0] * side > 0) & (P[:, 1] > FROM))[0]:
        s = c[np.abs(c[:, 1] - max(P[i, 1], .112)) < .014]; mid = (s[:, [0, 2]].min(0) + s[:, [0, 2]].max(0)) / 2; r = s[:, [0, 2]] - mid; v = P[i, [0, 2]] - mid; far = np.linalg.norm(v)
        turn = np.abs((np.arctan2(r[:, 1], r[:, 0]) - np.arctan2(v[1], v[0]) + np.pi) % (2 * np.pi) - np.pi); room = np.linalg.norm(r[turn < .35], axis=1).min() - AIR; k = step(FROM, IN, P[i, 1])
        new[i, [0, 2]] = mid + v * (1 + k * (min(1, room / far) - 1)); w = np.zeros(len(bone)); np.add.at(w, J[i], W[i]); w *= 1 - k; w[bone.index(shin)] += k; a = np.argsort(-w)[:4]; J[i], W[i] = a, w[a] / w[a].sum()
print('laced boot: points moved', (np.abs(new - P).max(1) > 1e-6).sum(), 'by at most', (np.linalg.norm(new - P, axis=1).max() * 1e3).round(1), 'mm')
a = prim['Feet_Laced']['attributes']; I = get('Feet_Laced', 'indices').reshape(-1, 3).astype(int); moved = np.abs(new - P).max(1) > 1e-6; N = get('Feet_Laced', 'NORMAL'); fresh = normals(new, I); N[moved] = fresh[moved] * np.where((fresh * normals(P, I)).sum(1) < -2, -1, 1)[moved][:, None]; data[a['POSITION']] = new.astype('<f4')
# 2. the rubber boot: cut along two heights, so that the colour has an edge to end at
LOW, HIGH = .374, .388; a = prim['Feet_SeaBoot']['attributes']; A = {k: data[i] for k, i in a.items()}; I = get('Feet_SeaBoot', 'indices').reshape(-1, 3).astype(int); top = 65535.
C = A['COLOR_0'] / top; red = (C[:, 0] > 2.5 * C[:, 2]) & (C[:, 0] > .03); assert red.sum() > 20, 'done already?'; paint = np.median(C[red], 0); P = A['POSITION']
plain = np.where(~red & (np.abs(P[:, 1] - .38) < .03))[0]
for i in np.where(red)[0]: C[i] = C[plain[np.argmin(((P[plain] - P[i]) ** 2).sum(1))]]
A['COLOR_0'] = (C * top).round().astype('<u2'); rows = {k: [*v] for k, v in A.items()}
def between(i, j, h, known):
    if (i, j) in known: return known[i, j]
    t = (h - rows['POSITION'][i][1]) / (rows['POSITION'][j][1] - rows['POSITION'][i][1]); near = i if t < .5 else j
    for k, v in rows.items(): x = v[near].copy() if k in ('JOINTS_0', 'WEIGHTS_0') else v[i] * (1 - t) + v[j] * t; v.append(np.asarray(x.round() if k == 'COLOR_0' else x, A[k].dtype))
    rows['POSITION'][-1][1] = h; known[i, j] = known[j, i] = len(rows['POSITION']) - 1; return known[i, j]
tri = I.tolist()
for h in (LOW, HIGH):
    out, known = [], {}
    for t in tri:
        up = [rows['POSITION'][i][1] > h for i in t]
        if sum(up) in (0, 3): out.append(t); continue
        k = next(k for k in range(3) if up.count(up[k]) == 1); i, j, l = t[k], t[(k + 1) % 3], t[(k + 2) % 3]; p, q = between(*sorted((i, j)), h, known), between(*sorted((i, l)), h, known); out += [[i, p, q], [p, j, l], [p, l, q]]
    tri = out
P = np.array(rows['POSITION']); I = np.array(tri); q = P[I]; mid = q.mean(1); band = (mid[:, 1] > LOW) & (mid[:, 1] < HIGH); f = np.cross(q[:, 1] - q[:, 0], q[:, 2] - q[:, 0]); leg = [np.mean([P[(P[:, 0] * s > 0) & (np.abs(P[:, 1] - .38) < .02)][:, k] for k in (0, 2)], 1) for s in (1, -1)]
mids = np.where(mid[:, :1] > 0, leg[0], leg[1]); band &= ((mid[:, [0, 2]] - mids) * f[:, [0, 2]]).sum(1) > 0; dyed = {}
for t in np.where(band)[0]:
    for k in range(3):
        i = I[t, k]
        if i not in dyed:
            for v in rows.values(): v.append(v[i].copy())
            dyed[i] = len(rows['POSITION']) - 1; rows['COLOR_0'][-1] = (paint * top).round().astype('<u2')
        I[t, k] = dyed[i]
for k, i in a.items(): data[i] = np.array(rows[k], A[k].dtype)
data[prim['Feet_SeaBoot']['indices']] = I.reshape(-1, 1).astype(T[g['accessors'][prim['Feet_SeaBoot']['indices']]['componentType']]); print('rubber boot: triangles', len(get('Feet_SeaBoot', 'indices')) // 3, 'of them red', band.sum(), 'points', len(P), 'colour', paint.round(3))
# written anew, every list by itself
body = bytearray(); views = []
for a, x in zip(g['accessors'], data):
    old = g['bufferViews'][a['bufferView']]; raw = x.tobytes(); views.append({**{k: v for k, v in old.items() if k == 'target'}, 'buffer': 0, 'byteOffset': len(body), 'byteLength': len(raw)}); a.update(bufferView=len(views) - 1, count=len(x)); a.pop('byteOffset', 0); body += raw + b'\0' * (-len(raw) % 4)
    if 'min' in a: a.update(min=x.min(0).tolist(), max=x.max(0).tolist())
assert not g.get('images'); g['bufferViews'] = views; g['buffers'] = [dict(byteLength=len(body))]; js = json.dumps(g, separators=(',', ':')).encode(); js += b' ' * (-len(js) % 4)
open(OUT, 'wb').write(struct.pack('<4sII', b'glTF', 2, 28 + len(js) + len(body)) + struct.pack('<I4s', len(js), b'JSON') + js + struct.pack('<I4s', len(body), b'BIN\0') + bytes(body))
