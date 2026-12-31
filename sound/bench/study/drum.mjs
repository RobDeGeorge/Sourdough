#!/usr/bin/env node
// Builds a drum after one taken from a record: node study/drum.mjs <work folder> <kick|snare|tap> <file of the new sound> "<name>" "<song>" [clean from Hz]
// Only from parts that such a drum is made of, and only within bounds. A free search copies whatever else is in the recording, a riff or a bell,
// and calls it a good match; so strips where other things play ("clean from") are not looked at, and what leaves a hiss behind is thrown out.
import fs from 'node:fs';
import { Store, core } from '../store.js';
import { render } from '../web/engine.js';
import { fromWav } from '../web/wav.js';

const [work, kind, file, name, song, clean = 0] = process.argv.slice(2), R = 48000;
const mono = a => a.right ? a.left.map((v, i) => (v + a.right[i]) / 2) : a.left;
const side = (x, high, f) => { const w = 2 * Math.PI * f / R, c = Math.cos(w), al = Math.sin(w) / 1.414, a0 = 1 + al, b = high ? [(1 + c) / 2, -(1 + c), (1 + c) / 2] : [(1 - c) / 2, 1 - c, (1 - c) / 2]; let p = 0, r = 0, s = 0, t = 0; return x.map(v => { const y = (b[0] * v + b[1] * p + b[2] * r + 2 * c * s - (1 - al) * t) / a0; r = p; p = v; t = s; s = y; return y; }); };
export const strip = (x, lo, hi) => side(side(side(side(x, true, lo), true, lo), false, hi), false, hi);
const STRIPS = [[30, 75], [75, 125], ...(kind === 'tap' ? [[125, 190], [190, 260], [260, 420], [420, 800]] : [[125, 300], [300, 800]]), [800, 1500], [1500, 3000], [3000, 6000], [6000, 12000]].filter(s => s[0] >= +clean * 0.9), WHEN = [0, 10, 20, 35, 50, 70, 95, 130, 170, 220];
const begins = x => { const y = side(x, true, Math.max(40, +clean)), m = y.reduce((a, v) => Math.max(a, Math.abs(v)), 0); return Math.max(0, y.findIndex(v => Math.abs(v) > m * 0.15) - 24); };
const table = (x, i0 = begins(x)) => { return STRIPS.map(([lo, hi]) => { const y = strip(x, lo, hi); return WHEN.map(t => { let e = 0; const a = i0 + t * 48; for (let i = a; i < a + 720; i++) e += (y[i] ?? 0) ** 2; return 10 * Math.log10(e / 720 + 1e-9); }); }); };

