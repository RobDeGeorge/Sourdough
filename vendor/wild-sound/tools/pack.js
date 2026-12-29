#!/usr/bin/env node
// As the engine's own tools/pack_rust.js, for the sets it has not packed: node tools/pack.js <folder of the engine>
const fs = require('fs'), zlib = require('zlib'), path = require('path'), NB = 40, OUT = path.join(__dirname, '../packs/');
const PACKS = { falls: ['falls', 'downpour', 'stream'], sea: ['sea', 'wave'] };
const u = zlib.gunzipSync(Buffer.from(require(path.resolve(process.argv[2], 'models.js')), 'base64')), hl = u.readUInt32LE(0), head = JSON.parse(u.subarray(4, 4 + hl).toString()), D = u.subarray(4 + hl);
const num = (f, n) => x => { const b = Buffer.alloc(n); b[f](x); return b; }, u8 = num('writeUInt8', 1), u16 = num('writeUInt16LE', 2), u32 = num('writeUInt32LE', 4), f64 = num('writeDoubleLE', 8);
for (const p in PACKS) {
  const out = [Buffer.from('NSPK'), u32(1), u16(PACKS[p].length)];
  for (const id of PACKS[p]) {
    out.push(u8(id.length), Buffer.from(id), u16(head[id].length));
    for (let [n, o, g, split, T, F, hop, modes, cut, es] of head[id]) {
      const none = o < 0; if (none) o = -o - 1; const every = none ? 0 : es || 1;
      const len = (none ? 0 : Math.ceil(n / every) * NB) + T.reduce((a, t) => a + 3 * t[1], 0) + F.reduce((a, k) => a + k, 0);
      out.push(u32(n), f64(g), f64(split || 0), f64(hop), u8(every), u16(T.length), ...T.flatMap(([s, m, ph]) => [u32(s), u32(m), f64(ph)]), u8(F.length), ...F.map(u32), u16((modes || []).length), ...(modes || []).flat().map(f64), u16((cut || []).length), ...(cut || []).flatMap(c => [f64(c[0]), f64(c[1])]), u32(len), D.subarray(o, o + len));
    }
  }
  const z = zlib.gzipSync(Buffer.concat(out), { level: 9 }); fs.writeFileSync(OUT + p + '.nspk', z); console.log(p, (z.length / 1e6).toFixed(2), 'MB');
}
