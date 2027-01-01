"""glb.py <hair.npz> <out.glb>: one piece of hair for the character page: one mesh, material PaintHair, no bones"""
import sys
NAME = 'Beard' if any(w in sys.argv[2].split('/')[-1] for w in ('beard', '-full')) else 'Hair'   # as OWN_HAIR in figure.rs asks for it
import sys, json, struct, numpy as np
d = np.load(sys.argv[1]); P, N, U, C, F = d['P'].astype('<f4'), d['N'].astype('<f4'), d['U'].astype('<f4'), d['C'], d['F']
N = (N / np.maximum(np.linalg.norm(N, axis=1, keepdims=True), 1e-9)).astype('<f4')
c = np.c_[np.clip((C if C.ndim == 2 else C[:, None]) * np.array((.115, .070, .045)), 0, 1), np.ones(len(C))]; c = np.round(c * 65535).astype('<u2'); I = F.astype('<u4' if len(P) > 65535 else '<u2').ravel()
g_ = d['G']; side = g_[:, 3] if g_.shape[1] == 4 else np.ones(len(g_)); g_ = g_[:, :3]; g_ = g_ - N * (g_ * N).sum(1, keepdims=True); g_ = np.c_[g_ / np.maximum(np.linalg.norm(g_, axis=1, keepdims=True), 1e-9), side].astype('<f4')
blob, views, acc = b'', [], []
for a, kind, comp, target in ((P, 'VEC3', 5126, 34962), (N, 'VEC3', 5126, 34962), (U, 'VEC2', 5126, 34962), (c, 'VEC4', 5123, 34962), (g_, 'VEC4', 5126, 34962), (I, 'SCALAR', 5125 if I.itemsize == 4 else 5123, 34963)):
    raw = a.tobytes(); views.append(dict(buffer=0, byteOffset=len(blob), byteLength=len(raw), target=target)); e = dict(bufferView=len(acc), componentType=comp, count=len(a), type=kind)
    if a is P: e |= dict(min=P.min(0).tolist(), max=P.max(0).tolist())
    if a is c: e['normalized'] = True
    acc.append(e); blob += raw + b'\0' * (-len(raw) % 4)
g = dict(asset=dict(version='2.0'), scene=0, scenes=[dict(nodes=[0])], nodes=[dict(name=NAME, mesh=0)], materials=[dict(name='PaintHair', pbrMetallicRoughness=dict(metallicFactor=0, roughnessFactor=.5), doubleSided=True)],
  meshes=[dict(name=NAME, primitives=[dict(attributes=dict(POSITION=0, NORMAL=1, TEXCOORD_0=2, COLOR_0=3, TANGENT=4), indices=5, material=0)])], buffers=[dict(byteLength=len(blob))], bufferViews=views, accessors=acc)
j = json.dumps(g, separators=(',', ':')).encode(); j += b' ' * (-len(j) % 4)
open(sys.argv[2], 'wb').write(struct.pack('<III', 0x46546C67, 2, 28 + len(j) + len(blob)) + struct.pack('<II', len(j), 0x4E4F534A) + j + struct.pack('<II', len(blob), 0x004E4942) + blob); print(sys.argv[2].split('/')[-1], len(F), 'triangles', P.min(0).round(3), P.max(0).round(3))
