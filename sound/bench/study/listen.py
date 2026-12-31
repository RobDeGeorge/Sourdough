#!/usr/bin/env python3
"""Reads a record: its tempo, its sections, its notes and its drums. See README.md here.

  listen.py scan <folder>                 which songs repeat exactly enough to be read
  listen.py open <song> <work folder> [bpm] [first bar, s]   decodes it, finds tempo and first beat, says what plays in each bar
  listen.py fold <work> <from> <to> [bars of the loop] [picture.png]   lays repeats over one another: what changes (a voice) drops out
  listen.py notes <work> <from> <to> <loop> <low> <high> [steps per cell]   the strongest notes in every cell, as text
  listen.py hit <work> <kick|snare|tap|hat> <step,step> <seconds> <bars, as 1-7,20>   one drum, from many places laid exactly over one another
"""
import json, pathlib, subprocess, sys
import numpy as np
import scipy.signal as ss
from scipy.io import wavfile

NAMES = 'C C# D D# E F F# G G# A A# B'.split()
name = lambda k: NAMES[k % 12] + str(k // 12 - 1)
key = lambda hz: 69 + 12 * np.log2(np.maximum(hz, 1) / 440)


def decode(path, rate=44100, channels=1):
    raw = subprocess.run(['ffmpeg', '-v', 'error', '-i', str(path), '-ac', str(channels), '-ar', str(rate), '-f', 'f32le', '-'], capture_output=True, check=True).stdout
    x = np.frombuffer(raw, 'f4').astype('f8')
    return x.reshape(-1, channels) if channels > 1 else x


def onsets(x, sr, hop=256):
    """How much begins at every moment: low, and high."""
    f, _, z = ss.stft(x, sr, nperseg=1024, noverlap=1024 - hop, boundary=None)
    up = np.maximum(0, np.diff(np.log1p(300 * abs(z)), axis=1))
    return up[(f > 30) & (f < 150)].sum(0), up[(f > 1500) & (f < 10000)].sum(0), sr / hop


def tempo(x, sr):
    """Beats a minute, and how sharp that peak is. A machine keeps time over the whole song, so the whole song is asked at once."""
    low, high, rate = onsets(x, sr)
    on = low / (low.std() + 1e-9) + high / (high.std() + 1e-9)
    on = on - ss.medfilt(on, 201)
    n = 1 << 21
    F = abs(np.fft.rfft(on - on.mean(), n))
    at = lambda bpm: F[np.clip((bpm / 60 / rate * n).round().astype(int), 0, len(F) - 1)]
    b = np.arange(62, 180, 0.01)
    # The beat, its halves and quarters, and the bar.
    s = at(b) + at(b * 2) + 0.7 * at(b * 4) + 0.5 * at(b / 2)
    # People tap somewhere round here.
    s = s * np.exp(-0.5 * (np.log2(b / 105) / 0.9) ** 2)
    best = b[s.argmax()]
    return round(float(best), 2), float(s.max() / np.median(s))


def alike(x, sr, bpm):
    """How like the bars 2, 4 and 8 later every bar is, 0 to 1."""
    bar = 240 / bpm * sr
    f, t, z = ss.stft(x, sr, nperseg=4096, noverlap=2048, boundary=None)
    L = np.log1p(200 * abs(z[(f > 40) & (f < 5000)]))
    w = bar / 2048
    n = int(L.shape[1] / w) - 1
    if n < 24:
        return 0, 0
    V = np.array([L[:, (int(b * w) + np.arange(int(w)))].ravel() for b in range(n)])
    V -= V.mean(1)[:, None]
    V /= np.linalg.norm(V, axis=1)[:, None] + 1e-9
    C = V @ V.T
    d = {k: np.diag(C, k) for k in (2, 4, 8)}
    return float(np.mean([v.mean() for v in d.values()])), float(np.percentile(d[4], 90))


def scan(folder):
    rows = []
    for p in sorted(pathlib.Path(folder).glob('*.mp3')):
        try:
            x = decode(p, 22050)
            bpm, sharp = tempo(x, 22050)
            mean, best = alike(x, 22050, bpm)
            rows.append((mean + 0.6 * best + 0.004 * min(sharp, 60), mean, best, sharp, bpm, len(x) / 22050, p.stem))
        except Exception as e:
            print('not read:', p.stem, e, file=sys.stderr)
    for r in sorted(rows, reverse=True):
        print(f'{r[0]:.2f}  alike {r[1]:.2f}  best bars {r[2]:.2f}  steady {r[3]:5.0f}  {r[4]:6.2f} bpm  {r[5]:4.0f} s  {r[6]}')


def phase(x, sr, bpm):
    """Seconds to the first beat of a bar, as near as a drum's rise can say, and how strong each sixteenth is."""
    bar = 240 / bpm
    low, high, rate = onsets(x, sr, 64)
    t = (np.arange(len(low)) + 1) * 64 / sr + 512 / sr
    n = 1600
    lo, hi = (np.bincount(((t % bar) / bar * n).astype(int) % n, v, n) for v in (low, high))
    grid = np.arange(16) * n // 16
    both = lo / lo.max() + hi / hi.max()
    smooth = np.convolve(np.r_[both[-8:], both, both[:8]], np.hanning(9), 'same')[8:-8]
    off = max(range(n // 16), key=lambda o: np.sort(smooth[(grid + o) % n])[-6:].sum())
    six = [lo[(g + off - 12 + np.arange(25)) % n].sum() for g in grid]
    # A bar mostly begins with the kick, and has its snare on the second and fourth beat.
    hx = [hi[(g + off - 12 + np.arange(25)) % n].sum() for g in grid]
    first = max(range(0, 16, 2), key=lambda k: six[k] + 0.4 * six[(k + 8) % 16] - 0.5 * six[(k + 4) % 16] - 0.5 * six[(k + 12) % 16] + 0.5 * (hx[(k + 4) % 16] + hx[(k + 12) % 16]) / max(hx) * max(six))
    return (first + off * 16 / n) * bar / 16, np.roll(six, -first), np.roll(hx, -first)


BANDS = [('sub', 30, 65), ('bass', 65, 160), ('low mid', 160, 500), ('mid', 500, 2000), ('high', 2000, 6000), ('air', 6000, 14000)]


class Work:
    def __init__(self, folder):
        self.dir = pathlib.Path(folder)
        self.info = json.loads((self.dir / 'info.json').read_text())
        self.sr, x = wavfile.read(self.dir / 'record.wav')
        self.stereo = x.astype('f8')
        self.x = self.stereo.mean(1)
        self.step = 15 / self.info['bpm']

    def at(self, bar, step=0.0):
        """The sample where a step of a bar begins; bars count from 0."""
        return int(round((self.info['first'] + (bar * 16 + step) * self.step) * self.sr))

    def cut(self, bar, step, seconds):
        a, n = self.at(bar, step), int(seconds * self.sr)
        y = np.zeros(n)
        got = self.x[max(a, 0):max(a, 0) + n]
        y[:len(got)] = got
        return y

    def spectra(self, bars, step, steps, size=32768):
        n = int(steps * self.step * self.sr)
        w = np.hanning(n)
        return np.median([abs(np.fft.rfft(self.cut(b, step, steps * self.step)[:n] * w, size)) / w.sum() * 2 for b in bars], axis=0)


def open_(song, folder, bpm=None, first=None):
    d = pathlib.Path(folder)
    d.mkdir(parents=True, exist_ok=True)
    x = decode(song, 48000, 2)
    m = x.mean(1)
    if not bpm:
        bpm, sharp = tempo(m, 48000)
        # Machines are set to whole numbers.
        bpm = float(round(bpm)) if abs(bpm - round(bpm)) < 0.06 else bpm
    if first is None:
        first, low, high = phase(m, 48000, bpm)
        print('low beginnings by sixteenth ', (low / low.max() * 9).round().astype(int))
        print('high beginnings by sixteenth', (high / high.max() * 9).round().astype(int))
    wavfile.write(d / 'record.wav', 48000, x.astype('f4'))
    (d / 'info.json').write_text(json.dumps({'song': str(song), 'bpm': bpm, 'first': first}))
    w = Work(d)
    n = int((len(m) / 48000 - first) / (w.step * 16))
    print(f'{bpm} bpm, the first bar at {first:.3f} s, {n} bars, {len(m) / 48000:.0f} s')
    for nm, lo, hi in BANDS:
        y = ss.sosfilt(ss.butter(4, [lo, hi], 'band', fs=48000, output='sos'), m)
        e = np.array([10 * np.log10((y[w.at(b):w.at(b + 1)] ** 2).mean() + 1e-9) for b in range(n)])
        print(nm.rjust(8), ' '.join(''.join(str(int(np.clip((v - e.max()) / 3 + 9, 0, 9))) for v in e[k:k + 8]) for k in range(0, n, 8)))


def fold(w, a, b, loop=4, picture=None, low=28, high=100):
    import matplotlib
    matplotlib.use('Agg')
    import matplotlib.pyplot as plt
    cols, rows = loop * 64, []
    n = 8192
    f = np.fft.rfftfreq(n, 1 / w.sr)
    M = np.median([[abs(np.fft.rfft(np.r_[np.zeros(max(0, -(w.at(s, c / 4) - n // 2))), w.x[max(0, w.at(s, c / 4) - n // 2):max(0, w.at(s, c / 4) + n // 2)], np.zeros(n)][:n] * np.hanning(n))) / n * 4 for c in range(cols)] for s in range(a, b - loop + 1, loop)], axis=0).T
    half = max(1, loop // 2)
    fig, ax = plt.subplots(2 if loop > 1 else 1, 1, figsize=(22, 26 if loop > 1 else 13), squeeze=False)
    for i, q in enumerate(ax[:, 0]):
        q.pcolormesh(np.arange(cols) / 4, key(f), 20 * np.log10(M + 1e-6), vmin=-72, vmax=-24, cmap='magma', shading='nearest')
        q.set_xlim(i * half * 16, (i + 1) * half * 16)
        q.set_ylim(low, high)
        q.set_yticks(range(low, high), [name(k) for k in range(low, high)], fontsize=8)
        q.set_xticks(range(i * half * 16, (i + 1) * half * 16), [f'{k // 16}.{k % 16}' for k in range(i * half * 16, (i + 1) * half * 16)], fontsize=8)
        q.grid(alpha=0.22)
    plt.tight_layout()
    plt.savefig(picture, dpi=58)


def notes(w, a, b, loop, low, high, cell=2.0, top=4):
    """In every cell the strongest notes, each with its level in dB. A note that is only the overtone of a stronger one below is marked with an o."""
    starts = range(a, b - loop + 1, loop)
    f = np.fft.rfftfreq(32768, 1 / w.sr)
    k = key(f)
    use = np.where((k > low - 0.5) & (k < high + 0.5))[0]
    for c in np.arange(0, loop * 16, cell):
        M = w.spectra([s + int(c // 16) for s in starts], c % 16 + 0.1, max(cell, 1.6))
        peaks = [j for j in use if M[j] == M[max(0, j - 8):j + 9].max() and abs(k[j] - round(k[j])) < 0.42]
        peaks = sorted(peaks, key=lambda j: -M[j])[:top]
        say = []
        for j in peaks:
            over = any(abs(f[j] / f[i] - h) < 0.02 * h and M[i] > M[j] * 1.5 for i in peaks if i < j for h in (2, 3, 4, 5))
            say.append(f"{name(int(round(k[j])))}{'o' if over else ''}:{20 * np.log10(M[j] + 1e-9):.0f}")
        print(f'{int(c // 16)}.{c % 16:<4g}', ' '.join(say))


OWN = {'kick': (35, 150), 'tap': (140, 360), 'snare': (1200, 9000), 'hat': (6000, 14000)}


def hit(w, nm, steps, seconds, bars):
    """The same drum from many places, each slid (15 ms at most) until it lies on the others, compared only in the drum's own strip.
    Those that do not agree are left out. All are kept one after another in <name>.wav; drum.mjs takes the quieter ones as the truth,
    for whatever else plays at that moment can only add."""
    lo, hi = OWN.get(nm, (100, 8000))
    band = ss.butter(3, [lo, hi], 'band', fs=w.sr, output='sos')
    pad, most, n = int(0.03 * w.sr), int(0.015 * w.sr), int(seconds * w.sr)
    size = int(0.12 * w.sr)
    raw = [w.cut(b, s - (0.03 + 0.015) / w.step, seconds + 0.09) for b in bars for s in steps]
    own = [ss.sosfiltfilt(band, y) for y in raw]

    def lay(z, r):
        best = (-1, 0)
        for d in range(0, 2 * most + 1, 2):
            v = z[d:d + len(r)]
            c = float(v @ r / (np.linalg.norm(v) * np.linalg.norm(r) + 1e-9))
            best = max(best, (c, d))
        return best
    # The one the others agree with most is the measure, not simply the first.
    tries = range(0, len(own), max(1, len(own) // 8))
    lead = max(tries, key=lambda i: np.median([lay(z, own[i][most:most + pad + size])[0] for z in own]))
    r = own[lead][most:most + pad + size]
    for _ in range(2):
        laid = [lay(z, r) for z in own]
        limit = max(0.5, np.median([c for c, _ in laid]) - 0.1)
        keep = [i for i, (c, _) in enumerate(laid) if c >= limit]
        if len(keep) < 3:
            break
        r = np.mean([own[i][laid[i][1]:laid[i][1] + len(r)] / np.linalg.norm(own[i]) for i in keep], axis=0)
    print(f'{nm}: {len(keep)} of {len(own)} agree, middle {np.median([c for c, _ in laid]):.2f}')
    if len(keep) < 3:
        sys.exit('too few alike: other bars, or this drum is not the same every time')
    got = np.array([raw[i][laid[i][1]:laid[i][1] + n] for i in keep])
    wavfile.write(w.dir / f'{nm}.wav', w.sr, got.ravel().astype('f4'))
    (w.dir / f'{nm}.json').write_text(json.dumps({'hits': len(keep), 'length': n}))
    ts = (0, 15, 30, 40, 50, 70, 90, 120, 160, 220, 300)
    print('strip      dB, the quieter third, at ms:', *(f'{t:4d}' for t in ts))
    for lo, hi in ((30, 100), (100, 300), (300, 800), (800, 2000), (2000, 5000), (5000, 12000)):
        y = ss.sosfilt(ss.butter(3, [lo, hi], 'band', fs=w.sr, output='sos'), got, axis=1)
        e = [np.percentile(10 * np.log10((y[:, t * 48:t * 48 + 720] ** 2).mean(1) + 1e-9), 33) if t * 48 + 720 <= n else np.nan for t in ts]
        print(f'{lo}-{hi}'.ljust(40), *(f'{v:4.0f}' for v in e))


if __name__ == '__main__':
    a = sys.argv[1:]
    if len(a) < 2:
        sys.exit(__doc__)
    if a[0] == 'scan':
        scan(a[1])
    elif a[0] == 'open':
        open_(a[1], a[2], *(float(v) for v in a[3:5]))
    elif a[0] == 'fold':
        fold(Work(a[1]), int(a[2]), int(a[3]), int(a[4]), a[5], *(int(v) for v in a[6:8]))
    elif a[0] == 'notes':
        notes(Work(a[1]), *(int(v) for v in a[2:7]), *(float(v) for v in a[7:8]))
    elif a[0] == 'hit':
        hit(Work(a[1]), a[2], [float(v) for v in a[3].split(',')], float(a[4]), [b for v in a[5].split(',') for b in (range(int(v.split('-')[0]), int(v.split('-')[1]) + 1) if '-' in v else [int(v)])])
