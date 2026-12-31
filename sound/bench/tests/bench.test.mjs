import { KINDS as LUCK, invent } from '../web/random.js';
import { Band, faults, neatSong, perform } from '../web/song.js';
import { heard } from '../songs.js';
import assert from 'node:assert/strict';
import { execFileSync, spawn } from 'node:child_process';
import fs from 'node:fs';
import http from 'node:http';
import os from 'node:os';
import path from 'node:path';
import test from 'node:test';
import { Bench, piled } from '../web/bench.js';
import { Desk, render } from '../web/engine.js';
import { match } from '../web/match.js';
import { compare, level, measure, printOf } from '../web/measure.js';
import { recorded, recordingOf, takeOf, waveOf } from '../web/sample.js';
import { tempoOf } from '../web/tempo.js';
import { fromWav, toWav } from '../web/wav.js';
import { HERE, Store, core, dress } from '../store.js';
import { serve } from '../server.js';

const tone = (o = {}) => ({ name: 'x', knobs: { '1.kind': 'tone', '1.shape': 0, '1.pitch': 440, ...o } });
const made = []; process.on('exit', () => made.forEach(d => fs.rmSync(d, { recursive: true, force: true })));
/** A folder of its own, without what only lies on this computer, and gone afterwards. */
const bench = () => { const data = fs.mkdtempSync(path.join(os.tmpdir(), 'bench-')); made.push(data); fs.cpSync(path.join(HERE, 'sounds'), path.join(data, 'sounds'), { recursive: true, filter: f => !/^(private|rec)_/.test(path.basename(f)) }); return data; };

