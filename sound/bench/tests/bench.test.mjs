import { KINDS as LUCK, invent } from '../web/random.js';
import { perform } from '../web/song.js';
import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import fs from 'node:fs';
import http from 'node:http';
import os from 'node:os';
import path from 'node:path';
import test from 'node:test';
import { Bench, piled } from '../web/bench.js';
import { render } from '../web/engine.js';
import { match } from '../web/match.js';
import { compare, level, measure, printOf } from '../web/measure.js';
import { fromWav, toWav } from '../web/wav.js';
import { HERE, Store, core, dress } from '../store.js';
import { serve } from '../server.js';

const tone = (o = {}) => ({ name: 'x', knobs: { '1.kind': 'tone', '1.shape': 0, '1.pitch': 440, ...o } });
const bench = () => { const data = fs.mkdtempSync(path.join(os.tmpdir(), 'bench-')); fs.cpSync(path.join(HERE, 'sounds'), path.join(data, 'sounds'), { recursive: true }); return data; };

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
});
test('songs play from the sounds that are here', () => {
  const st = new Store(), all = st.songs(); assert.ok(all.length);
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
