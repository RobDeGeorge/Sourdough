#!/usr/bin/env node
// Sets a remake beside its record: node study/remake.mjs <work folder> <sheet.mjs>
// The sheet says what is played (see README.md here). Every track is played alone and set as loud as its part in the record, where the record
// can be asked: in a strip and at a moment where that part stands by itself. Writes the song, mine.wav and side.wav (the record, then ours).
import fs from 'node:fs';
import path from 'node:path';
import { Store, core } from '../store.js';
import { perform } from '../web/song.js';
import { fromWav, toWav } from '../web/wav.js';
import { apart, portrait, score } from '../web/measure.js';

const [work, sheetFile] = process.argv.slice(2), R = 48000, LESS = -4;
const { first } = JSON.parse(fs.readFileSync(`${work}/info.json`)), sheet = (await import(path.resolve(sheetFile))).default;
const store = new Store(), sounds = Object.fromEntries(store.list().map(s => [s.file, store.read(s.file)])), step = 15 / sheet.bpm;
const play = song => {
  const l = [], r = [];
  for (const p of perform(core, song, sounds)) { l.push(p.left); r.push(p.right); }
  const join = a => { const o = new Float32Array(a.reduce((s, x) => s + x.length, 0)); let i = 0; for (const x of a) { o.set(x, i); i += x.length; } return o; };
  return [join(l), join(r)];
};
const mono = (l, r) => l.map((v, i) => (v + r[i]) / 2);
const record = fromWav(new Uint8Array(fs.readFileSync(`${work}/record.wav`))), whole = mono(record.left, record.right);
// Where the record was split (split.py), a remake without a voice is scored against a record without one.
const still = ['drums', 'bass', 'other'].map(p => `${work}/parts/${p}.wav`).filter(f => fs.existsSync(f)).map(f => fromWav(new Uint8Array(fs.readFileSync(f))));
const bare = still.length === 3 ? { left: record.left.map((_, i) => still[0].left[i] + still[1].left[i] + still[2].left[i]), right: record.left.map((_, i) => still[0].right[i] + still[1].right[i] + still[2].right[i]) } : record;
/** Loudness in dB of a strip, `long` steps from a moment on. */
const loud = (x, at, long, lo, hi) => {
  const N = Math.round(long * step * R), a = Math.round(at * R), K = 12; let e = 0;
  for (let k = 0; k < K; k++) {
    const f = lo * (hi / lo) ** ((k + 0.5) / K); let c = 0, s = 0;
    for (let i = 0; i < N; i++) { const v = (x[a + i] ?? 0) * (0.5 - 0.5 * Math.cos(2 * Math.PI * i / N)); c += v * Math.cos(2 * Math.PI * f * i / R); s += v * Math.sin(2 * Math.PI * f * i / R); }
    e += (c * c + s * s) / N / N;
  }
  return 10 * Math.log10(e + 1e-14);
};
const round = v => +v.toFixed(2);
/** A short drum (`hit`) is asked right where it strikes, 70 ms, less what was sounding already; a player may be 30 ms off: a longer look measures the others. */
const hit = (x, at, [lo, hi]) => { const long = 0.07 / step, now = Math.max(...[-0.03, -0.015, 0, 0.015, 0.03].map(d => 10 ** (loud(x, at + d, long, lo, hi) / 10))), then = 10 ** (loud(x, at - 0.1, long, lo, hi) / 10); return 10 * Math.log10(Math.max(now - then, now * 0.05)); };
const ask = (x, from, p) => { const v = p.bars.map(b => { const at = from + (b * 16 + p.step) * step; return p.hit ? hit(x, at, p.strip) : loud(x, at, p.long, ...p.strip); }).sort((q, r) => q - r); return v[Math.floor(v.length / (p.hit ? 2 : 3))]; };

const song = { name: sheet.name, about: sheet.about, bpm: sheet.bpm, bars: sheet.bars, push: 1, ...(sheet.polish && { polish: sheet.polish }), tracks: sheet.tracks.map(({ id, like, probe, trim, ...t }) => ({ level: 0, under: 0, ...t })) };
// A track nobody set plays at full: two pads once drowned a hook that way.
const loose = sheet.tracks.filter(t => !t.probe && t.level == null && !sheet.tracks.some(o => o.probe && o.id && o.id === t.like));
if (loose.length) throw new Error(`no probe, and like no track that has one: ${loose.map(t => t.id ?? t.sound).join(', ')}`);
sheet.tracks.forEach(({ probe, trim = 0, sound }, i) => {
  if (!probe) return;
  const alone = play({ ...song, tracks: [{ ...song.tracks[i], level: 0, under: 0, ducks: undefined }] }), want = ask(whole, first, probe), have = ask(mono(...alone), 0, probe);
  song.tracks[i].level = round(Math.max(-50, Math.min(24, want + LESS - have + trim)));
  console.log(sound.padEnd(26), 'record', want.toFixed(1), ' ours at 0 dB', have.toFixed(1), ' level', song.tracks[i].level);
});
sheet.tracks.forEach((t, i) => { if (!t.probe && t.level == null) song.tracks[i].level = song.tracks[sheet.tracks.findIndex(o => o.id && o.id === t.like)].level; });
const [l, r] = play(song), peak = l.reduce((m, v) => Math.max(m, Math.abs(v)), 0);
const cut = (x, y, from, b, n) => { const a = Math.round((from + b * 16 * step) * R), z = a + Math.round(n * 16 * step * R); return { rate: R, left: x.slice(a, z), right: y.slice(a, z) }; };
const theirs = (b, n, r = record) => { const c = cut(r.left, r.right, first, b, n), g = 10 ** (LESS / 20); return { ...c, left: c.left.map(v => v * g), right: c.right.map(v => v * g) }; };
console.log('peak', peak.toFixed(2));
// Strip by strip, so that "near" says where it is not.
const STRIPS = [[30, 65], [65, 160], [160, 500], [500, 2000], [2000, 6000], [6000, 14000]];
console.log((bare === record ? 'part' : 'part, voice left out').padEnd(26), 'near', ...STRIPS.map(s => `${s[0]}-${s[1]}`.padStart(10)), '  ours over the record, dB');
for (const [name, b, n] of sheet.parts) {
  const o = cut(l, r, 0, b, n), t = theirs(b, n, bare), om = mono(o.left, o.right), tm = mono(t.left, t.right), steps = Array.from({ length: n * 16 }, (_, k) => k * step);
  const d = STRIPS.map(([lo, hi]) => { const m = x => steps.map(s => 10 ** (loud(x, s, 1, lo, hi) / 10)).reduce((p, q) => p + q, 0); return 10 * Math.log10(m(om) / m(tm)); });
  console.log(name.padEnd(26), String(score(apart(portrait(o), portrait(t)))).padStart(4), ...d.map(v => v.toFixed(1).padStart(10)));
}
store.writeSong(sheet.file, song);
fs.writeFileSync(`${work}/mine.wav`, toWav({ rate: R, left: l, right: r }));
const gap = new Float32Array(R * 0.35), row = sheet.side.flatMap(([b, n]) => [theirs(b, n), cut(l, r, 0, b, n)]);
const join = k => { const a = row.flatMap(c => { const v = c[k].slice(); for (let i = 0; i < 480; i++) { v[i] *= i / 480; v[v.length - 1 - i] *= i / 480; } return [v, gap]; }), o = new Float32Array(a.reduce((s, v) => s + v.length, 0)); let i = 0; for (const v of a) { o.set(v, i); i += v.length; } return o; };
fs.writeFileSync(`${work}/side.wav`, toWav({ rate: R, left: join('left'), right: join('right') }));