test('what is measured is what was made', () => {
  const m = measure(render(core, tone({ '1.sustain': 1, hold: 1 })));
  assert.ok(Math.abs(m.pitch.hz - 440) < 2); assert.equal(m.pitch.note, 'A4');
  assert.ok(Math.abs(m.seconds - 1.05) < 0.1, String(m.seconds));
});
test('a print sounds as loud and as bright as what it was measured from', () => {
  const src = render(core, { name: 'n', knobs: { '1.kind': 'noise', '1.color': 0.5, '1.attack': 0.05, '1.decay': 1.5 } });
  const again = render(core, { name: 'p', knobs: { '1.kind': 'print', '1.level': 0 }, prints: { 1: printOf(src, core.list.bands) } });
  assert.ok(Math.abs(measure(again).loud_db - measure(level(src)).loud_db) < 2.5);
  assert.ok(compare(again, src).score > 80);
});
test('recorded takes: at their own note as they were, each in its turn, and nobody\'s without a word about whose they are', () => {
  const src = render(core, tone({ '1.sustain': 1, hold: 0.4 })), take = (o = {}) => takeOf(src, { from: 'test', licence: 'own', ...o });
  const sound = (samples, knobs = {}) => ({ name: 's', knobs: { '1.kind': 'sample', '1.level': 0, '1.attack': 0.0003, '1.decay': 15, ...knobs }, samples: { 1: samples } });
  assert.ok(Math.abs(measure(render(core, sound([take()]))).pitch.hz - 440) < 2);
  assert.ok(Math.abs(measure(render(core, sound([take()]), { semitones: 12 })).pitch.hz - 880) < 4);
  // Recorded a fifth up: asked for that note it stays as it is, and is the one that is taken there.
  assert.ok(Math.abs(measure(render(core, sound([take({ note: 7 })]), { semitones: 7 })).pitch.hz - 440) < 2);
  const loud = (t, by) => ({ ...t, data: takeOf(src, { from: 'x', licence: 'own', gain: by }).data }), d = new Desk(core, 48000), peak = () => { d.start(); let m = 0; for (let i = 0; i < 60; i++) for (const v of d.render(512)[0]) m = Math.max(m, Math.abs(v)); return m; };
  d.load(sound([loud(take(), 0.2), loud(take(), 1)], { hold: 0.4 }));
  const [a, b, c] = [peak(), peak(), peak()]; assert.ok(Math.max(a, b) > Math.min(a, b) * 3 && Math.abs(a - c) < 0.02, [a, b, c].join()); d.close();
  // Round and round while it is held.
  assert.ok(render(core, sound([take({ round: [0.1, 0.3] })], { loops: 'yes' }), { held: 2 }).left.length > 2 * 48000);
  assert.throws(() => core.check(sound([{ ...take(), licence: ' ' }])), /licence/); assert.throws(() => core.check(sound([{ ...take(), data: '!!' }])), /cannot be read/);
  const st = new Store(bench()), at = st.write('taken', sound([take()])); assert.deepEqual(st.read('taken').samples[1][0], take()); assert.ok(fs.readFileSync(at, 'utf8').includes('"licence": "own"'));
});
// A tone all through, and a stroke on every beat at 100 BPM.
const beats = (seconds = 12, rate = 48000) => { const left = new Float32Array(seconds * rate); for (let i = 0; i < left.length; i++) { const s = i / rate % 0.6; left[i] = 0.12 * Math.sin(2 * Math.PI * 330 * i / rate) + 0.8 * Math.exp(-s * 160) * Math.sin(2 * Math.PI * 1900 * s); } return { rate, left }; };
const rec = (o = {}) => recordingOf(beats(), { name: 'Beats', bpm: 100, way: 'drums', ...o });
const whole = (song, sounds, from = 0) => { const b = new Band(core); b.load(song, sounds); b.seek(from); const { left } = b.render(32 * Math.floor((b.all - b.pos) / 32)); b.close(); return left; };
/** How far, in seconds, the strokes in it lie from where they should. */
const late = (x, beat, from = 0) => { let worst = 0; for (let t = beat; t < x.length / 48000 - 3; t += beat) { const a = Math.round((t - 0.08) * 48000), part = x.subarray(a, a + 7680); let top = 0; for (const v of part) top = Math.max(top, Math.abs(v)); worst = Math.max(worst, Math.abs(part.findIndex(v => Math.abs(v) > top * 0.5) / 48000 - 0.08)); } return worst; };
/** The loudest note within a fourth or so of this one. */
const nearest = (x, hz) => { let best = [0, 0]; for (let f = hz * 0.8; f < hz * 1.2; f += 0.5) { let a = 0, b = 0; for (let i = 0; i < x.length; i += 4) { const p = 2 * Math.PI * f * i / 48000; a += x[i] * Math.cos(p); b += x[i] * Math.sin(p); } const m = Math.hypot(a, b); if (m > best[1]) best = [f, m]; } return best[0]; };
test('a recording follows the tempo of its song: on the beat, at its own pitch, and from anywhere', () => {
  for (const way of ['voice', 'drums', 'music']) for (const bpm of [80, 100, 116, 140]) {
    const song = { name: 's', bpm, bars: 4, tracks: [{ sound: 'r', notes: [[0, 0, 1, 64, { '1.from': 0 }]] }] }, sounds = { r: rec({ way }) }, x = whole(song, sounds);
    assert.ok(late(x, 60 / bpm) < 0.006, `${way} at ${bpm}: ${late(x, 60 / bpm)} s off`);
    // Between two strokes only the tone is left.
    const y = x.slice(48000 * 1, 48000 * 3); assert.ok(Math.abs(nearest(y, 330) - 330) < 2, `${way} at ${bpm} is out of tune`);
    assert.ok(late(whole(song, sounds, 20), 60 / bpm) < 0.006, `${way} at ${bpm}, begun in the middle`);
  }
  // Two pieces of it are heard as the whole is, and a piece from further on begins where it says.
  const song = notes => ({ name: 's', bpm: 116, bars: 4, tracks: [{ sound: 'r', notes }] }), cut = whole(song([[0, 0, 1, 16, { '1.from': 0 }], [16, 0, 1, 48, { '1.from': 2.4 }]]), { r: rec() });
  assert.ok(late(cut, 60 / 116) < 0.006);
  // Another note is higher, and no shorter.
  const up = whole({ ...song([[0, 12, 1, 64]]) }, { r: rec({ way: 'voice' }) }), y = up.slice(48000, 144000); assert.ok(late(up, 60 / 116) < 0.008); assert.ok(Math.abs(nearest(y, 660) - 660) < 4);
  assert.throws(() => rec({ bpm: 4 }), /beats a minute/);
});
test('a recording at the tempo of its song is played as it is', () => {
  for (const way of ['voice', 'music']) {
    const r = rec({ way }), d = new Desk(core, 48000), at = bpm => { d.cut(); d.tempo(bpm); d.start(); const out = []; for (let i = 0; i < 100; i++) out.push(...d.render(512)[0]); return out; };
    d.load(r); const plain = at(0), same = at(100); assert.deepEqual(same, plain); d.close();
  }
});
test('how fast a recording goes is heard, and it is kept outside git', async () => {
  const g = tempoOf(beats(20)); assert.equal(g.bpm, 100); assert.ok(Math.min(g.first % 0.6, 0.6 - g.first % 0.6) < 0.02, String(g.first)); assert.equal(tempoOf({ rate: 48000, left: new Float32Array(48000) }).sure, 0);
  const { server, port, store } = await serve({ port: 0, data: bench() }), at = `http://127.0.0.1:${port}/api/`, post = async (q, body) => (await fetch(`${at}recording?${q}`, { method: 'POST', body })).json();
  const { file } = await post('name=My%20voice&bpm=100&first=0.6&way=voice', toWav(beats())); assert.equal(file, 'rec_my_voice'); assert.equal((await post('name=My%20voice&bpm=100', toWav(beats()))).file, 'rec_my_voice_2');
  const near = async () => (await (await fetch(at + 'sounds')).json()).find(s => s.file === file); let it = await near();
  assert.ok(it.far && it.wave.length > 90 && it.sound.samples[1][0].data === ''); assert.deepEqual(recorded(it.sound), { bpm: 100, from: 0.6, way: 'voice' });
  await post(`file=${file}&bpm=50&way=music`); it = await near(); assert.deepEqual(recorded(it.sound), { bpm: 50, from: 0.6, way: 'music' }); assert.match(it.sound.about, /50 BPM/);
  assert.match((await post('file=real_kick&bpm=50')).error, /no recording/); assert.ok(waveOf(store.read(file)).includes('9')); server.close();
  if (fs.existsSync(path.join(HERE, '.gitignore'))) assert.match(fs.readFileSync(path.join(HERE, '.gitignore'), 'utf8'), /rec_\*/);
});
test('a page gets recordings only when it asks for them', async () => {
  const { server, port } = await serve({ port: 0, data: bench() }), at = `http://127.0.0.1:${port}/api/`, get = async p => (await fetch(at + p)).json();
  const all = await get('sounds'), real = all.find(s => s.file === 'real_kick'), whole = await get('sound/real_kick');
  assert.ok(real.far && real.sound.samples[1].every(t => t.data === '' && t.licence)); assert.ok(whole.samples[1].every(t => t.data.length > 1000)); assert.ok(!all.find(s => s.file === 'thruster').far);
  assert.equal((await fetch(at + 'sound/..%2Fpackage')).status, 400); server.close();
});
test('what is in the repository may be there', () => {
  const files = execFileSync('git', ['ls-files', 'sounds'], { cwd: HERE, encoding: 'utf8' }).trim().split('\n').filter(Boolean), free = /^(CC0|CC-BY-|MIT|own recording)/;
  for (const f of files) { const s = JSON.parse(fs.readFileSync(path.join(HERE, f), 'utf8')); for (const x of [s, ...(s.stack ?? []).map(o => o.sound)]) for (const t of Object.values(x.samples ?? {}).flat()) assert.match(t.licence, free, `${f}: ${t.from}`); }
});
test('it finds its way to a reference', async () => {
  const goal = render(core, tone({ '1.pitch': 900, '1.bend': -30, '1.bend_time': 0.3, '1.decay': 0.9, '1.shape': 2 }));
  const r = await match(core, tone({ '1.shape': 1.5 }), goal, { seconds: 8 });
  assert.ok(r.after > r.before + 25 && r.after > 70, JSON.stringify(r));
});
test('WAV files there and back', () => {
  const a = { rate: 44100, left: Float32Array.of(0, 0.5, -0.5), right: Float32Array.of(0.25, 0, -1) }, b = fromWav(toWav(a));
  assert.equal(b.rate, 44100); a.right.forEach((v, i) => assert.ok(Math.abs(v - b.right[i]) < 1e-4));
});
test('undo, and whose file it is', () => {
  const b = new Bench(core, tone(), 'one');
  b.knobs({ '1.pitch': 500 }, 'You'); b.knobs({ '1.pitch': 600 }, 'You');
  assert.equal(b.past.length, 1, 'one twist is one step');
  assert.throws(() => b.knobs({ '1.pitch': 1e9 }, 'You'), /not between/); assert.equal(b.sound.knobs['1.pitch'], 600);
  b.open(tone({ '1.pitch': 100 }), 'two', 'You'); b.undo('You');
  assert.equal(b.file, 'one'); assert.ok(b.state().changed);
  b.redo('You'); assert.equal(b.file, 'two'); assert.ok(!b.state().changed);
});
test('renamed inputs keep their routes', () => {
  const b = new Bench(core, { ...tone(), inputs: [{ name: 'power', at: 0 }], routes: [{ from: 'power', to: '1.pitch', by: 0.5 }] });
  b.inputs([{ name: 'throttle', at: 0 }], 'You'); assert.equal(b.sound.routes[0].from, 'throttle');
  b.inputs([], 'You'); assert.equal(b.sound.routes, undefined);
});
test('sounds lie on top of one another', () => {
  const s = new Store(), b = new Bench(core, s.read('laser_rifle'), 'laser_rifle'), quiet = render(core, b.sound);
  b.stack(piled('thruster', s.read('thruster'), { level: -3, delay: 0.1 }), 'You');
  assert.deepEqual(b.sound.inputs.map(i => i.name), s.read('thruster').inputs.map(i => i.name), 'the game reaches it');
  assert.deepEqual(JSON.parse(dress(b.sound)), b.sound, 'written as it is read');
  assert.notDeepEqual(render(core, b.sound).left.slice(0, 48000), quiet.left.slice(0, 48000));
  const two = piled('x', b.sound, { level: -2 }); assert.equal(two.length, 2); assert.equal(two[1].level, -5); assert.equal(two[0].sound.stack, undefined);
  assert.throws(() => b.stack([1, 2, 3, 4, 5, 6, 7, 8, 9].flatMap(n => piled('y', { ...tone(), name: `y${n}` })), 'You'), /at most 8/);
  b.undo('You'); assert.equal(b.sound.stack, undefined);
});
test('what comes again is kept, and heard again and again', () => {
  const s = new Store(), b = new Bench(core, { name: 'bed', knobs: { loops: 'yes', '1.kind': 'noise', '1.level': -60, '1.sustain': 1 } }), loud = () => { const { left, right } = render(core, b.sound, { held: 9 }), w = []; for (let i = 0; i < left.length; i += 4800) w.push(left.slice(i, i + 4800).reduce((m, v, j) => Math.max(m, Math.abs(v), Math.abs(right[i + j])), 0)); return w; };
  b.stack(piled('confirm', s.read('confirm'), { every: 1.5, loose: 0.5, roam: 1 }), 'You');
  const [o] = JSON.parse(dress(b.sound)).stack; assert.deepEqual([o.every, o.loose, o.roam], [1.5, 0.5, 1]);
  const w = loud(); assert.ok(w.filter((v, i) => v > 0.02 && !(w[i - 1] > 0.02)).length >= 3);
  // What waits for an input: the input is made, its name goes along, and without it all is silent.
  b.stack(piled('confirm', s.read('confirm'), { when: 'boost' }), 'You'); assert.ok(b.sound.inputs.some(i => i.name === 'boost')); assert.equal(JSON.parse(dress(b.sound)).stack[0].when, 'boost');
  b.inputs(b.sound.inputs.map(i => i.name === 'boost' ? { ...i, name: 'dash' } : i), 'You'); assert.equal(b.sound.stack[0].when, 'dash');
  b.inputs(b.sound.inputs.filter(i => i.name !== 'dash'), 'You'); assert.equal(b.sound.stack[0].when, undefined); assert.equal(b.sound.stack[0].off, true);
});
test('old circuits: notes slide, voices wander, and a hard stroke is brighter', () => {
  // Hertz, counted over a stretch.
  const hz = x => { let n = 0, first = 0, last = 0; for (let i = 1; i < x.length; i++) if (x[i - 1] < 0 && x[i] >= 0) { if (!n++) first = i; last = i; } return (n - 1) / (last - first) * 48000; };
  const sine = { name: 's', knobs: { loops: 'yes', '1.kind': 'tone', '1.shape': 0, '1.pitch': 400, '1.sustain': 1 } }, desk = new Desk(core, 48000, 3);
  const take = n => { const x = new Float32Array(n); for (let i = 0; i < n; i += 480) x.set(desk.render(480)[0], i); return x; };
  const second = glide => { desk.load({ ...sine, knobs: { ...sine.knobs, glide } }); desk.start(0, 1); take(4800); desk.start(12, 1); take(960); const soon = hz(take(960)); take(24000); const then = hz(take(4800)); desk.cut(); return [soon, then]; };
  const [a, b] = second(0), [c, d] = second(0.3);
  assert.ok(Math.abs(b - 800) < 5 && Math.abs(d - 800) < 5); assert.ok(a > 700 && c < 700 && c > 400, `${a} ${c}`);
  const spots = drift => { desk.load({ ...sine, knobs: { ...sine.knobs, '1.drift': drift } }); desk.start(0, 1); take(4800); const at = []; for (let i = 0; i < 12; i++) { at.push(hz(take(9600))); } desk.cut(); return Math.max(...at) - Math.min(...at); };
  assert.ok(spots(0) < 0.2); assert.ok(spots(30) > 1 && spots(30) < 30);
  const saw = { name: 't', knobs: { hold: 0.5, '1.kind': 'tone', '1.pitch': 110, '1.sustain': 1, '1.filter': 'low', '1.cutoff': 300 }, routes: [{ from: 'touch', to: '1.cutoff', by: 0.4 }] };
  const bright = loud => { desk.load(saw); desk.start(0, loud); take(4800); const x = take(4800); let up = 0, all = 0; for (let i = 1; i < x.length; i++) { up += (x[i] - x[i - 1]) ** 2; all += x[i] ** 2; } desk.cut(); return up / all; };
  assert.ok(bright(1) > 2 * bright(0.2)); desk.close();
});
test('a song goes round, is changed while it plays, and is kept', () => {
  const hum = { name: 'hum', knobs: { loops: 'yes', '1.kind': 'tone', '1.sustain': 1, '1.release': 0.02 } }, tick = { name: 'tick', knobs: { '1.kind': 'tone', '1.pitch': 900, '1.decay': 0.03 } }, sounds = { hum, tick };
  const loud = p => p.left.reduce((m, v) => Math.max(m, Math.abs(v)), 0), song = { name: 'Two', bpm: 120, bars: 4, tracks: [{ sound: 'tick', notes: [[0, 0, 1], [16, 0, 1, 1, { hold: 0.1 }]] }, { sound: 'hum', notes: [] }] }, band = new Band(core);
  band.load(song, sounds); band.round(0, 4); band.seek(0);
  // Half a second a round: a tick at the beginning of each, silence between.
  for (let i = 0; i < 4; i++) { assert.ok(loud(band.render(4800)) > 0.1); band.render(9600); assert.ok(loud(band.render(9600)) < 0.01); }
  assert.ok(band.pos <= 24000);
  // A long note, begun from its middle; and gone while it sounds, it does not hum on.
  const long = { ...song, tracks: [song.tracks[0], { sound: 'hum', notes: [[8, 0, 1, 40]] }] };
  band.round(null); band.load(long, sounds); band.seek(20); band.render(9600); assert.ok(loud(band.render(4800)) > 0.1);
  band.load(song, sounds); band.render(9600); assert.ok(loud(band.render(4800)) < 0.001);
  band.load(long, sounds); band.seek(20); band.quiet = new Set([1]); band.render(9600); assert.ok(loud(band.render(4800)) < 0.001); band.close();
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'bench-')), st = new Store(dir); made.push(dir); st.write('hum', hum); st.write('tick', tick); st.writeSong('two', { ...long, tracks: [{ ...long.tracks[0], notes: [[16, 0, 1, 1, { hold: 0.1 }], [0, 0, 1, 1, {}]] }, long.tracks[1]] });
  const [{ file, song: kept }] = st.songs(); assert.equal(file, 'two'); assert.deepEqual(kept.tracks[0].notes, [[0, 0, 1], [16, 0, 1, 1, { hold: 0.1 }]]);
  assert.throws(() => st.writeSong('bad', { ...song, bpm: 1 }), /bpm/); assert.throws(() => st.writeSong('../x', song), /no name/); fs.rmSync(dir, { recursive: true });
});
test('a note that begins where the last one ends is heard, whatever the sum of the steps comes to', () => {
  const hum = { name: 'hum', knobs: { loops: 'yes', '1.kind': 'tone', '1.sustain': 1, '1.release': 0.02 } }, off = 0.156666666;
  const notes = Array.from({ length: 24 }, (_, b) => [b * 16 + 16 - off, 0, 0.5, 16 + (b % 3 ? 0 : 3e-10)]), b = new Band(core); b.load({ name: 'n', bpm: 94, bars: 24, tracks: [{ sound: 'hum', notes }] }, { hum }); b.seek(0); b.render(122560);
  for (let i = 1; i < 24; i++) assert.ok(b.render(122560).left.reduce((e, v) => e + v * v, 0) / 122560 > 0.001, `bar ${i}`);
  b.close();
});
test('moods let tracks come and go, in time and without a jump', () => {
  const hum = hz => ({ name: 'hum', knobs: { loops: 'yes', '1.kind': 'tone', '1.pitch': hz, '1.sustain': 1, '1.release': 0.02 } }), sounds = { low: hum(200), high: hum(900) }, note = [[0, 0, 0.5, 128]];
  const song = { name: 'm', bpm: 120, bars: 8, round: true, moods: [{ name: 'danger', at: 0, rise: 1 }], tracks: [{ sound: 'low', moods: { danger: [1, 0.5] }, notes: note }, { sound: 'high', moods: { danger: [0.5, 1] }, notes: note }] };
  const top = p => p.left.reduce((m, v) => Math.max(m, Math.abs(v)), 0), band = new Band(core); band.load(song, sounds); band.seek(0);
  let p = band.render(24000); assert.ok(p.peaks[0] > 0.05 && p.peaks[1] === 0);
  assert.equal(band.mood('joy', 1), false); assert.ok(band.mood('danger', 1)); p = band.render(24000); assert.ok(p.peaks[1] < 0.01, 'not yet'); band.render(28800);
  p = band.render(24000); assert.ok(p.peaks[0] < 1e-6 && p.peaks[1] > 0.05); assert.ok(top(p) > 0.05);
  // Kept while the song is changed, and from the start where it was not begun.
  band.load({ ...song, bpm: 121 }, sounds); p = band.render(4800); assert.ok(p.peaks[1] > 0.05); band.close();
  // A kick that is not heard makes nobody give way.
  const pump = at => { const b = new Band(core); b.load({ ...song, moods: [{ name: 'danger', at }], tracks: [{ sound: 'high', level: -60, ducks: { long: 0.5, by: 1 }, moods: { danger: [0, 1] }, notes: [[4, 0, 1, 1]] }, { sound: 'low', under: 1, notes: note }] }, sounds); b.seek(0); b.render(24960); const v = b.render(960).peaks[1]; b.close(); return v; };
  assert.ok(pump(1) < 0.2 * pump(0));
  assert.deepEqual(neatSong(song).tracks[0].moods, { danger: [1, 0.5] }); assert.equal(neatSong(song).round, true);
  for (const [bad, what] of [[{ moods: [{ name: 'a' }, { name: 'a' }] }, /name of its own/], [{ moods: [] }, /follows the mood/], [{ moods: [{ name: 'danger', at: 2 }] }, /moods/]]) assert.match(faults({ ...song, ...bad }, sounds), what);
  const h = heard(core, song, sounds, { story: [[4, { danger: 1 }]] }).parts; assert.equal(h.length, 2); assert.match(h[0].tracks, /^low [^,]*$/); assert.match(h[1].tracks, /high/);
});
test('the polish lifts the lows and the highs of a whole song, and nothing else', () => {
  const at = (hz, polish) => { const all = [...perform(core, { name: 'p', bpm: 120, bars: 2, push: 0.2, polish, tracks: [{ sound: 'x', notes: [[0, 0, 0.3]] }] }, { x: tone({ '1.pitch': hz, '1.sustain': 1, hold: 2 }) })]; let e = 0; for (const p of all) for (const v of p.left) e += v * v; return 10 * Math.log10(e); };
  for (const [hz, low, high] of [[45, 6, 0], [10000, 0, 6]]) { assert.ok(Math.abs(at(hz, [low, high]) - at(hz) - 5.4) < 1, String(hz)); assert.ok(Math.abs(at(hz, [high, low]) - at(hz)) < 0.7, String(hz)); }
  assert.ok(Math.abs(at(700, [6, 6]) - at(700)) < 1.5); assert.throws(() => at(700, [40, 0]), /polish/);
});
test('songs play from the sounds that are here', () => {
  const st = new Store(), all = st.songs().filter(s => !s.file.startsWith('private_')); assert.ok(all.length);
  for (const { song } of all) {
    const sounds = Object.fromEntries(song.tracks.map(t => [t.sound, st.read(t.sound)])), short = { ...song, bars: 6 }; let many = 0, top = 0;
    for (const p of perform(core, short, sounds)) { many += p.left.length; for (const v of p.left) top = Math.max(top, Math.abs(v)); }
    assert.equal(many, Math.round(6 * 16 * 15 / song.bpm * 48000)); assert.ok(top > 0.1 && top <= 0.93);
  }
  assert.throws(() => [...perform(core, all[0].song, {})], /there is no sound/);
});
test('what is invented by chance can be heard, whatever comes up', () => {
  let seed = 5; const roll = () => (seed = seed * 48271 % 2147483647) / 2147483647;
  for (const kind of Object.keys(LUCK)) for (let n = 0; n < 12; n++) {
    const s = invent(core, kind, roll); core.check(s);
    const a = render(core, s, { held: 1.5, longest: 3 }), top = a.left.reduce((m, v, i) => Math.max(m, Math.abs(v), Math.abs(a.right[i])), 0);
    assert.ok(top > 0.05 && top <= 1, `${kind} ${s.name}: ${top}`);
  }
  assert.throws(() => invent(core, 'x'), /no such kind/);
});
test('files are written as they are read', () => { for (const { sound } of new Store().all()) assert.deepEqual(JSON.parse(dress(sound)), sound); });

