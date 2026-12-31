#!/usr/bin/env node
// Makes the recorded instruments (sounds/real_*.json) out of free recordings: node samples/make.mjs <folder for downloads>
// Every library here is CC0, by the licence file that lies in it, and is taken at one fixed commit. Needs ffmpeg and the network.
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { Store } from '../store.js';
import { takeOf } from '../web/sample.js';
import { fromWav } from '../web/wav.js';

const LIBS = {
  virtuosity: ['sfzinstruments/virtuosity_drums', '9f04cf9a734527edfbb0a4eee1f674e45bbf71bc', 'Virtuosity Drums, Versilian Studios and Karoryfer Samples'],
  rusty: ['sfzinstruments/karoryfer.big-rusty-drums', 'f07ce00df34a46b6b08375be56fe116cf15782bc', 'Big Rusty Drums, Karoryfer Samples'],
  shiny: ['sfzinstruments/karoryfer.shinyguitar', '57243cca85277dbcc120ce17c6178032f93c80f3', 'Shinyguitar, Karoryfer Samples'],
  swag: ['sfzinstruments/karoryfer.swagbass', '9d10fcae71af1975988ddecd5af1c95d372c7355', 'Swagbass, Karoryfer Samples'],
  body: ['sfzinstruments/body_percussion', '4ac9d8966679c648b62fa10a188179e186b97f24', 'Body Percussion, sfzinstruments'],
  vcsl: ['sgossner/VCSL', '7f9e4b50cf48d03092cbcb8091c77bc67cd81409', 'VCSL, Versilian Studios'],
};
const cache = path.resolve(process.argv[2] ?? (() => { throw new Error('which folder for the downloads?'); })()), store = new Store();
const NAMES = { c: 0, db: 1, 'c#': 1, d: 2, eb: 3, 'd#': 3, e: 4, f: 5, gb: 6, 'f#': 6, g: 7, ab: 8, a: 9, bb: 10, b: 11 };
/** What a library calls C4 is not always that; found by measuring. */
const OCTAVES = { swag: -12, vcsl: 12 };
const from4 = n => { const [, name, oct] = /^([a-g][b#]?)(\d)$/.exec(n.toLowerCase()); return NAMES[name] + (oct - 4) * 12; };

async function audio(lib, file, rate) {
  const [repo, at] = LIBS[lib], here = path.join(cache, lib, file.replaceAll('/', '__'));
  if (!fs.existsSync(here)) {
    const r = await fetch(`https://raw.githubusercontent.com/${repo}/${at}/${file.split('/').map(encodeURIComponent).join('/')}`);
    if (!r.ok) throw new Error(`${file}: ${r.status}`);
    fs.mkdirSync(path.dirname(here), { recursive: true }); fs.writeFileSync(here, Buffer.from(await r.arrayBuffer()));
  }
  return fromWav(new Uint8Array(execFileSync('ffmpeg', ['-v', 'error', '-i', here, '-ac', '2', '-ar', String(rate), '-c:a', 'pcm_f32le', '-f', 'wav', '-'], { maxBuffer: 1 << 28 })));
}

const turns = (f, n) => Array.from({ length: n }, (_, i) => [f.replace('*', i + 1), 0]);
const V = 'Samples/mid/', B = 'Samples/body/', P = 'Chordophones/Zithers/Upright Piano, Yamaha/Sustains/Upright1_Sus_', M = 'Idiophones/Struck Idiophones/Vibraphone/Soft Mallets/Vibes_soft_';
const notes = (names, f) => names.map(n => [f(n), from4(n)]);
/** file, name, library, [[recording, semitones over C4]], seconds, the rest. */
const LIST = [
  ['real_kick', 'Real kick', 'virtuosity', turns(`${V}kick/mid_kick_snoff_vl4_rr*.flac`, 4), 0.6],
  ['real_kick_big', 'Real kick, 24 inch', 'rusty', turns('Samples/kick_24/kick/kick/k_vl10_rr*.flac', 4), 0.6],
  ['real_snare', 'Real snare', 'virtuosity', [22, 23, 24, 25].map(v => [`${V}snare/mid_snare_center_vl${v}.flac`, 0]), 0.6],
  ['real_rim', 'Real side stick', 'virtuosity', [5, 6, 7].map(v => [`${V}snare/mid_snare_crossstick_vl${v}.flac`, 0]), 0.4],
  ['real_hat', 'Real hat, closed', 'virtuosity', turns(`${V}hh/mid_hh_closed_vl3_rr*.flac`, 4), 0.3],
  ['real_hat_open', 'Real hat, open', 'virtuosity', turns(`${V}hh/mid_hh_open_vl3_rr*.flac`, 3), 1.2],
  ['real_tom', 'Real tom', 'virtuosity', [12, 13, 14].map(v => [`${V}ltom/mid_ltom_center_vl${v}.flac`, 0]), 1],
  ['real_clap', 'Real claps', 'vcsl', turns('Idiophones/Struck Idiophones/Claps/Clap_rr*.wav', 5), 0.5],
  ['real_snap', 'Real finger snap', 'body', turns(`${B}pinkysnap_l_rr*.wav`, 2), 0.4],
  ['real_guitar', 'Real electric guitar', 'shiny', notes(['e2', 'a2', 'eb3', 'a3', 'eb4', 'a4', 'eb5'], n => `Samples/electric/${n}_vl3_rr1_2.wav`), 2.4, { low: true }],
  ['real_bass', 'Real bass guitar', 'swag', notes(['eb2', 'a2', 'eb3', 'a3'], n => `notes/${n}_f_rr1.wav`), 2.4, { low: true }],
  ['real_piano', 'Real upright piano', 'vcsl', notes(['C1', 'C2', 'G2', 'C3', 'G3', 'C4', 'G4', 'C5', 'C6'], n => `${P}${n}_vl2_rr1.wav`), 2.8, { low: true }],
  ['real_vibes', 'Real vibraphone', 'vcsl', notes(['F2', 'C3', 'G3', 'D4', 'A4', 'E5'], n => `${M}${n}_v2_rr1_Main.wav`), 3, { low: true }],
];
for (const [file, name, lib, all, longest, { low } = {}] of LIST) {
  const takes = [];
  for (const [f, named] of all) takes.push(takeOf(await audio(lib, f, low ? 32000 : 48000), { from: `${LIBS[lib][2]}: ${path.basename(f)}`, licence: 'CC0', note: named + (low ? OCTAVES[lib] ?? 0 : 0), longest, fade: low ? 0.5 : 0.08, wide: false }));
  store.write(file, { name, about: `Recorded, not made: ${LIBS[lib][2]}. Free for anything (CC0)`, tags: ['real', low ? 'instrument' : 'drum'],
    knobs: { hold: longest, '1.kind': 'sample', '1.level': 0, '1.attack': 0.0003, '1.sustain': 1, '1.release': low ? 0.15 : 0.05 }, samples: { 1: takes } });
  console.log(file.padEnd(16), takes.length, 'takes', (fs.statSync(path.join(store.sounds, file + '.json')).size / 1024).toFixed(0), 'KB');
}
