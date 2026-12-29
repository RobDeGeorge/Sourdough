#!/usr/bin/env node
// Reference output of engine.js for the Rust tests: every 61st sample of each case. node tools/golden_rust.js
const fs = require('fs'), path = require('path'), E = require('../engine.js'), OUT = path.join(__dirname, '../rust/tests/golden/'), EVERY = 61;
const C = [['rain', 44100, 10, {}], ['rain', 48000, 10, { intensity: .9, drips: .6 }], ['rain', 44100, 8, { surface: 1 }], ['rain', 44100, 8, { surface: 2, intensity: .2 }], ['wind', 44100, 12, {}], ['wind', 48000, 12, { strength: 1, gusts: 1, whistle: .8, leaves: .9 }], ['fire', 44100, 10, {}], ['fire', 48000, 10, { size: 1, crackle: 1 }]];
for (let s = 0; s < 6; s++) for (const shoes of [0, 1]) C.push(['footsteps', shoes ? 44100 : 48000, 6, { surface: s, shoes, pace: shoes ? 104 : 165, weight: shoes ? .6 : .9, gear: shoes ? .1 : .9 }]);
C.push(['waves', 44100, 14, { gulls: 0 }], ['waves', 48000, 14, { gulls: 0, size: 1, period: 4, foam: 1 }], ['stream', 44100, 10, {}], ['stream', 48000, 10, { flow: 1, depth: 1 }], ['falls', 44100, 12, {}], ['falls', 48000, 12, { flow: 1, height: 1 }]);
C.push(['birds', 44100, 30, {}], ['birds', 48000, 30, { count: 10, activity: 1 }], ['owl', 44100, 14, {}], ['owl', 48000, 14, { every: 2, species: 1 }], ['crickets', 44100, 8, {}], ['crickets', 48000, 8, { count: 20, temp: 32 }]);
(async () => {
  await E.loadModels(require('../models.js')); const list = [];
  const save = (name, L, R) => { const n = Math.floor((L.length - 1) / EVERY) + 1, b = Buffer.alloc(n * 8); for (let i = 0; i < n; i++) { b.writeFloatLE(L[i * EVERY], i * 8); b.writeFloatLE(R[i * EVERY], i * 8 + 4); } fs.writeFileSync(OUT + name + '.f32', b); };
  C.forEach(([id, sr, sec, o], c) => {
    const e = new E.SoundEngine({ sampleRate: sr, seed: 1 }); e.set(id, o); const s = e.src[id]; s.seed = 1000 + c; e.wake(s); const N = Math.floor(sec * sr / 128) * 128, L = new Float32Array(N), R = new Float32Array(N);
    for (let i = 0; i < N; i += 128) { s.voice.hush = 0; s.voice.process(L.subarray(i, i + 128), R.subarray(i, i + 128), 128, s.params); }
    const name = String(c).padStart(2, '0') + '-' + id; save(name, L, R); list.push([name, sr, N / 128, 1000 + c, ...Object.values(s.params)].join(' '));
  });
  for (const [i, k] of Object.keys(E.SPACES).entries()) { // echoes: a second of noise into each space, then silence
    const e = new E.SoundEngine({ sampleRate: 44100, seed: 1 }), r = new E.Rng(5), N = 128 * 1000, L = new Float32Array(N), R = new Float32Array(N), I = new Float32Array(128); e.setSpace(k);
    for (let i = 0; i < N; i += 128) { for (let j = 0; j < 128; j++) I[j] = i < 44032 ? r.bi() * .3 : 0; e.reverb.render(I, L.subarray(i, i + 128), R.subarray(i, i + 128), 128); } save('space' + i, L, R);
  }
  fs.writeFileSync(OUT + 'cases.txt', list.join('\n') + '\n'); console.log(list.join('\n'));
})();
