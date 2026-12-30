"""Closes the opening between the lips of page/<head>.glb with a narrow strip hung on the points already there, so that nothing behind
them shows when a slider parts them. No new points, only triangles: every tie stays. python3 lipseal.py in.glb out.glb"""
import json, struct, sys, numpy as np
F, OUT = sys.argv[1:3]; d = open(F, 'rb').read(); n = struct.unpack('<I', d[12:16])[0]; g = json.loads(d[20:20 + n]); o = 28 + n; T = {5126: '<f4', 5123: '<u2', 5125: '<u4'}
def view(i):
    a = g['accessors'][i]; v = g['bufferViews'][a['bufferView']]; w = {'SCALAR': 1, 'VEC3': 3}[a['type']]; t = np.dtype(T[a['componentType']]); return np.ndarray((a['count'], w), t, d, o + v.get('byteOffset', 0) + a.get('byteOffset', 0), (v.get('byteStride', w * t.itemsize), t.itemsize))
pr = g['meshes'][next(q for q in g['nodes'] if q['name'] == 'Head')['mesh']]['primitives'][0]; P = view(pr['attributes']['POSITION']).astype(float); I = view(pr['indices']).astype(int).reshape(-1, 3)
_, first, k = np.unique(P.round(5), axis=0, return_index=True, return_inverse=True); k = k.ravel(); t = k[I]; E = np.concatenate([t[:, [0, 1]], t[:, [1, 2]], t[:, [2, 0]]]); S = set(map(tuple, E.tolist())); nx = {a: b for a, b in E.tolist() if (b, a) not in S}
at = {a: P[first[a]] for a in nx}; start = min((a for a in nx if abs(at[a][0]) < .06 and 1.50 < at[a][1] < 1.57 and at[a][2] < -.05), key=lambda a: at[a][0]); loop = [start]   # a corner of the mouth
while nx[loop[-1]] != start: loop.append(nx[loop[-1]]); assert len(loop) < 400
left = max(range(len(loop)), key=lambda i: at[loop[i]][0]); A, B = loop[:left + 1], [loop[0]] + loop[:left - 1:-1]; new = []; i = j = 0
while i < len(A) - 1 or j < len(B) - 1:   # both lips from corner to corner, the nearer point next
    if j == len(B) - 1 or (i < len(A) - 1 and at[A[i + 1]][0] <= at[B[j + 1]][0]): new.append((A[i], B[j], A[i + 1])); i += 1
    else: new.append((A[i], B[j], B[j + 1])); j += 1
new = np.array([first[list(q)] for q in new if len(set(q)) == 3]); c = np.cross(P[new[:, 1]] - P[new[:, 0]], P[new[:, 2]] - P[new[:, 0]]); new = new if c[:, 2].sum() < 0 else new[:, ::-1]   # looks ahead, along -z
a = g['accessors'][pr['indices']]; raw = np.concatenate([I, new]).astype(T[a['componentType']]).tobytes(); body = bytearray(d[o:o + g['buffers'][0]['byteLength']]); body += b'\0' * (-len(body) % 4); s = len(body); body += raw + b'\0' * (-len(raw) % 4)
g['bufferViews'].append(dict(buffer=0, byteLength=len(raw), byteOffset=s, target=34963)); g['accessors'].append(dict(bufferView=len(g['bufferViews']) - 1, componentType=a['componentType'], count=len(raw) // np.dtype(T[a['componentType']]).itemsize, type='SCALAR')); pr['indices'] = len(g['accessors']) - 1; g['buffers'][0]['byteLength'] = len(body)
js = json.dumps(g, separators=(',', ':')).encode(); js += b' ' * (-len(js) % 4); open(OUT, 'wb').write(struct.pack('<4sII', b'glTF', 2, 28 + len(js) + len(body)) + struct.pack('<I4s', len(js), b'JSON') + js + struct.pack('<I4s', len(body), b'BIN\0') + bytes(body)); print('SEALED', F.split('/')[-1], 'loop', len(loop), 'triangles', len(new))
