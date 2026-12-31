// How fast a recording goes, and where its first beat lies.

/** `{ bpm, first, sure }`: beats a minute, the first beat in seconds, and how plain it was, 0 to 1. A voice alone seldom says it plainly. */
export function tempoOf({ rate, left, right = left }) {
  const hop = Math.round(rate / 100), n = Math.floor(left.length / hop) - 1, per = rate / hop;
  if (n < per * 4) return { bpm: 120, first: 0, sure: 0 };
  // How much louder it gets every hundredth of a second: all of it, and what is low.
  const all = new Float32Array(n), low = new Float32Array(n), soft = 1 - Math.exp(-2 * Math.PI * 150 / rate);
  let was = 0, deep = 0;
  for (let i = 0; i < n; i++) {
    let a = 0, b = 0;
    for (let j = i * hop; j < (i + 1) * hop; j++) { const x = left[j] + right[j], d = x - 0.9 * was; was = x; deep += (x - deep) * soft; a += d * d; b += deep * deep; }
    all[i] = a; low[i] = b;
  }
  const rises = x => { const top = x.reduce((m, v) => Math.max(m, v), 0) * 1e-4 + 1e-9, l = x.map(v => Math.log(v + top)), out = l.map((v, i) => Math.max(0, v - (l[i - 2] ?? v))), mean = out.reduce((s, v) => s + v, 0) / n; return out.map(v => v - mean); };
  const flux = rises(all), deepFlux = rises(low); for (let i = 0; i < n; i++) flux[i] += deepFlux[i];
  /** How much of it comes round `f` times a second, and when. */
  const comes = (f, x = flux) => { const c = Math.cos(2 * Math.PI * f / per), s = Math.sin(2 * Math.PI * f / per); let re = 1, im = 0, a = 0, b = 0; for (let i = 0; i < x.length; i++) { a += x[i] * re; b += x[i] * im; const t = re * c - im * s; im = re * s + im * c; re = t; } return [a, b]; };
  const much = (f, x) => Math.hypot(...comes(f, x));
  const fits = (bpm, x) => { const f = bpm / 60; return much(f, x) + much(2 * f, x) + 0.7 * much(4 * f, x) + 0.35 * much(f / 2, x); };
  const usual = bpm => Math.exp(-0.5 * (Math.log2(bpm / 112) / 0.55) ** 2);
  // Roughly from a minute out of the middle, then ever finer from all of it.
  const some = Math.min(n, Math.round(per * 60)), mid = flux.subarray((n - some) >> 1, ((n - some) >> 1) + some), step = 60 / (some / per) / 3, tries = [];
  for (let b = 60; b <= 190; b += step) tries.push([b, fits(b, mid) * usual(b)]);
  tries.sort((a, b) => b[1] - a[1]);
  let bpm = tries[0][0];
  for (let by = step / 2; by > 0.002; by /= 2) bpm = [bpm - by, bpm, bpm + by].map(b => [b, fits(b)]).sort((a, b) => b[1] - a[1])[0][0];
  const other = tries.find(t => Math.abs(Math.log2(t[0] / bpm) - Math.round(Math.log2(t[0] / bpm))) > 0.05);
  // Most music that keeps a tempo keeps a whole one: as near as the recording is long enough to tell.
  const whole = Math.round(bpm); if (Math.abs(bpm - whole) < Math.max(0.03, 6 / (n / per))) bpm = whole; else bpm = +bpm.toFixed(2);
  // Where in the beat the most strikes, all beats laid over each other; what is low counts most, for that is the kick.
  const beat = 60 / bpm * per, slots = Math.round(beat), pile = new Float32Array(slots);
  for (let i = 0; i < n; i++) { const p = i / beat % 1 * slots, k = Math.floor(p), part = p - k, v = flux[i] + 2 * deepFlux[i]; pile[k % slots] += v * (1 - part); pile[(k + 1) % slots] += v * part; }
  const at = pile.reduce((m, v, i) => v > pile[m] ? i : m, 0), [x, y, z] = [pile[(at + slots - 1) % slots], pile[at], pile[(at + 1) % slots]];
  let first = (at + 0.5 * (x - z) / ((x - 2 * y + z) || 1)) / slots * beat;
  // The first beat with sound on it: silence before it is left out.
  const loudest = all.reduce((m, v) => Math.max(m, v), 0), begins = all.findIndex(v => v > loudest * 1e-3);
  while (first < begins - 4) first += beat;
  first /= per;
  return { bpm, first: +Math.max(0, first).toFixed(3), sure: +Math.max(0, Math.min(1, 1 - (other?.[1] ?? 0) / tries[0][1])).toFixed(2) };
}
