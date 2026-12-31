// A song: notes for sounds that are in the bench, and how they are mixed. It is worked out as it plays, a second at a time.
import { Desk } from './engine.js';

const within = (v, least, most) => typeof v === 'number' && v >= least && v <= most, or = (v, ...by) => v == null || within(v, ...by);

/** What is wrong with a song, in words; null if nothing is. The same is refused as in core/src/song.rs. */
export function faults(song, sounds) {
  if (!(song.bpm >= 20 && song.bpm <= 400) || !(song.bars >= 1 && song.bars <= 400)) return 'bpm (20 to 400) and bars (1 to 400) are needed';
  if (!or(song.push, 0, 8) || !(song.ride ?? [[0, 1]]).every((p, i, all) => within(p[1], 0, 4) && (!i || p[0] > all[i - 1][0]))) return 'push goes from 0 to 8, the ride from left to right and from 0 to 4';
  if (song.polish != null && !(Array.isArray(song.polish) && song.polish.length === 2 && song.polish.every(v => within(v, -12, 12)))) return 'polish is [lows, highs], each -12 to 12 dB';
  const moods = song.moods ?? [];
  if (!(Array.isArray(moods) && moods.length <= 4 && moods.every((m, i) => typeof m?.name === 'string' && m.name && moods.findIndex(o => o.name === m.name) === i && or(m.at, 0, 1) && or(m.rise, 0.05, 60)))) return 'at most 4 moods, each with a name of its own, at 0 to 1, rise 0.05 to 60';
  for (const t of song.tracks ?? []) {
    const lost = Object.entries(t.moods ?? {}).find(([name, p]) => !moods.some(m => m.name === name) || !Array.isArray(p) || p.length !== 2 || p[0] === p[1] || !p.every(v => within(v, 0, 1)));
    if (lost) return `"${t.sound}" follows the mood "${lost[0]}": it has to be one of the song's, with two different places from 0 to 1`;
    if (!or(t.level, -60, 24) || !or(t.under, 0, 1) || (t.ducks && !(within(t.ducks.long, 0.001, 10) && or(t.ducks.by, 0, 1) && or(t.ducks.from, 0, 2)))) return `level, under or ducks of "${t.sound}" is out of bounds`;
    if (!sounds[t.sound]) return `there is no sound "${t.sound}"`;
    const bad = t.notes.find(n => !(n.length >= 3 && n.length <= 5 && within(n[0], 0, 6400) && within(n[1], -96, 96) && within(n[2], 0, 2) && (n.length < 4 || within(n[3], 0.001, 6400)) && (n.length < 5 || (n[4] && typeof n[4] === 'object' && !Array.isArray(n[4])))));
    if (bad) return `a note of "${t.sound}" is not [step 0 to 6400, semitones -96 to 96, loudness 0 to 2, steps it lasts over 0, {knobs}]: ${JSON.stringify(bad)}`;
  }
  return song.tracks?.length ? null : 'it has no tracks';
}

/** Under the first are the lows of the polish, over the second its highs, Hz. */
const EDGES = [150, 3000];

const tidy = v => +(+v).toFixed(4);
/** As it lies in a file: notes from left to right, and only what says something. */
export function neatSong(s) {
  return {
    name: String(s.name || 'New song').slice(0, 60), ...(s.about && { about: String(s.about).slice(0, 600) }), bpm: tidy(s.bpm), bars: Math.round(s.bars), ...(s.push != null && { push: tidy(s.push) }), ...(s.ride && { ride: s.ride }), ...(s.polish?.some(v => v) && { polish: s.polish.map(tidy) }), ...(s.round && { round: true }), ...(s.moods?.length && { moods: s.moods.map(m => ({ name: String(m.name).slice(0, 24), at: tidy(m.at ?? 0), ...(m.rise != null && { rise: tidy(m.rise) }) })) }),
    tracks: (s.tracks ?? []).map(t => ({
      sound: t.sound, level: tidy(t.level ?? 0), under: tidy(t.under ?? 0), ...(t.ducks && { ducks: t.ducks }), ...(Object.keys(t.moods ?? {}).length && { moods: Object.fromEntries(Object.entries(t.moods).map(([k, p]) => [k, p.map(tidy)])) }),
      notes: [...t.notes].sort((a, b) => a[0] - b[0] || a[1] - b[1]).map(([at, semitones, loud, long, knobs]) => { const k = knobs && Object.keys(knobs).length ? knobs : null; return [tidy(at), tidy(semitones), tidy(loud), ...(long != null && (k || long !== 1) ? [tidy(long)] : k ? [1] : []), ...(k ? [k] : [])]; }),
    })),
  };
}

