"""together.py <out.npz> <a.npz> <b.npz> ...: several pieces of hair as one, all cut from the same kind of picture"""
import sys, numpy as np
D = [np.load(f) for f in sys.argv[2:]]; at = 0; F = []
for d in D: F.append(d['F'] + at); at += len(d['P'])
four = lambda g: g[:, :3]
np.savez(sys.argv[1], F=np.concatenate(F), G=np.concatenate([four(d['G']) for d in D]), **{k: np.concatenate([d[k] for d in D]) for k in ('P', 'N', 'U', 'C', 'on')}, **{k: D[0][k] for k in D[0].files if k.startswith('shadow')}); print(sys.argv[1].split('/')[-1], sum(len(f) for f in F), 'triangles')
