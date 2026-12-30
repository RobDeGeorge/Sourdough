// A song: notes for sounds that are in the bench, and how they are mixed. It is worked out as it plays, a second at a time.
import { Desk } from './engine.js';

/** What is wrong with a song, in words; null if nothing is. */
export function faults(song, sounds) {
  if (!(song.bpm >= 20 && song.bpm <= 400) || !(song.bars >= 1 && song.bars <= 400)) return 'bpm (20 to 400) and bars (1 to 400) are needed';
  for (const t of song.tracks ?? []) {
    if (!sounds[t.sound]) return `there is no sound "${t.sound}"`;
    if (!t.notes.every(n => n.slice(0, 3).every(Number.isFinite))) return `a note of "${t.sound}" is not [step, semitones, loudness, steps it lasts, knobs]`;
  }
  return song.tracks?.length ? null : 'it has no tracks';
}

/** Yields { left, right, at, of } again and again. `sounds`: file to sound. A step is a sixteenth. */
export function* perform(core, song, sounds, rate = 48000) {
  const wrong = faults(song, sounds);
  if (wrong) throw new Error(wrong);
  const step = 60 / song.bpm / 4, bar = step * 16, all = Math.round(song.bars * bar * rate), CHUNK = 32 * Math.round(rate / 32);
  const tracks = song.tracks.map(t => {
    const sound = sounds[t.sound], desk = new Desk(core, rate, 11), loops = core.value(sound, 'loops') > 0, todo = [];
    desk.load(sound);
    for (const [at, semitones, loud, long = 1, knobs = {}] of t.notes) {
      todo.push({ at: at * step, order: 1, go: () => { for (const [k, v] of Object.entries(knobs)) desk.turn(core.by[k].at, v); desk.start(semitones, loud); } });
      if (loops) todo.push({ at: (at + long) * step, order: 0, go: () => desk.stop() });
    }
    todo.sort((a, b) => a.at - b.at || a.order - b.order);
    return { desk, todo, next: 0, gain: 10 ** ((t.level ?? 0) / 20), under: t.under ?? 0 };
  });
  // What the others make room for: [seconds, how much, how long].
  const hits = song.tracks.flatMap(t => t.ducks ? t.notes.filter(n => n[2] >= (t.ducks.from ?? 0)).map(n => [n[0] * step, t.ducks.by ?? n[2], t.ducks.long]) : []);
  const ride = song.ride ?? [[0, 1]], rideAt = b => { const i = ride.findIndex(p => p[0] > b); if (i < 0) return ride.at(-1)[1]; if (!i) return ride[0][1]; const [a, x] = ride[i - 1], [c, y] = ride[i]; return x + (y - x) * (b - a) / (c - a); };
  let env = 0, level = 1;
  try {
    for (let from = 0; from < all; from += CHUNK) {
      const n = Math.min(CHUNK, all - from), left = new Float32Array(n), right = new Float32Array(n), duck = new Float32Array(n);
      for (const [t, much, long] of hits) {
        const first = Math.round(t * rate);
        for (let i = Math.max(first, from), end = Math.min(first + rate * 0.6, from + n); i < end; i++) duck[i - from] = Math.max(duck[i - from], much * Math.exp(-Math.max(0, (i - first) / rate - 0.03) / long));
      }
      for (const t of tracks) for (let at = 0; at < n; at += 32) {
        while (t.next < t.todo.length && t.todo[t.next].at * rate < from + at + 16) t.todo[t.next++].go();
        const [l, r] = t.desk.render(32);
        for (let i = at; i < Math.min(at + 32, n); i++) { const g = t.gain * (1 - t.under * duck[i]); left[i] += l[i - at] * g; right[i] += r[i - at] * g; }
      }
      // The end of it: glue, a soft ceiling, a fade.
      for (let i = 0; i < n; i++) {
        const at = from + i;
        if (at % 32 === 0) level = rideAt(at / rate / bar);
        left[i] *= level; right[i] *= level;
        const now = Math.max(Math.abs(left[i]), Math.abs(right[i])); env += (now - env) * (now > env ? 0.004 : 0.00012);
        const g = (song.push ?? 1) * (env > 0.35 ? (env / 0.35) ** -0.4 : 1) * Math.min(1, (all - at) / (rate * 2.2));
        left[i] = Math.tanh(left[i] * g) * 0.93; right[i] = Math.tanh(right[i] * g) * 0.93;
      }
      yield { left, right, at: from / rate, of: all / rate };
    }
  } finally { tracks.forEach(t => t.desk.close()); }
}
