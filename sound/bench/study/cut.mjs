#!/usr/bin/env node
// Cuts hits and notes out of the parts of a record into sounds of the kind `sample`: node study/cut.mjs <work folder> <list.mjs>
// The list: export default [{ file, name, part, takes: [[bar, step, steps, note]], knobs }]. For study on this machine: every file is called private_*.
// Each starts 25 ms early, for players are, so play it 25 ms early too. One fades into the next in 8 ms. Writes levels.json: how loud a track is to be to sound as in the record.
import fs from 'node:fs';
import path from 'node:path';
import { Store } from '../store.js';
import { takeOf } from '../web/sample.js';
import { fromWav } from '../web/wav.js';

const [work, listFile] = process.argv.slice(2), { bpm, first } = JSON.parse(fs.readFileSync(`${work}/info.json`)), step = 15 / bpm, store = new Store(), levels = {}, parts = {};
for (const { file, name, part, takes, wide = true, knobs = {} } of (await import(path.resolve(listFile))).default) {
  if (!file.startsWith('private_')) throw new Error(`${file}: what is cut from a record is called private_*, so that git leaves it alone`);
  const a = [part].flat().map(p => parts[p] ??= fromWav(new Uint8Array(fs.readFileSync(`${work}/parts/${p}.wav`))));
  const cuts = takes.map(([bar, s, steps, note = 0]) => {
    const from = Math.round((first + (bar * 16 + s) * step - 0.025) * 48000), n = Math.round((steps * step + 0.008) * 48000), sum = k => { const o = new Float32Array(n); for (const x of a) for (let i = 0; i < n; i++) o[i] += (x[k] ?? x.left)[from + i] ?? 0; return o; };
    return { note, bar, s, audio: { rate: 48000, left: sum('left'), right: sum('right') } };
  });
  const peak = Math.max(...cuts.map(c => c.audio.left.reduce((m, v, i) => Math.max(m, Math.abs(v), Math.abs(c.audio.right[i])), 0))), gain = 0.9 / peak;
  store.write(file, { name, about: 'Cut from a record for study. Not ours: stays on this machine', tags: ['private'], knobs: { hold: 10, '1.kind': 'sample', '1.level': 0, '1.attack': 0.008, '1.sustain': 1, '1.release': 0.02, ...knobs }, samples: { 1: cuts.map(c => takeOf(c.audio, { from: `${part} at ${c.bar}.${c.s}`, licence: 'study only', note: c.note, start: 0, longest: 60, gain, fade: 0.008, wide })) } });
  levels[file] = +(-20 * Math.log10(gain)).toFixed(2);
  console.log(file.padEnd(26), `${cuts.length} takes, level ${levels[file]}`, `${(fs.statSync(path.join(store.sounds, file + '.json')).size / 1024).toFixed(0)} KB`);
}
fs.writeFileSync(`${work}/levels.json`, JSON.stringify(levels));
