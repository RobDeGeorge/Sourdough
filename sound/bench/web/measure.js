// What a sound is like, in numbers: for the pictures on the page, for the MCP tools (which cannot hear), and for tuning towards a reference.

const waves = new Map();
function tables(n) {
  if (!waves.has(n)) {
    const cos = new Float64Array(n / 2), sin = new Float64Array(n / 2), window = new Float64Array(n);
    for (let i = 0; i < n / 2; i++) { cos[i] = Math.cos(2 * Math.PI * i / n); sin[i] = Math.sin(2 * Math.PI * i / n); }
    for (let i = 0; i < n; i++) window[i] = 0.5 - 0.5 * Math.cos(2 * Math.PI * i / n);
    waves.set(n, { cos, sin, window });
  }
  return waves.get(n);
}

function fft(re, im) {
  const n = re.length, { cos, sin } = tables(n);
  for (let i = 1, j = 0; i < n; i++) {
    let bit = n >> 1;
    for (; j & bit; bit >>= 1) j ^= bit;
    j ^= bit;
    if (i < j) { [re[i], re[j]] = [re[j], re[i]]; [im[i], im[j]] = [im[j], im[i]]; }
  }
  for (let len = 2; len <= n; len <<= 1) {
    const step = n / len, half = len / 2;
    for (let i = 0; i < n; i += len) for (let k = 0; k < half; k++) {
      const c = cos[k * step], s = sin[k * step], a = i + k, b = a + half;
      const x = re[b] * c + im[b] * s, y = im[b] * c - re[b] * s;
      re[b] = re[a] - x; im[b] = im[a] - y; re[a] += x; im[a] += y;
    }
  }
}

/** Power in each bin (so that they add up to the mean square) of `n` samples from `from` on. */
export function spectrum(x, from, n) {
  const re = new Float64Array(n), im = new Float64Array(n), { window } = tables(n), out = new Float64Array(n / 2);
  for (let i = 0; i < n; i++) re[i] = (x[from + i] ?? 0) * window[i];
  fft(re, im);
  // A Hann window lets three eighths of the power through.
  for (let i = 1; i < n / 2; i++) out[i] = (re[i] ** 2 + im[i] ** 2) * 2 / (n * n * 0.375);
  return out;
}

export const mono = a => a.right ? a.left.map((v, i) => (v + a.right[i]) / 2) : a.left;
const dB = p => p > 1e-12 ? 10 * Math.log10(p) : -120;

/** Loudness in strips evenly spread by ear, moment by moment, in dB. */
export function picture(x, rate, { strips = 48, low = 40, high = 18000, hop = 0.01, size = 2048 } = {}) {
  const top = Math.min(high, rate * 0.47), edge = i => low * (top / low) ** (i / strips);
  const step = Math.max(1, Math.round(hop * rate)), frames = Math.max(1, Math.ceil(x.length / step));
  const out = new Float32Array(frames * strips), wide = rate / size;
  for (let f = 0; f < frames; f++) {
    const s = spectrum(x, f * step - size / 2, size);
    for (let b = 0; b < strips; b++) {
      // Strips narrower than a bin take their share of it.
      const from = edge(b) / wide, till = edge(b + 1) / wide;
      let p = 0;
      for (let i = Math.floor(from); i <= Math.min(till, s.length - 1); i++) p += s[i] * Math.max(0, Math.min(till, i + 1) - Math.max(from, i));
      out[f * strips + b] = dB(p);
    }
  }
  return { frames, strips, hop: step / rate, low, high: top, levels: out, edge };
}

function pitchOf(x, rate) {
  // YIN, from 40 Hz to 2.5 kHz, on what is loudest.
  const n = 2048, least = Math.floor(rate / 2500), most = Math.floor(rate / 40);
  if (x.length < n + most) return null;
  let best = 0, loud = -1;
  for (let at = 0; at + n + most < x.length; at += n / 2) {
    let e = 0;
    for (let i = 0; i < n; i += 4) e += x[at + i] ** 2;
    if (e > loud) { loud = e; best = at; }
  }
  if (loud < 1e-6) return null;
  const d = new Float64Array(most + 1);
  let sum = 0;
  for (let t = 1; t <= most; t++) {
    let v = 0;
    for (let i = 0; i < n; i += 2) v += (x[best + i] - x[best + i + t]) ** 2;
    sum += v;
    d[t] = v * t / (sum || 1);
  }
  let t = least;
  while (t < most && !(d[t] < 0.18 && d[t] <= d[t + 1])) t++;
  if (t >= most) return null;
  const [a, b, c] = [d[t - 1], d[t], d[t + 1]], off = (a - c) / (2 * (a - 2 * b + c) || 1);
  return { hz: rate / (t + off), sure: 1 - b };
}

