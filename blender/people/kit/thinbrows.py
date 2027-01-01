"""At the inner end of a brow single hairs stand out like dashes: python3 thinbrows.py <in.glb> <out.glb> leaves them out in the first
centimetre, and some of them in the next half; there the brow is only painted. The points stay, so nothing else has to be made again."""
import sys, json, struct, numpy as np
b = bytearray(open(sys.argv[1], 'rb').read()); n = struct.unpack('<I', b[12:16])[0]; j = json.loads(b[20:20 + n]); o = 28 + n
p = j['meshes'][0]['primitives'][0]; a = j['accessors'][p['attributes']['POSITION']]; v = j['bufferViews'][a['bufferView']]; at = v.get('byteOffset', 0) + a.get('byteOffset', 0); step = v.get('byteStride') or 12
X = np.stack([np.frombuffer(b, '<f4', 3, o + at + k * step) for k in range(a['count'])]); q = j['accessors'][p['indices']]; v = j['bufferViews'][q['bufferView']]; kind = {5123: '<u2', 5125: '<u4'}[q['componentType']]; at = o + v.get('byteOffset', 0) + q.get('byteOffset', 0)
I = np.frombuffer(b, kind, q['count'], at).reshape(-1, 3).copy(); card = np.arange(len(X)) // 6; assert (card[I] == card[I][:, :1]).all()
inner = np.array([np.abs(X[card == c, 0]).min() for c in range(card.max() + 1)]); go = (inner - inner.min() - .010) / .006; luck = np.random.default_rng(7).random(len(inner)); keep = go > luck
J = I[keep[card[I[:, 0]]]]; b[at:at + J.nbytes] = J.tobytes(); q['count'] = J.size; q.pop('min', None); q.pop('max', None)
t = json.dumps(j, separators=(',', ':')).encode(); t += b' ' * (n - len(t)); assert len(t) == n; b[20:20 + n] = t; open(sys.argv[2], 'wb').write(b); print(int(keep.sum()), 'of', len(keep), 'hairs stay')