// What each is made of, and how far every knob may go: [from, least, most].
const MADE = {
  kick: [{ hold: 0.03, '1.kind': 'tone', '1.attack': 0.0006, '2.kind': 'noise', '2.attack': 0.0004, '2.filter': 'high' }, { '1.pitch': [180, 90, 420], '1.bend': [-20, -44, -4], '1.bend_time': [0.05, 0.008, 0.3], '1.shape': [0.3, 0, 1], '1.stay': [0.05, 0, 0.16], '1.decay': [0.2, 0.03, 0.8], '1.drive': [0.35, 0, 0.7], '2.level': [-20, -36, -4], '2.decay': [0.04, 0.012, 0.09], '2.cutoff': [2200, 900, 6000], '2.color': [0.7, 0.4, 1] }],
  snare: [{ hold: 0.02, 'out.low_cut': 120, '1.kind': 'noise', '1.attack': 0.001, '1.filter': 'band', '2.kind': 'noise', '2.attack': 0.001, '2.filter': 'high', '3.kind': 'tone', '3.shape': 0.3, '3.bend': -4, '3.bend_time': 0.05, '3.attack': 0.0008 }, { '1.level': [-4, -14, 4], '1.color': [0.6, 0.3, 0.95], '1.stay': [0.02, 0, 0.07], '1.decay': [0.2, 0.06, 0.4], '1.cutoff': [1500, 700, 3200], '1.q': [0.6, 0.35, 1.3], '2.level': [-12, -28, 2], '2.stay': [0.01, 0, 0.07], '2.decay': [0.15, 0.04, 0.5], '2.cutoff': [4500, 2500, 8000], '3.level': [-14, -50, -4], '3.pitch': [190, 140, 260], '3.decay': [0.09, 0.03, 0.2] }],
  // A hand on a skin: a tone that sags, two higher ones that are gone at once, and skin, which is noise in a strip. Tones alone would beep.
  tap: [{ hold: 0.02, 'out.low_cut': 90, '1.kind': 'tone', '1.attack': 0.001, '1.shape': 0.15, '2.kind': 'tone', '2.attack': 0.001, '3.kind': 'tone', '3.attack': 0.001, '4.kind': 'noise', '4.attack': 0.0005, '4.filter': 'band', '5.kind': 'noise', '5.attack': 0.001, '5.filter': 'band', '5.color': 0.3 }, { '1.pitch': [185, 168, 240], '1.bend': [-2, -7, -0.5], '1.bend_time': [0.03, 0.01, 0.06], '1.decay': [0.1, 0.03, 0.18], '2.pitch': [218, 200, 235], '2.level': [-8, -24, -2], '2.decay': [0.06, 0.02, 0.1], '3.pitch': [308, 295, 330], '3.level': [-6, -24, 0], '3.decay': [0.05, 0.015, 0.09], '4.level': [-12, -26, 0], '4.decay': [0.02, 0.006, 0.05], '4.cutoff': [1200, 700, 2500], '4.q': [0.7, 0.4, 1.5], '5.level': [-6, -20, 4], '5.decay': [0.05, 0.015, 0.12], '5.cutoff': [270, 200, 420], '5.q': [0.9, 0.5, 2] }],
}[kind];
if (!MADE) throw new Error('kick, snare or tap');
const all = mono(fromWav(new Uint8Array(fs.readFileSync(`${work}/${kind}.wav`)))), { hits, length } = JSON.parse(fs.readFileSync(`${work}/${kind}.json`));
// Every hit was laid 30 ms in by listen.py. The quieter third of them is the drum: what plays along can only add.
const each = Array.from({ length: hits }, (_, i) => table(all.slice(i * length, (i + 1) * length), 1340).flat());
const flat = each[0].map((_, c) => each.map(t => t[c]).sort((p, q) => p - q)[Math.floor(hits / 3)]), top = Math.max(...flat);
// The room and the other players never fall silent: under this the record says nothing about the drum.
const under = STRIPS.map((_, s) => Math.min(...flat.slice(s * WHEN.length, (s + 1) * WHEN.length)));
// A knob whose sound falls where nothing is looked at would end up anywhere: such a tone is left out.
if (+clean > 400 && kind === 'snare') { for (const id of Object.keys(MADE[1])) if (id.startsWith('3.')) delete MADE[1][id]; for (const id of Object.keys(MADE[0])) if (id.startsWith('3.')) delete MADE[0][id]; }
const [still, turns] = MADE, dress = k => ({ name, about: `Built from scratch after a drum in ${song}; nothing of the recording is in it`, tags: [song.toLowerCase()], knobs: { ...still, ...k } });
const far = (k, seeds = [3, 8]) => {
  let d = 0;
  for (const seed of seeds) {
    const h = table(mono(render(core, dress(k), { longest: 0.45, seed }))).flat(), off = Math.max(...h) - top;
    // What is loud counts most; 35 dB under it nobody hears.
    let s = 0, w = 0;
    flat.forEach((v, i) => { const floor = under[Math.floor(i / WHEN.length)] + 3, l = Math.max(0.2, 1 + (v - top) / 40); s += l * Math.min(200, (Math.max(v, floor) - Math.max(h[i] - off, floor)) ** 2); w += l; });
    d += s / w;
  }
  return Math.sqrt(d / seeds.length);
};
let best = null;
for (let go = 0; go < 3; go++) {
  let k = Object.fromEntries(Object.entries(turns).map(([id, v]) => [id, v[0]])), d = far(k), step = 0.4;
  for (let n = 0; n < 900; n++, step = Math.max(0.03, step * 0.9965)) {
    const c = { ...k };
    for (const [id, [, lo, hi]] of Object.entries(turns)) if (Math.random() < 0.35) { const g = (Math.random() - 0.5) * 2 * step; c[id] = +Math.min(hi, Math.max(lo, lo > 0 ? c[id] * (hi / lo) ** (g * 0.6) : c[id] + g * (hi - lo))).toFixed(4); }
    const e = far(c); if (e < d) { d = e; k = c; }
  }
  if (!best || d < best.d) best = { k, d };
}
// Struck once, it must be over: a match does not hear what comes after the record's drum has ended.
const tail = mono(render(core, dress(best.k), { longest: 3 })), peak = tail.reduce((a, v) => Math.max(a, Math.abs(v)), 0), after = tail.slice(R).reduce((a, v) => Math.max(a, Math.abs(v)), 0);
if (after > peak * 1e-3) throw new Error('it leaves something behind after a second');
const s = dress(best.k); s.knobs.level = +Math.min(12, -4 - 20 * Math.log10(peak)).toFixed(1);
new Store().write(file, s);
const edge = Object.entries(turns).filter(([id, [, lo, hi]]) => best.k[id] === lo || best.k[id] === hi).map(([id]) => id);
console.log(`${file}: ${far(best.k, [1, 2, 4]).toFixed(1)} dB off on average${edge.length ? `; at the end of its way: ${edge.join(', ')}` : ''}`);