const NOTES = ['C', 'C♯', 'D', 'D♯', 'E', 'F', 'F♯', 'G', 'G♯', 'A', 'A♯', 'B'];
export function note(hz) {
  const n = 69 + 12 * Math.log2(hz / 440), near = Math.round(n);
  return { name: NOTES[((near % 12) + 12) % 12] + (Math.floor(near / 12) - 1), cents: Math.round((n - near) * 100), hz: 440 * 2 ** ((near - 69) / 12) };
}

const PARTS = [['rumble', 20, 80], ['bass', 80, 250], ['low middle', 250, 800], ['middle', 800, 2500], ['presence', 2500, 6000], ['air', 6000, 18000]];

/** Everything worth knowing about a sound `{rate, left, right?}`. */
export function measure(a) {
  const x = mono(a), { rate } = a;
  let peak = 0, square = 0;
  for (const v of x) { peak = Math.max(peak, Math.abs(v)); square += v * v; }
  let loudPeak = peak;
  if (a.right) for (let i = 0; i < x.length; i++) loudPeak = Math.max(loudPeak, Math.abs(a.left[i]), Math.abs(a.right[i]));
  const hop = Math.round(rate * 0.005), env = [];
  for (let i = 0; i < x.length; i += hop) {
    let e = 0;
    for (let j = i; j < Math.min(x.length, i + hop); j++) e += x[j] ** 2;
    env.push(Math.sqrt(e / hop));
  }
  const top = Math.max(...env, 1e-9), begins = env.findIndex(v => v > top * 0.02), crest = env.indexOf(top);
  const reaches = env.findIndex(v => v > top * 0.9);
  let ends = env.length - 1;
  while (ends > begins && env[ends] < top * 0.01) ends--;
  let half = crest;
  while (half < env.length - 1 && env[half] > top * 0.1) half++;
  const pic = picture(x, rate), power = new Float64Array(pic.strips);
  for (let f = 0; f < pic.frames; f++) for (let b = 0; b < pic.strips; b++) power[b] += 10 ** (pic.levels[f * pic.strips + b] / 10) / pic.frames;
  const all = power.reduce((s, v) => s + v, 0) || 1e-12;
  let centre = 0;
  power.forEach((p, b) => { centre += p / all * Math.log2(Math.sqrt(pic.edge(b) * pic.edge(b + 1))); });
  const parts = Object.fromEntries(PARTS.map(([name, lo, hi]) => {
    let p = 0;
    power.forEach((v, b) => { const m = Math.sqrt(pic.edge(b) * pic.edge(b + 1)); if (m >= lo && m < hi) p += v; });
    return [name, +Math.max(-99, dB(p / all)).toFixed(1)];
  }));
  const p = pitchOf(x, rate);
  return {
    seconds: +((ends - begins + 1) * 0.005).toFixed(3), begins: +(Math.max(0, begins) * 0.005).toFixed(3),
    attack: +(Math.max(0, reaches - begins) * 0.005).toFixed(3), to_a_tenth: +((half - crest) * 0.005).toFixed(3),
    peak_db: +(20 * Math.log10(loudPeak || 1e-6)).toFixed(1), loud_db: +dB(square / Math.max(1, (ends - begins + 1) * hop)).toFixed(1),
    centre_hz: Math.round(2 ** centre), parts,
    pitch: p && { hz: +p.hz.toFixed(1), note: note(p.hz).name, cents: note(p.hz).cents, sure: +p.sure.toFixed(2) },
    env: env.map(v => +v.toFixed(5)), picture: pic,
  };
}

/** Cut to where something is heard, at most so long, and brought to one loudness: only then can two sounds be laid side by side. */
export function level(a, longest = 4) {
  const x = mono(a);
  let peak = 0;
  for (const v of x) peak = Math.max(peak, Math.abs(v));
  let from = x.findIndex(v => Math.abs(v) > peak * 0.02), till = x.length;
  while (till > from && Math.abs(x[till - 1]) < peak * 0.003) till--;
  from = Math.max(0, from - Math.round(a.rate * 0.002));
  const cut = x.slice(from, Math.min(till, from + longest * a.rate));
  let e = 0;
  for (const v of cut) e += v * v;
  const by = 0.1 / Math.sqrt(e / Math.max(1, cut.length) || 1);
  return { rate: a.rate, left: cut.map(v => v * by) };
}

const LOOK = { strips: 36, hop: 0.012, size: 1024 };
/** What `apart` needs to know of a reference, worked out once. */
export const portrait = a => picture(level(a).left, a.rate, LOOK);

