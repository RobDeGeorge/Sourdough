#!/usr/bin/env python3
"""Takes a whole record in, after listen.py open and split.py: digest.py <work folder>
Says its key, its chords, its drum pattern, its sections and whether its tempo holds, and picks the bars that are enough to say all of it.
Writes digest.json and kept/<part>.wav, from which digest.mjs builds a song for the bench. For study: what comes out belongs to whoever made the record."""
import json, sys
from listen import *

w = Work(sys.argv[1])
sr = 48000
PRE = 0.025
parts = {p: wavfile.read(w.dir / 'parts' / f'{p}.wav')[1].astype('f8') for p in ('drums', 'bass', 'other', 'vocals')}
long = len(parts['drums'])


def rises(lo, hi):
    """Where something begins in a strip of the drums: every 5 ms, how much louder the next 25 ms get than the 30 ms before were."""
    f = ss.sosfilt(ss.butter(4, [lo, hi], 'band', fs=sr, output='sos'), parts['drums'].mean(1))
    e = np.sqrt((f[:len(f) // 240 * 240].reshape(-1, 240) ** 2).mean(1))
    after = np.array([e[i:len(e) - 5 + i] for i in range(5)]).max(0)
    before = np.r_[np.full(6, 0.0), np.array([e[i:len(e) - 5 + i] for i in range(6)]).min(0)][:len(after)]
    up = np.maximum(0, after - 1.6 * before)
    up[(up < np.roll(up, 1)) | (up < np.roll(up, -1))] = 0
    return up / (np.percentile(up[up > 0], 97) + 1e-9)


UP = {'kick': rises(35, 110), 'snare': rises(180, 1500), 'hat': rises(6000, 14000)}
when = (np.arange(len(UP['kick'])) * 240 + 240) / sr


def against(bpm, first):
    """How late the beats lie against the grid, in seconds, every eight bars."""
    q, out = 15 / bpm, []
    every = 8 * 16 * q
    for a in np.arange(0, long / sr - first - every / 2, every):
        i = (when >= first + a) & (when < first + a + every)
        v = sum(np.minimum(u[: len(when)][i], 1) ** 2 for u in (UP['kick'][:len(when)], UP['snare'][:len(when)]))
        if v.sum() > 8:
            out.append((a + every / 2, np.angle((v * np.exp(2j * np.pi * (when[i] - first) / q)).sum()) / (2 * np.pi) * q))
    return out


# A tempo a hair off adds up over a song, and a first beat may have been found a sixteenth beside the true one: the drums alone say it better.
bpm, first = w.info['bpm'], w.info['first']
def settle(bpm, first, moves):
    for _ in range(3):
        d = against(bpm, first)
        x, y = np.array([a for a, _ in d]), np.unwrap([b * 2 * np.pi * bpm / 15 for _, b in d]) / (2 * np.pi * bpm / 15)
        slope = np.median([(y[j] - y[i]) / (x[j] - x[i]) for i in range(len(x)) for j in range(i + 2, len(x))]) if moves and len(x) > 3 else 0
        bpm = bpm / (1 + slope)
        first += float(np.median(y - slope * x))
    d = [b for _, b in against(bpm, first)]
    return float(np.mean(np.abs(d))), bpm, first
# Machines are set to round numbers, so another one has to be clearly better.
stays, turned = settle(bpm, first, False), settle(bpm, first, True)
bpm, first = (turned if turned[0] < 0.6 * stays[0] and stays[0] > 0.006 else stays)[1:]
q = 15 / bpm
def pattern(first):
    out = {}
    for k, u in UP.items():
        s = np.round((when[:len(u)] - first) / q).astype(int)
        near = abs((when[:len(u)] - first) / q - s) * q < 0.03
        hit = np.zeros(max(s.max() + 1, 16))
        np.maximum.at(hit, np.maximum(s[near & (s >= 0)], 0), u[near & (s >= 0)])
        hit = (hit[:len(hit) // 16 * 16].reshape(-1, 16) > 0.3)
        out[k] = hit[hit.any(1)].mean(0) if hit.any() else np.zeros(16)
    return out
def sense(h):
    """Bars begin with a kick, and the snare answers on the second and fourth beat, or in slow ones on the third."""
    k, s = h['kick'], h['snare'] - 0.6 * h['kick']
    return 1.5 * k[0] + 0.3 * k[8] + max(s[4] + s[12], 1.6 * s[8]) - 0.6 * (s[0] + h['snare'][0] * 0.5) + 0.2 * h['hat'][::2].sum() / 8
def changes(first):
    """Parts come and go, and basses move, where a bar begins."""
    out = 0
    for p in ('drums', 'bass', 'other'):
        e = LOUD[p]
        i = ((first % (16 * q) + np.arange(1, int((long / sr - first) / (16 * q)) - 1) * 16 * q) / 0.05).astype(int)
        few = int(4 * q / 0.05)
        jump = [abs(e[k:k + few].mean() - e[k - few:k].mean()) for k in i if k + few < len(e) and k >= few]
        out += np.mean(np.sort(np.minimum(jump, 15))[-8:]) / 15
    return out / 3
LOUD = {p: 10 * np.log10(np.maximum((x[:len(x) // 2400 * 2400].mean(1).reshape(-1, 2400) ** 2).mean(1), 1e-5)) for p, x in parts.items()}
turns = {j: sense(pattern(first + j * q)) + 2.5 * changes(first + j * q) for j in range(16)}
best = max(turns, key=turns.get)
if turns[best] > turns[0] + 0.25:
    print({j: round(float(v), 2) for j, v in turns.items() if v > turns[best] - 0.8})
    first += best * q
    print(f'the first bar begins {best} sixteenths later than it was found')
first %= 16 * q
if first > 16 * q - 0.02: first -= 16 * q
if abs(bpm - w.info['bpm']) > 1e-4 or abs(first - w.info['first']) > 1e-4:
    print(f"tempo {w.info['bpm']} -> {bpm:.4f}, first bar {w.info['first']:.3f} -> {first:.3f} s")
w.info.update(bpm=round(bpm, 5), first=round(first, 5))
(w.dir / 'info.json').write_text(json.dumps(w.info))
w.step = 15 / w.info['bpm']
bar = w.step * 16
drift = [(a, b * 1000) for a, b in against(w.info['bpm'], w.info['first'])]
print('beats against the grid, ms, every 8 bars:', ' '.join(f'{d:+.0f}' for _, d in drift))
beat = {k: ''.join('#' if v > 0.6 else '+' if v > 0.25 else '.' for v in h) for k, h in pattern(w.info['first']).items()}

# Players begin before the beat: a record whose first bar starts late gets an empty piece in front, so that nothing is lost.
lead = 1 if w.info['first'] > 0.03 else 0
zero = w.info['first'] - lead * bar
n = int(np.ceil((long / sr - zero) / bar - 0.02))
at = lambda k: int(round((zero + k * bar) * sr))


def piece(x, a, b):
    y = np.zeros((b - a, x.shape[1]))
    lo, hi = max(a, 0), min(b, len(x))
    if hi > lo:
        y[lo - a:hi - a] = x[lo:hi]
    return y


# Key and chords.
def chroma(x, a, b):
    y = piece(x, a, b).mean(1)
    f = np.fft.rfftfreq(len(y), 1 / sr)
    s = abs(np.fft.rfft(y * np.hanning(len(y)))) ** 2
    m = (f > 55) & (f < 1700)
    c = np.bincount(np.round(key(f[m])).astype(int) % 12, s[m] / f[m], 12)
    return np.sqrt(c)

C = np.array([chroma(parts['other'], at(k), at(k + 1)) + 0.8 * chroma(parts['bass'], at(k), at(k + 1)) for k in range(n)])
MAJ = np.array([6.35, 2.23, 3.48, 2.33, 4.38, 4.09, 2.52, 5.19, 2.39, 3.66, 2.29, 2.88])
MIN = np.array([6.33, 2.68, 3.52, 5.38, 2.6, 3.53, 2.54, 4.75, 3.98, 2.69, 3.34, 3.17])
all_ = (C / (C.sum(1, keepdims=True) + 1e-9)).sum(0)
keys = sorted(((np.corrcoef(all_, np.roll(p, k))[0, 1], NAMES[k] + m) for p, m in ((MAJ, ''), (MIN, 'm')) for k in range(12)), reverse=True)
shapes = {NAMES[k] + s: np.roll(np.isin(np.arange(12), i).astype(float), k) for k in range(12) for s, i in (('', (0, 4, 7)), ('m', (0, 3, 7)))}
def chord(c):
    if c.sum() < 0.02 * C.sum(1).max():
        return '-'
    return max(shapes, key=lambda s: c @ shapes[s] / np.linalg.norm(c) / 1.73)
chords = [chord(c) for c in C]

# What plays where, in dB under its own loudest bars.
E = {p: np.array([10 * np.log10((piece(x, at(k), at(k + 1)) ** 2).mean() + 1e-10) for k in range(n)]) for p, x in parts.items()}
there = {p: e > np.percentile(e, 90) - (22 if p != 'vocals' else 26) for p, e in E.items()}
look = [''.join(c if there[p][k] else '.' for c, p in zip('DBOV', parts)) for k in range(n)]
sections = []
for k in range(0, n):
    if not sections or (k % 4 == 0 and look[k] != sections[-1][1]):
        sections.append([k, look[k], 0])
    sections[-1][2] += 1

# The bars that are enough. Each is compared with those at the same place of a loop of four.
edges = np.geomspace(35, 13000, 25)
def fits(x):
    L = []
    for k in range(n):
        f, _, Z = ss.stft(piece(x, at(k), at(k) + int(bar * sr)).mean(1), sr, nperseg=2048, noverlap=1024)
        P = abs(Z) ** 2
        L.append(10 * np.log10(np.array([P[(f >= lo) & (f < max(hi, lo + 24))].sum(0) for lo, hi in zip(edges, edges[1:])]) + 1e-8))
    top = max(v.max() for v in L)
    V = np.array([np.maximum(v, top - 45) for v in L])
    far = np.full((n, n), 60.0)
    for i in range(n):
        for j in range(i % 4, n, 4):
            far[i, j] = abs(V[i] - V[j]).mean()
    return far

kept = {}
(w.dir / 'kept').mkdir(exist_ok=True)
for p, x in parts.items():
    if p == 'vocals':
        use = [k for k in range(n) if there[p][k]]
        to = {k: k for k in use}
        off = 0.0
    else:
        play = [k for k in range(n) if E[p][k] > E[p].max() - 45]
        far, use, best = fits(x), [], np.full(n, 60.0)
        # One bar more each time, the one that helps most, until all are close.
        while len(use) < 0.6 * len(play) and (not use or np.mean(best[play]) > 1.3 or best[play].max() > 4):
            c = min((c for c in play if c not in use), key=lambda c: np.minimum(best[play], far[play, c]).sum())
            use.append(c)
            best = np.minimum(best, far[:, c])
        use.sort()
        to = {i: min(use, key=lambda k: (round(far[i, k], 3), abs(i - k))) for i in play}
        off = float(np.mean([far[i, to[i]] for i in play]))
    # Neighbours stay together: one stretch of the record, with a little before and after.
    runs = []
    for k in use:
        if runs and runs[-1][1] == k: runs[-1][1] = k + 1
        else: runs.append([k, k + 1])
    out, where, full = [], {}, 0
    for a, b in runs:
        lo, hi = at(a) - int(PRE * sr), at(b) + int(0.05 * sr)
        for k in range(a, b): where[k] = (full + at(k) - int(PRE * sr) - lo) / sr
        out.append(piece(x, lo, hi)); full += hi - lo
    y = np.concatenate(out) if out else np.zeros((sr, 2))
    # Voices and basses stand in the middle; a bass has nothing up there.
    rate_ = sr
    if p in ('vocals', 'bass'): y = np.repeat(y.mean(1, keepdims=True), 2, 1)
    if p == 'bass': y = ss.resample_poly(y, 1, 2, axis=0); rate_ = 24000
    wavfile.write(w.dir / 'kept' / f'{p}.wav', rate_, y.astype('f4'))
    kept[p] = dict(to={str(i): j for i, j in to.items()}, where={str(k): round(v, 5) for k, v in where.items()})
    print(f'{p:7s} {len(use):3d} of {len(to):3d} bars kept, {full / sr:4.0f} s, off by {off:.1f} dB on average')

bpm = w.info['bpm']
said = dict(bpm=bpm, bars=n, lead=lead, zero=zero, key=[k for _, k in keys[:3]], chords=chords, sections=sections, beat=beat, drift=[round(d, 1) for _, d in drift])
(w.dir / 'digest.json').write_text(json.dumps(dict(**said, kept=kept)))
print(f'{bpm} bpm, {n} bars, key {keys[0][1]} (or {keys[1][1]}, {keys[2][1]})')
print('chords  ', ' | '.join(' '.join(chords[k:k + 4]) for k in range(0, n, 4)))
for k, v in beat.items(): print(f'{k:6s} {v}')
print('sections', ', '.join(f'{a}+{l} {s}' for a, s, l in sections), ' (D drums, B bass, O the rest, V voice)')