/** Plays a song from anywhere, round and round if asked, and takes a changed one while it plays. Places are samples, always a multiple of 32. */
export class Band {
  constructor(core, rate = 48000) { this.core = core; this.rate = rate; this.tracks = []; this.pos = 0; this.env = 0; this.low = [0, 0, 0, 0]; this.level = 1; this.loop = null; this.click = false; this.quiet = new Set(); this.moods = []; this.begun = false; }
  /** `sounds`: file to sound. What goes on being played by the same sound rings on. */
  load(song, sounds) {
    const wrong = faults(song, sounds);
    if (wrong) throw new Error(wrong);
    const { core, rate } = this, step = 60 / song.bpm / 4, old = this.tracks;
    if (this.step && step !== this.step) this.pos = this.#place(this.pos / rate / this.step, step);
    this.song = song; this.step = step; this.all = Math.round(song.bars * step * 16 * rate);
    this.moods = (song.moods ?? []).map(m => { const was = this.moods.find(o => o.name === m.name); return { name: m.name, now: was?.now ?? m.at ?? 0, to: was?.to ?? m.at ?? 0, by: 32 / rate / (m.rise ?? 2) }; });
    this.tracks = song.tracks.map(t => {
      const sound = sounds[t.sound], loops = core.value(sound, 'loops') > 0, todo = [], i = old.findIndex(o => o.sound === sound), gain = 10 ** ((t.level ?? 0) / 20);
      const it = i < 0 ? { desk: new Desk(core, rate, 11), sound, now: gain, held: false } : old.splice(i, 1)[0], { desk } = it;
      if (i < 0) desk.load(sound);
      desk.tempo(song.bpm);
      const own = new Set(); let hold = core.value(sound, 'hold');
      for (const [at, semitones, loud, long = 1, knobs = {}] of t.notes) {
        for (const k of Object.keys(knobs)) own.add(k);
        todo.push({ at: at * step, till: (at + long) * step, order: 1, short: !loops && (hold = knobs.hold ?? hold) <= 1, skip: () => { for (const [k, v] of Object.entries(knobs)) desk.turn(core.by[k].at, v); }, go: (late = 0) => { for (const [k, v] of Object.entries(knobs)) desk.turn(core.by[k].at, v); desk.start(semitones, loud); if (late) desk.skip(late); it.held = loops; } });
        if (loops) todo.push({ at: (at + long) * step, order: 0, go: () => { desk.stop(); it.held = false; } });
      }
      // A note that ends where the next begins stops before it, even if the sum of its steps came out a hair later: or it would silence the next.
      const key = d => d.order ? d.at : d.at - 1e-6;
      todo.sort((a, b) => key(a) - key(b) || a.order - b.order);
      const follows = Object.entries(t.moods ?? {}).map(([name, p]) => [this.moods.findIndex(m => m.name === name), ...p]);
      return Object.assign(it, { follows, there: this.#there(follows), todo, own, loops, gain, under: t.under ?? 0, next: this.#next(todo), peak: 0 });
    });
    old.forEach(o => o.desk.close());
    // A note that was being held and is there no more would hum for ever.
    for (const t of this.tracks) if (t.held && !this.#over(t)) { t.desk.stop(); t.held = false; }
    // What the others make room for: [seconds, how much, how long].
    this.hits = song.tracks.flatMap((t, nth) => t.ducks ? t.notes.filter(n => n[2] >= (t.ducks.from ?? 0)).map(n => [n[0] * step, t.ducks.by ?? n[2], t.ducks.long, nth]) : []);
  }
  /** How much there is of what follows these moods: the same as in core/src/song.rs. */
  #there(follows, at = 'now') { return follows.reduce((all, [i, from, to]) => all * Math.sin(Math.max(0, Math.min(1, (this.moods[i][at] - from) / (to - from))) * Math.PI / 2), 1); }
  /** Turns a mood, 0 to 1: it glides there, and is there at once before anything was played. False if there is none of that name. */
  mood(name, value) {
    const m = this.moods.find(m => m.name === name); if (!m) return false;
    m.to = Math.max(0, Math.min(1, value)); if (!this.begun) { m.now = m.to; for (const t of this.tracks) t.there = this.#there(t.follows); }
    return true;
  }
  #place(steps, step = this.step) { return 32 * Math.round(steps * step * this.rate / 32); }
  #next(todo) { const i = todo.findIndex(d => d.at * this.rate >= this.pos - 16); return i < 0 ? todo.length : i; }
  /** The long note that has begun before this place and still lasts. */
  #over(t) { const s = this.pos / this.rate; return t.todo.findLast(d => d.order && d.at < s - 16 / this.rate && d.till > s + 0.01); }
  #to(pos) {
    this.pos = pos;
    for (const t of this.tracks) {
      if (t.held) { t.desk.stop(); t.held = false; }
      // Knobs that notes have turned are as the sound has them, or the second round would differ from the first.
      for (const k of t.own) t.desk.turn(this.core.by[k].at, this.core.value(t.sound, k));
      t.next = this.#next(t.todo);
      const long = t.loops && this.#over(t); if (long) long.go(this.pos / this.rate - long.at);
    }
  }
  /** To a step of the song. */
  seek(step) { this.#to(this.#place(step)); }
  /** Round and round between two steps, or null. */
  round(from, to) { this.loop = from == null ? null : [from, to]; }
  hush() { for (const t of this.tracks) { t.desk.cut(); t.held = false; } this.env = 0; this.low.fill(0); }
  close() { this.tracks.forEach(t => t.desk.close()); this.tracks = []; }
  get over() { return !this.loop && this.pos >= this.all; }
  /** The next `n` samples; `at` is the step they begin with. */
  render(n) {
    const left = new Float32Array(n), right = new Float32Array(n), ends = this.loop?.map(s => this.#place(s)), at = this.pos / this.rate / this.step;
    for (const t of this.tracks) t.peak = 0;
    for (let i = 0; i < n;) {
      if (ends && this.pos >= ends[1]) this.#to(ends[0]);
      const m = ends ? Math.min(n - i, ends[1] - this.pos) : n - i;
      this.#part(left.subarray(i, i + m), right.subarray(i, i + m), m);
      i += m; this.pos += m;
    }
    return { left, right, at, peaks: this.tracks.map(t => t.peak) };
  }
  #part(left, right, n) {
    this.begun = true;
    // Where every track stands at the edge of each block of 32: moods glide.
    const blocks = Math.ceil(n / 32), there = this.tracks.map(t => { const a = new Float32Array(blocks + 1).fill(t.there); return a; });
    if (this.moods.length) for (let b = 1; b <= blocks; b++) { for (const m of this.moods) m.now += Math.max(-m.by, Math.min(m.by, m.to - m.now)); this.tracks.forEach((t, i) => { there[i][b] = t.there = this.#there(t.follows); }); }
    const { rate, song } = this, from = this.pos, duck = new Float32Array(n);
    for (const [t, much, long, whose] of this.hits) {
      const first = Math.round(t * rate);
      for (let i = Math.max(first, from), end = Math.min(first + rate * 0.6, from + n); i < end; i++) duck[i - from] = Math.max(duck[i - from], much * there[whose][Math.floor((i - from) / 32)] * Math.exp(-Math.max(0, (i - first) / rate - 0.03) / long));
    }
    this.tracks.forEach((t, nth) => {
      const goal = this.quiet.has(nth) ? 0 : t.gain;
      for (let at = 0; at < n; at += 32) {
        // Not heard, and not about to be: its short notes are not worked out. A long one is, or it would be missing when the mood comes.
        while (t.next < t.todo.length && t.todo[t.next].at * rate < from + at + 16) { const d = t.todo[t.next++]; if (d.short && t.follows.length && there[nth][at / 32] === 0 && there[nth][at / 32 + 1] === 0 && this.#there(t.follows, 'to') === 0) d.skip(); else d.go(); }
        const [l, r] = t.desk.render(32), was = t.now;
        t.now = Math.abs(goal - was) < 1e-4 ? goal : was + (goal - was) * 0.15;
        for (let i = at; i < Math.min(at + 32, n); i++) {
          const g = (was === goal ? goal : was + (t.now - was) * (i - at) / 32) * (1 - t.under * duck[i]) * (t.follows.length ? there[nth][at / 32] + (there[nth][at / 32 + 1] - there[nth][at / 32]) * (i - at) / 32 : 1);
          left[i] += l[i - at] * g; right[i] += r[i - at] * g;
          if (l[i - at] * g > t.peak) t.peak = l[i - at] * g;
        }
      }
    });
    const ride = song.ride ?? [[0, 1]], rideAt = b => { const i = ride.findIndex(p => p[0] > b); if (i < 0) return ride.at(-1)[1]; if (!i) return ride[0][1]; const [a, x] = ride[i - 1], [c, y] = ride[i]; return x + (y - x) * (b - a) / (c - a); };
    // The end of it: the lows and highs of the whole, glue, a soft ceiling, a fade.
    const tone = song.polish && song.polish.map(v => 10 ** (v / 20)), slow = EDGES.map(f => 1 - Math.exp(-2 * Math.PI * f / rate)), low = this.low;
    if (tone) [left, right].forEach((x, s) => { for (let i = 0; i < n; i++) {
      const v = x[i]; low[s] += (v - low[s]) * slow[0]; low[s + 2] += (v - low[s + 2]) * slow[1];
      x[i] = v + (tone[0] - 1) * low[s] + (tone[1] - 1) * (v - low[s + 2]);
    } });
    for (let i = 0; i < n; i++) {
      const at = from + i;
      if (at % 32 === 0) this.level = rideAt(at / rate / (this.step * 16));
      left[i] *= this.level; right[i] *= this.level;
      const now = Math.max(Math.abs(left[i]), Math.abs(right[i])); this.env += (now - this.env) * (now > this.env ? 0.004 : 0.00012);
      const g = (song.push ?? 1) * (this.env > 0.35 ? (this.env / 0.35) ** -0.4 : 1) * (this.loop ? 1 : Math.max(0, Math.min(1, (this.all - at) / (rate * 2.2))));
      left[i] = Math.tanh(left[i] * g) * 0.93; right[i] = Math.tanh(right[i] * g) * 0.93;
      if (this.click) {
        const beat = at / rate / this.step / 4, s = (beat - Math.floor(beat)) * this.step * 4;
        if (s < 0.05) { const c = 0.3 * Math.sin(2 * Math.PI * (Math.floor(beat) % 4 ? 1100 : 1700) * s) * Math.exp(-s * 90); left[i] += c; right[i] += c; }
      }
    }
  }
}

/** Yields { left, right, at, of } again and again. `sounds`: file to sound. A step is a sixteenth. */
export function* perform(core, song, sounds, rate = 48000) {
  const band = new Band(core, rate), CHUNK = 32 * Math.round(rate / 32);
  try {
    band.load(song, sounds);
    while (band.pos < band.all) { const from = band.pos, { left, right } = band.render(Math.min(CHUNK, band.all - from)); yield { left, right, at: from / rate, of: band.all / rate }; }
  } finally { band.close(); }
}
