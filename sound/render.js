#!/usr/bin/env node
// node render.js footsteps 10 out.wav surface=2 pace=90 [seed=1 space=forest]
const fs = require('fs'), { SoundEngine, SOUNDS, PROPS, wav } = require('./engine.js');
const [, , id, sec = 10, out = id + '.wav', ...rest] = process.argv;
const prop = PROPS[(id || '').replace('prop:', '')] && id.startsWith('prop:') && id.slice(5);
if (!SOUNDS[id] && !prop) { console.error('Usage: node render.js <sound> [seconds] [file] [param=value ...]\nSounds: ' + Object.keys(SOUNDS).join(', ') + '\nProps (as prop:name): ' + Object.keys(PROPS).join(', ')); process.exit(1); }
(async () => {
await require('./engine.js').loadModels(require('./models.js'));
const o = Object.fromEntries(rest.map(x => x.split('='))), e = new SoundEngine({ sampleRate: 44100, seed: +(o.seed || Date.now() % 1e6) });
if (o.space) e.setSpace(o.space); if (prop) { e.air = 0; e.prop(prop, +(o.force || .6)); } else e.set(id, { on: true, ...o });
const n = Math.round(sec * 44100), L = new Float32Array(n), R = new Float32Array(n), t = Date.now(); e.render(L, R);
let pk = 0, sq = 0, bad = 0; for (let i = 0; i < n; i++) { const a = Math.max(Math.abs(L[i]), Math.abs(R[i])); if (!(a <= 1)) bad++; pk = Math.max(pk, a); sq += L[i] ** 2; }
fs.writeFileSync(out, Buffer.from(wav(L, R, 44100)));
console.log(`${id}: ${sec}s in ${Date.now() - t}ms, peak ${pk.toFixed(2)}, rms ${(20 * Math.log10(Math.sqrt(sq / n))).toFixed(1)} dB, bad ${bad}`);
})();
