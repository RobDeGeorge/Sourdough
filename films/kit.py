"""What every film here is written with. films/<name>/film.py says `from kit import *`, makes a `Film`, and ends in `f.done()`:
shots go to reel.json (src/film.rs), music to score.json (sound/bench), and `make.py` in this folder cuts the two together.
"""
import json, math, random, sys
from pathlib import Path


def keys(v, n):
    """One value, or [second, ...] rows."""
    if v is None:
        return []
    v = list(v) if isinstance(v, tuple) else v
    if isinstance(v, (int, float)):
        return [[0, v]]
    if len(v) == n and not isinstance(v[0], (list, tuple)):
        return [[0, *v]]
    return [list(k) for k in v]


WIDE = dict(fov=1, roll=1, hour=1, shake=1, pace=1, beacon=1, exposure=1, colour=1, warmth=1, corners=1, fade=1, bars=1, eye=3, at=3, focus=2)


class Film:
    def __init__(self, where, area="island_cove", rate=24, bpm=60, size="1080x1920"):
        """Upright, for a phone, unless told otherwise. `fov` is up and down; from side to side an upright picture sees 9/16 of it."""
        self.size = size
        self.where = Path(where).resolve().parent
        self.area, self.rate, self.bpm = area, rate, bpm
        self.shots, self.cuts, self.tracks, self.ride, self.push = [], [], {}, None, 1.0
        self.now = 0.0
        self.level = -15.0

    # ---- pictures
    def shot(self, name, seconds, eye, at, hour=19, cut=True, gain=1.0, **k):
        s = dict(name=name, seconds=seconds, eye=keys(eye, 3), at=keys(at, 3), hour=keys(hour, 1))
        for key, v in k.items():
            s[key] = keys(v, WIDE[key]) if key in WIDE else v
        s["lamps"] = [{**l, "at": keys(l["at"], 3), "lumens": keys(l["lumens"], 1)} for l in s.get("lamps", [])]
        for r in s.get("robots", []):
            for key, n in (("stands", 4), ("left", 4), ("right", 4), ("looks", 4), ("off", 3), ("fire", 1)):
                if key in r:
                    r[key] = keys(r[key], n)
        for key in ("eye", "at", "hour", "fov", "roll", "exposure"):
            for row in s.get(key, []):
                row[:] = [round(float(x), 4) for x in row]
        self.shots.append(s)
        if cut:
            self.cut(name, 0, seconds, gain)
        return s

    def cut(self, name, a, b, gain=1.0):
        """This piece of a shot comes next in the film; its own sound this loud: a number, or [[second of the piece, times], ...]."""
        self.cuts.append(dict(shot=name, a=a, b=b, gain=gain))
        self.now += b - a

    def black(self, seconds):
        self.cuts.append(dict(shot=None, a=0, b=seconds, gain=0))
        self.now += seconds

    # ---- music
    def step(self, seconds):
        return seconds * self.bpm / 15.0

    def beat(self, n):
        """Seconds of so many beats."""
        return n * 60.0 / self.bpm

    def note(self, sound, at, tone=0, loud=0.8, long=None, level=0.0, under=0.0, ducks=None, track=None, **knobs):
        """`at` and `long` in seconds of the film; `level` in dB for the whole track."""
        t = self.tracks.setdefault((sound, track, level), dict(sound=sound, level=level, under=under, notes=[]))
        if ducks:
            t["ducks"] = ducks
        n = [round(self.step(at), 3), tone, round(loud, 3)]
        if long is not None or knobs:
            n.append(round(max(self.step(long if long is not None else 0.25), 0.01), 3))
        if knobs:
            n.append({k.replace("__", "."): v for k, v in knobs.items()})
        t["notes"].append(n)

    def chord(self, sound, at, tones, loud=0.7, long=None, spread=0.0, **k):
        for i, tone in enumerate(tones):
            self.note(sound, at + i * spread, tone, loud, long, **k)

    def done(self):
        print(f"{self.where.name}: {len(self.shots)} shots, {self.now:.2f} s")
        names = [s["name"] for s in self.shots]
        assert len(set(names)) == len(names), "two shots of one name"
        (self.where / "reel.json").write_text(json.dumps(dict(rate=self.rate, area=self.area, shots=self.shots)))
        for t in self.tracks.values():
            t["notes"].sort(key=lambda n: n[0])
        bars = max(1.0, (self.now + 2.5) * self.bpm / 240.0)
        if self.tracks:
            ride = self.ride or [[0, 1], [bars, 1]]
            song = dict(name=self.where.name, bpm=self.bpm, bars=round(bars, 3), push=self.push, ride=[[round(b, 4), v] for b, v in ride], tracks=list(self.tracks.values()))
            (self.where / "score.json").write_text(json.dumps(song))
        (self.where / "cuts.json").write_text(json.dumps(dict(rate=self.rate, size=self.size, level=self.level, music=getattr(self, "music", 1.0), cuts=self.cuts)))


def ease(t):
    t = min(max(t, 0.0), 1.0)
    return t * t * (3 - 2 * t)


def bounce(t0, x0, y0, z0, vx, vy, vz, floor, spin, until, lose=0.5, step=1 / 24):
    """Keys for a part that flies off, hops and rolls to rest: [t, x, y, z, a, b, c]."""
    out, t, p, v, r = [], t0, [x0, y0, z0], [vx, vy, vz], [0.0, 0.0, 0.0]
    dt = 1 / 240
    n = 0
    s = list(spin)
    while t < until:
        if n % int(step / dt) == 0:
            out.append([round(t, 4), *[round(c, 4) for c in p], *[round(c, 4) for c in r]])
        v[1] -= 9.8 * dt
        for i in range(3):
            p[i] += v[i] * dt
            r[i] += s[i] * dt
        if p[1] < floor:
            p[1] = floor
            v[1] = -v[1] * lose if v[1] < -0.5 else 0.0
            v[0] *= 0.7 if v[1] else 0.985
            v[2] *= 0.7 if v[1] else 0.985
            s = [c * (0.7 if v[1] else 0.985) for c in s]
        t += dt
        n += 1
    return out