test('page and agents share one bench, and no other site gets in', async t => {
  const s = await serve({ port: 0, data: bench() }), at = `http://127.0.0.1:${s.port}`;
  t.after(() => { s.server.close(); s.server.closeAllConnections(); });
  let id = 0;
  const call = async (name, args = {}) => (await (await fetch(at + '/mcp', { method: 'POST', body: JSON.stringify({ jsonrpc: '2.0', id: ++id, method: 'tools/call', params: { name, arguments: args } }) })).json()).result;
  await call('open_sound', { file: 'laser_rifle' });
  await fetch(at + '/api/do', { method: 'POST', body: JSON.stringify({ act: 'knobs', knobs: { '1.pitch': 5000 } }) });
  assert.match((await call('look_at_bench')).content[0].text, /You: 1.pitch 5000 Hz/);
  assert.equal((await call('listen')).content[1].type, 'image');
  assert.ok((await call('save_sound', { file: '../../x' })).isError);
  assert.ok((await call('save_sound', { file: 'thruster' })).isError, 'another sound is not written over');
  assert.ok(!(await call('save_sound', { file: 'zap' })).isError); assert.ok(s.store.has('zap'));
  assert.ok(!(await call('stack_sounds', { sounds: [{ file: 'hull_clang', level: -4, delay: 0.1 }] })).isError);
  assert.match((await call('look_at_bench')).content[0].text, /hull_clang/);
  const wav = path.join(bench(), 'Real Thing.wav');
  fs.writeFileSync(wav, toWav(render(core, s.store.read('hull_clang'))));
  await call('add_reference', { path: wav });
  await call('new_sound', { name: 'Clang', knobs: { '1.kind': 'struck', '1.pitch': 200 } });
  assert.match((await call('compare_with_reference', { reference: 'real_thing' })).content[0].text, /score/);
  const tuned = await call('tune_to_reference', { reference: 'real_thing', seconds: 3 }); assert.ok(!tuned.isError, JSON.stringify(tuned));
  assert.ok(!(await call('shape_from_reference', { reference: 'real_thing', layer: 2 })).isError);
  assert.equal((await fetch(at + '/api/do', { method: 'POST', body: '{"act":"undo"}', headers: { origin: 'http://evil.example' } })).status, 403);
  const asks = (url, headers) => new Promise((yes, no) => http.get(at + url, { headers }, r => { r.resume(); yes(r.statusCode); }).on('error', no));
  for (const site of ['cross-site', 'same-site']) for (const url of ['/api/wav', '/sounds.json', '/api/events']) assert.equal(await asks(url, { 'sec-fetch-site': site, 'sec-fetch-mode': 'no-cors' }), 403, `${site} ${url}`);
  assert.equal(await asks('/api/wav', { 'sec-fetch-site': 'cross-site', 'sec-fetch-mode': 'navigate', 'sec-fetch-dest': 'document' }), 403);
  assert.equal(await asks('/', { 'sec-fetch-site': 'cross-site', 'sec-fetch-mode': 'navigate', 'sec-fetch-dest': 'document' }), 200, 'a link to the page works');
  assert.equal(await asks('/api/wav', { 'sec-fetch-site': 'same-origin' }), 200);
  assert.equal((await fetch(at + '/%2e%2e%2fserver.js')).status, 404);
});
test('open to the network, it reads no file but references', async t => {
  const data = bench(), refs = path.join(data, 'references'), secret = path.join(data, 'secret.wav');
  const wav = toWav(render(core, new Store().read('laser_rifle'), {}));
  const s = await serve({ port: 0, listen: '0.0.0.0', data }), at = `http://127.0.0.1:${s.port}/mcp`;
  t.after(() => { s.server.close(); s.server.closeAllConnections(); });
  const add = async file => (await (await fetch(at, { method: 'POST', body: JSON.stringify({ jsonrpc: '2.0', id: 1, method: 'tools/call', params: { name: 'add_reference', arguments: { path: file } } }) })).json()).result;
  assert.ok((await add(secret)).isError, 'no references folder at all');
  fs.mkdirSync(refs, { recursive: true });
  fs.writeFileSync(secret, wav); fs.writeFileSync(path.join(refs, 'mine.wav'), wav); fs.symlinkSync(secret, path.join(refs, 'link.wav'));
  for (const file of [secret, '../secret.wav', path.join(refs, '..', 'secret.wav'), path.join(refs, 'link.wav'), '/etc/hostname', '/not/there']) {
    const r = await add(file);
    assert.ok(r.isError && /only reads files/.test(r.content[0].text), file);
  }
  assert.ok(!(await add('mine.wav')).isError);
});

test('over stdin and stdout, with nobody at the bench yet', async () => {
  const p = spawn('node', [path.join(HERE, 'mcp.js')], { env: { ...process.env, SOUND_BENCH_PORT: '18811' }, stdio: ['pipe', 'pipe', 'ignore'] });
  p.stdin.end(['{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18"}}', '{"jsonrpc":"2.0","method":"notifications/initialized"}', '{"jsonrpc":"2.0","id":2,"method":"tools/list"}'].join('\n') + '\n');
  let s = ''; for await (const d of p.stdout) s += d;
  const [a, b] = s.trim().split('\n').map(JSON.parse);
  assert.equal(a.result.serverInfo.name, 'sound-bench'); assert.ok(b.result.tools.length > 20);
});
