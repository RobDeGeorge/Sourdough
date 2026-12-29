#!/usr/bin/env node
// Splits models.js into one small pack per sound for the Rust crate: node tools/pack_rust.js
// Layout (little endian, gzipped): "NSPK" u32 version, u16 sets, then per set: u8 name length, name, u16 models, models.
const fs = require('fs'), zlib = require('zlib'), path = require('path'), NB = 40, OUT = path.join(__dirname, '../rust/packs/');
const PACKS = { rain: ['rain', 'downpour', 'roof', 'puddle'], wind: ['wind', 'howl', 'rain'], fire: ['hearth', 'fire', 'pop'], sea: ['sea', 'stream', 'wave'], stream: ['stream', 'downpour'], falls: ['falls', 'downpour', 'stream'], birds: ['robin', 'robin2', 'song', 'song2', 'thrush', 'wren', 'white', 'chick', 'gros'], owl: ['owl'], crickets: ['cricket', 'cricket6'], gull: ['gull'], things: ['knock', 'plank', 'sconc', 'stone', 'pot', 'gear', 'door', 'hinge', 'creak'], footsteps: ['shoe', 'plank', 'creak', 'sconc', 'stone', 'gravel', 'snow', 'leaves', 'sand', 'cloth', 'gear', 'splash', 'wade', 'mud', 'suck', 'stomp'] };
const u = zlib.gunzipSync(Buffer.from(require('../models.js'), 'base64')), hl = u.readUInt32LE(0), head = JSON.parse(u.subarray(4, 4 + hl).toString()), D = u.subarray(4 + hl);
const num = (f, n) => { const b = Buffer.alloc(n); return x => { b[f](x); return Buffer.from(b); }; }, u8 = num('writeUInt8', 1), u16 = num('writeUInt16LE', 2), u32 = num('writeUInt32LE', 4), f64 = num('writeDoubleLE', 8);
for (const p in PACKS) {
  const v = PACKS[p].some(id => head[id].some(m => (m[8] || []).some(c => c.length > 2))) ? 2 : 1; // 2: every cut also says what kind of note it is
  const out = [Buffer.from('NSPK'), u32(v), u16(PACKS[p].length)];
  for (const id of PACKS[p]) {
    out.push(u8(id.length), Buffer.from(id), u16(head[id].length));
    for (let [n, o, g, split, T, F, hop, modes, cut, es] of head[id]) {
      const none = o < 0; if (none) o = -o - 1; const every = none ? 0 : es || 1;
      const len = (none ? 0 : Math.ceil(n / every) * NB) + T.reduce((a, t) => a + 3 * t[1], 0) + F.reduce((a, k) => a + k, 0);
      out.push(u32(n), f64(g), f64(split || 0), f64(hop), u8(every), u16(T.length), ...T.flatMap(([s, m, ph]) => [u32(s), u32(m), f64(ph)]), u8(F.length), ...F.map(u32), u16((modes || []).length), ...(modes || []).flat().map(f64), u16((cut || []).length), ...(cut || []).flatMap(c => [f64(c[0]), f64(c[1]), ...(v > 1 ? [f64(c[2])] : [])]), u32(len), D.subarray(o, o + len));
    }
  }
  const z = zlib.gzipSync(Buffer.concat(out), { level: 9 }); fs.writeFileSync(OUT + p + '.nspk', z); console.log(p.padEnd(10), (z.length / 1e6).toFixed(2), 'MB');
}