/** How far two portraits lie apart, in dB as the ear would weigh them. 0 is the same; under 5 is close. */
export function apart(p, q, floor = -75) {
  const frames = Math.max(p.frames, q.frames), n = p.strips;
  let sum = 0, weight = 0;
  const mean = [new Float64Array(n), new Float64Array(n)];
  for (let f = 0; f < frames; f++) {
    let e = [0, 0];
    for (let b = 0; b < n; b++) {
      const v = [p, q].map((o, i) => { const x = f < o.frames ? Math.max(floor, o.levels[f * n + b]) : floor; const w = 10 ** (x / 10); e[i] += w; mean[i][b] += w; return x; });
      // What is loud in either counts most.
      const w = 0.05 + (Math.max(v[0], v[1]) - floor) / -floor;
      sum += Math.abs(v[0] - v[1]) * w;
      weight += w;
    }
    sum += Math.abs(dB(e[0]) - dB(e[1])) * 6;
    weight += 6;
  }
  let tone = 0;
  for (let b = 0; b < n; b++) tone += Math.abs(Math.max(floor, dB(mean[0][b] / frames)) - Math.max(floor, dB(mean[1][b] / frames))) / n;
  return 0.6 * sum / weight + 0.4 * tone;
}

export const score = d => Math.round(100 * Math.exp(-((d / 14) ** 1.3)));

/** Two sounds side by side, in words that say which way to turn. `a` is ours, `b` the reference. */
export function compare(a, b) {
  const [ma, mb] = [measure(level(a)), measure(level(b))], d = apart(portrait(a), portrait(b)), say = [];
  for (const [name, lo, hi] of PARTS) {
    const [u, v] = [ma.parts[name], mb.parts[name]];
    if (Math.max(u, v) > -35 && Math.abs(u - v) > 3) say.push(`${name} (${lo}-${hi} Hz) is ${Math.abs(u - v).toFixed(0)} dB too ${u > v ? 'loud' : 'quiet'}`);
  }
  const times = (what, u, v, more, less) => { if (Math.max(u, v) > 0.02 && Math.max(u, v) / Math.max(0.005, Math.min(u, v)) > 1.3) say.push(`${what} ${u.toFixed(2)} s, the reference ${v.toFixed(2)} s: ${u > v ? more : less}`); };
  times('comes up in', ma.attack, mb.attack, 'too slowly', 'too quickly');
  times('falls to a tenth in', ma.to_a_tenth, mb.to_a_tenth, 'too slowly', 'too soon');
  times('lasts', ma.seconds, mb.seconds, 'too long', 'too short');
  if (mb.pitch && ma.pitch && Math.abs(12 * Math.log2(ma.pitch.hz / mb.pitch.hz)) > 0.6) say.push(`its note is ${ma.pitch.hz} Hz (${ma.pitch.note}), the reference's ${mb.pitch.hz} Hz (${mb.pitch.note})`);
  else if (mb.pitch && !ma.pitch) say.push(`the reference has a clear note, ${mb.pitch.hz} Hz (${mb.pitch.note}); ours has none`);
  else if (ma.pitch && !mb.pitch) say.push('ours has a clear note; the reference has none');
  return { score: score(d), apart_db: +d.toFixed(2), say };
}

/** Measures how loud 32 strips of a recording are, moment by moment: what a `print` layer is shaped by. No sound is kept. */
export function printOf(a, bands, { longest = 3, from: name = '' } = {}) {
  const { rate, left: x } = level(a, longest), long = x.length / rate, hop = Math.max(0.004, long / 250);
  const frames = Math.min(256, Math.ceil(long / hop)), rows = [], near = (bands[1] / bands[0]) ** 0.5;
  for (let f = 0; f < frames; f++) {
    // Short looks for the high strips, which change quickly; long ones for the low, or they cannot be told apart.
    const looks = [512, 4096].map(n => [n, spectrum(x, Math.round(f * hop * rate) - n / 2, n)]);
    let row = '';
    for (const m of bands) {
      const [n, s] = looks[m < 700 ? 1 : 0], wide = rate / n, lo = m / near / wide, hi = m * near / wide;
      let p = 0;
      for (let i = Math.floor(lo); i <= Math.min(hi, s.length - 1); i++) p += s[i] * Math.max(0, Math.min(hi, i + 1) - Math.max(lo, i));
      const v = Math.round((dB(p) + 120) * 2);
      row += (v < 60 ? 0 : Math.min(255, v)).toString(16).padStart(2, '0');
    }
    rows.push(row);
  }
  return { hop: +hop.toFixed(5), rows, from: name };
}
