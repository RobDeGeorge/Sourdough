#!/usr/bin/env python3
"""How near a digested song (mine.wav) is to its record, bar by bar: beside.py <work folder>"""
from listen import *
import sys
d = pathlib.Path(sys.argv[1]); g = json.loads((d / 'digest.json').read_text())
a, b = (wavfile.read(d / f)[1].astype('f8') for f in ('record.wav', 'mine.wav'))
b = b / (abs(b).max() if abs(b).max() > 2 else 1)
z, bar = int(round(g['zero'] * 48000)), 240 / g['bpm'] * 48000
edges = np.geomspace(35, 13000, 25)
def look(x):
    f, _, Z = ss.stft(x.mean(1), 48000, nperseg=2048, noverlap=1024); P = abs(Z) ** 2
    return 10 * np.log10(np.array([P[(f >= lo) & (f < max(hi, lo + 24))].sum(0) for lo, hi in zip(edges, edges[1:])]) + 1e-8)
rows = []
for k in range(g['bars']):
    i, j = int(k * bar), int((k + 1) * bar)
    if z + i < 0 or z + j > len(a) or j > len(b): continue
    p, q = look(a[z + i:z + j]), look(b[i:j])
    if p.max() < -40: continue
    top = max(p.max(), q.max()); rows.append((k, 10 * np.log10((b[i:j] ** 2).mean() / (a[z + i:z + j] ** 2).mean() + 1e-9), p, q))
lift = np.median([r[1] for r in rows]); off = []
for k, l, p, q in rows:
    q = q - lift; top = p.max(); off.append((abs(np.maximum(p, top - 40) - np.maximum(q, top - 40)).mean(), k, l - lift))
v = np.array([o[0] for o in off])
print(f'off by {v.mean():.1f} dB on average over {len(v)} bars, nine of ten under {np.percentile(v, 90):.1f}; worst', [(k, round(o, 1), round(l, 1)) for o, k, l in sorted(off, reverse=True)[:4]])
m = min(len(a) - max(z, 0), len(b)); x, y = a[max(z, 0):max(z, 0) + m].mean(1), b[max(-z, 0):max(-z, 0) + m].mean(1); m = min(len(x), len(y)); c = np.fft.irfft(np.fft.rfft(x[:m]) * np.conj(np.fft.rfft(y[:m]))); s = int(c.argmax()); print('lies', round((s if s < m / 2 else s - m) / 48, 1), 'ms beside the record')
