#!/usr/bin/env node
// Makes a song for the bench out of what digest.py kept: node study/digest.mjs <work folder> <file> "<name>"
// Voice, drums, bass and the rest are a track each; every bar can be moved, muted or cleared in Score, and all follow the BPM. Beside it a kit of the record's own drum hits, for the keys.
// It belongs to whoever made the record: sounds and song are called private_*, which git leaves alone.
import fs from 'node:fs';
import path from 'node:path';
import { Store, core } from '../store.js';
import { heard } from '../songs.js';
import { takeOf } from '../web/sample.js';
import { fromWav, toWav } from '../web/wav.js';

const [work, file, name] = process.argv.slice(2), d = JSON.parse(fs.readFileSync(`${work}/digest.json`)), store = new Store(), PRE = 0.025, bar = 240 / d.bpm;
if (!/^[a-z0-9_]+$/.test(file ?? '') || !name) throw new Error('digest.mjs <work folder> <file> "<name>"');
const wav = f => fromWav(new Uint8Array(fs.readFileSync(f))), about = 'Taken from a record for study. Not ours: stays on this machine', tags = ['private'];
const WHAT = { vocals: ['Voice', 'voice'], drums: ['Drums', 'drums'], bass: ['Bass', 'voice'], other: ['Keys and the rest', 'music'] }, tracks = [], sizes = [];
for (const [part, [say, way]] of Object.entries(WHAT)) {
  const { to, where } = d.kept[part], bars = Object.keys(to).map(Number).sort((a, b) => a - b); if (!bars.length) continue;
  const a = wav(`${work}/kept/${part}.wav`), peak = a.left.reduce((m, v, i) => Math.max(m, Math.abs(v), Math.abs(a.right?.[i] ?? 0)), 0), gain = 0.95 / peak, sound = `private_${file}_${part}`;
  const take = takeOf(a, { from: `${name}, ${part}`, licence: 'study only', start: 0, longest: 1e4, gain, fade: 0.01, wide: part === 'drums' || part === 'other' });
  store.write(sound, { name: `${name}: ${say}`, about, tags, knobs: { loops: 'yes', '1.kind': 'sample', '1.level': 0, '1.attack': 0.008, '1.sustain': 1, '1.release': 0.02, '1.tracks': 'no', '1.way': way }, samples: { 1: [{ ...take, bpm: d.bpm }] } });
  sizes.push(fs.statSync(path.join(store.sounds, sound + '.json')).size / 1e6);
  // Bars that follow one another in the record, too, are one note: no seam where none is needed.
  const notes = [];
  for (const b of bars) {
    const from = where[to[b]], last = notes.at(-1);
    if (last && last.till === b && Math.abs(last.from + (b - last.b) * bar - from) < 0.002) last.till++; else notes.push({ b, till: b + 1, from });
  }
  const early = PRE / (bar / 16);
  tracks.push({ sound, level: +(-20 * Math.log10(gain) - 5).toFixed(2), under: 0, notes: notes.map(n => { const at = Math.max(0, n.b * 16 - early), lost = at - (n.b * 16 - early); return [at, 0, 1, (n.till - n.b) * 16 - lost, { '1.from': +(n.from + lost * bar / 16).toFixed(4) }]; }) });
}
// Single hits: where one stands clear of the last, low, middle and high, the loudest that the others are like.
{
  const a = wav(`${work}/parts/drums.wav`), R = a.rate, x = a.left.map((v, i) => (v + a.right[i]) / 2), H = 256, env = [], slow = [180, 4000].map(f => 1 - Math.exp(-2 * Math.PI * f / R));
  let l = 0, m = 0; for (let i = 0; i + H < x.length; i += H) { let e = [0, 0, 0]; for (let j = i; j < i + H; j++) { l += (x[j] - l) * slow[0]; m += (x[j] - m) * slow[1]; e[0] += l * l; e[1] += (m - l) ** 2; e[2] += (x[j] - m) ** 2; } env.push(e); }
  const all = env.map(e => e[0] + e[1] + e[2]), top = [...all].sort((p, q) => q - p)[Math.floor(all.length * 0.005)], hits = [];
  for (let i = 20; i < all.length - 60; i++) if (all[i] > 0.01 * top && all[i] > 8 * Math.max(...all.slice(i - 9, i - 2)) && (!hits.length || i - hits.at(-1).i > 12)) {
    const s = [0, 0, 0]; for (let j = i; j < i + 16; j++) env[j].forEach((v, k) => { s[k] += v; }); const sum = s[0] + s[1] + s[2]; let end = i + 6; while (end < i + 110 && !(all[end + 3] > 4 * all[end] && all[end + 3] > 0.01 * top)) end++;
    hits.push({ i, end, sum, low: s[0] / sum, high: s[2] / sum });
  }
  const pick = (good, by) => { const few = hits.filter(good), loud = few.map(h => h.sum).sort((p, q) => q - p)[Math.floor(few.length / 5)] ?? 0; return few.filter(h => h.sum > loud * 0.4).sort((p, q) => by(q) - by(p)).filter((h, i, all) => i === 0 || i === Math.floor(all.length / 6)).slice(0, 2); };
  const long = h => (h.end - h.i) * H / R, kit = [['kick', pick(h => h.low > 0.75 && long(h) > 0.12, h => h.low + long(h))], ['snare', pick(h => h.low < 0.45 && h.high < 0.75 && long(h) > 0.12, h => 1 - h.low + long(h))], ['hat', pick(h => h.high > 0.75, h => h.high + long(h))]].flatMap(([k, l]) => l.map(h => ({ k, h })));
  if (kit.length) {
    store.write(`private_${file}_kit`, { name: `${name}: Kit`, about: `${about}. On the keys from C up: ${kit.map(o => o.k).join(', ')}`, tags, knobs: { hold: 2, '1.kind': 'sample', '1.level': 0, '1.attack': 0.001, '1.sustain': 1, '1.release': 0.05, '1.tracks': 'no' },
      samples: { 1: kit.map(({ k, h }, note) => { const from = Math.max(0, h.i * H - 480), n = Math.min(x.length - from, (h.end - h.i) * H + 480); return takeOf({ rate: R, left: a.left.slice(from, from + n), right: a.right.slice(from, from + n) }, { from: `${name}, ${k} at ${(from / R).toFixed(2)} s`, licence: 'study only', note, start: 0, longest: 2, fade: 0.03 }); }) } });
    console.log('kit:', kit.map(o => `${o.k} ${(o.h.i * H / R).toFixed(1)} s, ${long(o.h).toFixed(2)} long`).join('; '));
  }
}
const song = { name, about: `${about}. Key ${d.key[0]}`, bpm: d.bpm, bars: d.bars, push: 1.25, tracks };
store.writeSong(`private_${file}`, song);
// Against the record: every bar in 24 strips, once each is as loud as the other.
const mine = heard(core, song, Object.fromEntries(tracks.map(t => [t.sound, store.read(t.sound)])), { keep: true });
fs.writeFileSync(`${work}/mine.wav`, toWav({ rate: 48000, left: mine.left, right: mine.right }));
console.log(`${name}: ${tracks.length} tracks, ${tracks.reduce((s, t) => s + t.notes.length, 0)} notes, ${sizes.reduce((a, b) => a + b, 0).toFixed(0)} MB, at most ${Math.max(...mine.parts.map(p => p.top_db))} dB`);
