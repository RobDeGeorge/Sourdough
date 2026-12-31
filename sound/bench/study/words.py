#!/usr/bin/env python3
"""Which few bars say the whole song: words.py <work folder> <part> <from> <to> <how many> [loop, 4].
Every bar is put in the place of others at the same spot of the loop, and the ones that stand in best are kept. Writes words_<part>.json: bar -> the bar that stands in for it."""
import json, sys
from listen import *

w, part, a, b, many = Work(sys.argv[1]), sys.argv[2], *map(int, sys.argv[3:6])
loop = int(sys.argv[6]) if len(sys.argv) > 6 else 4
x = wavfile.read(w.dir / 'parts' / f'{part}.wav')[1].astype('f8').mean(1)
edges = np.geomspace(35, 13000, 25)
def look(k):
    f, t, Z = ss.stft(x[w.at(k):w.at(k) + w.at(5) - w.at(4)], 48000, nperseg=2048, noverlap=1024)
    P = abs(Z) ** 2
    return 10 * np.log10(np.array([P[(f >= lo) & (f < max(hi, lo + 24))].sum(0) for lo, hi in zip(edges, edges[1:])]) + 1e-8)
L = {k: look(k) for k in range(a, b)}
top = max(v.max() for v in L.values())
L = {k: np.maximum(v, top - 45) for k, v in L.items()}
far = {(i, j): abs(L[i] - L[j]).mean() if (i - j) % loop == 0 else 60 for i in L for j in L}
kept = []
for _ in range(many):
    kept.append(min(L, key=lambda c: sum(min([far[i, c]] + [far[i, k] for k in kept]) for i in L)))
to = {i: min(kept, key=lambda k: far[i, k]) for i in L}
(w.dir / f'words_{part}.json').write_text(json.dumps(to))
print(part, 'kept', sorted(kept), 'off by', round(float(np.mean([far[i, to[i]] for i in L])), 1), 'dB on average, at worst', [(i, to[i], round(float(far[i, to[i]]), 1)) for i in sorted(L, key=lambda i: -far[i, to[i]])[:4]])
