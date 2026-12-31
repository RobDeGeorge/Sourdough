// How a song comes out, for who cannot hear it: how loud, how the lows and highs lie, and which track carries it, part by part.
import { Band } from './web/song.js';

const db = v => +(20 * Math.log10(Math.max(v, 1e-6))).toFixed(1);

/** `story`: [bar, { mood: 0 to 1 }], from left to right, or nothing: as the song starts. Gives { left, right, rate } too if `keep`. */
export function heard(core, song, sounds, { story = [], every = 4, from = 0, to = song.bars, keep = false } = {}) {
  const band = new Band(core), parts = [], out = [];
  try {
    band.load(song, sounds); band.seek(from * 16);
    const bar = 240 / song.bpm * band.rate, last = Math.min(song.bars, to), turns = [...story];
    const slow = [150, 3000].map(f => 1 - Math.exp(-2 * Math.PI * f / band.rate)), low = [0, 0];
    let now = null;
    for (let at = from; at < last - 1e-9; at++) {
      while (turns.length && turns[0][0] <= at) for (const [name, v] of Object.entries(turns.shift()[1])) if (!band.mood(name, v)) throw new Error(`the song has no mood "${name}"`);
      if (!now || (at - from) % every === 0) parts.push(now = { bar: at + 1, e: 0, l: 0, h: 0, n: 0, top: 0, tracks: song.tracks.map(() => 0), moods: Object.fromEntries(band.moods.map(m => [m.name, m.to])) });
      const p = band.render(Math.max(32, 32 * Math.round(((at + 1) * bar - band.pos) / 32)));
      p.peaks.forEach((v, i) => { now.tracks[i] = Math.max(now.tracks[i], v); });
      for (let i = 0; i < p.left.length; i++) {
        const v = (p.left[i] + p.right[i]) / 2; low[0] += (v - low[0]) * slow[0]; low[1] += (v - low[1]) * slow[1];
        now.e += (p.left[i] ** 2 + p.right[i] ** 2) / 2; now.l += low[0] ** 2; now.h += (v - low[1]) ** 2; now.n++;
        now.top = Math.max(now.top, Math.abs(p.left[i]), Math.abs(p.right[i]));
      }
      if (keep) out.push(p);
    }
  } finally { band.close(); }
  const said = parts.map(p => ({
    bar: p.bar, ...(Object.keys(p.moods).length && { moods: p.moods }), loud_db: db(Math.sqrt(p.e / p.n)), top_db: db(p.top), lows_db: db(Math.sqrt(p.l / p.n)), highs_db: db(Math.sqrt(p.h / p.n)),
    tracks: song.tracks.map((t, i) => [t.sound, db(p.tracks[i])]).filter(t => t[1] > -60).sort((a, b) => b[1] - a[1]).map(([s, v]) => `${s} ${v}`).join(', '),
  }));
  if (!keep) return { parts: said };
  const n = out.reduce((s, p) => s + p.left.length, 0), left = new Float32Array(n), right = new Float32Array(n);
  let i = 0; for (const p of out) { left.set(p.left, i); right.set(p.right, i); i += p.left.length; }
  return { parts: said, left, right, rate: 48000 };
}
