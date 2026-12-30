// A picture of a sound for somebody who cannot hear it: time from left to right, low notes at the foot, loud is bright.
import { deflateSync, crc32 as zcrc } from 'node:zlib';

const LETTERS = { 0: 'edbb7', 1: '26227', 2: 'e1f8f', 3: 'e161e', 4: '99f11', 5: 'f8e1e', 6: '78e96', 7: 'f1244', 8: '69696', 9: '69716', k: '89ac9', '.': '00004', s: '07c3e', A: '69f99', B: 'e9e9e' };
const crc = b => { if (zcrc) return zcrc(b); let c = ~0; for (const v of b) { c ^= v; for (let i = 0; i < 8; i++) c = c >>> 1 ^ (c & 1 ? 0xedb88320 : 0); } return ~c >>> 0; };
const HEAT = [[23, 17, 14], [54, 43, 48], [38, 92, 98], [63, 180, 180], [207, 138, 58], [255, 240, 214]];

/** One picture under the other, of `measure(...)`s. The strip below each is how loud it is. */
export function drawing(measures) {
  const w = 720, tall = 200, foot = 44, side = 34, long = Math.max(...measures.map(m => m.picture.frames * m.picture.hop)), h = measures.length * (tall + foot);
  const px = Buffer.alloc(w * h * 3, 20);
  const dot = (x, y, c) => { if (x >= 0 && x < w && y >= 0 && y < h) { const at = (Math.round(y) * w + Math.round(x)) * 3; px[at] = c[0]; px[at + 1] = c[1]; px[at + 2] = c[2]; } };
  const write = (s, x, y) => [...s].forEach((l, i) => [...(LETTERS[l] ?? '00000')].forEach((r, j) => { for (let b = 0; b < 4; b++) if (parseInt(r, 16) >> (3 - b) & 1) dot(x + i * 5 + b, y + j, [239, 227, 203]); }));
  measures.forEach((m, n) => {
    const { picture: p, env } = m, top = n * (tall + foot);
    let loud = -120;
    for (const v of p.levels) loud = Math.max(loud, v);
    for (let x = side; x < w; x++) {
      const f = Math.floor((x - side) / (w - side) * long / p.hop);
      for (let y = 0; y < tall; y++) {
        const v = f < p.frames ? Math.max(0, Math.min(0.999, (p.levels[f * p.strips + Math.floor((1 - (y + 0.5) / tall) * p.strips)] - loud + 70) / 70)) : 0;
        const at = v * (HEAT.length - 1), i = Math.floor(at);
        dot(x, top + y, HEAT[i].map((c, k) => Math.round(c + (HEAT[i + 1][k] - c) * (at - i))));
      }
      const e = (env[Math.floor((x - side) / (w - side) * long / 0.005)] ?? 0) / Math.max(...env, 1e-9);
      for (let y = 0; y < e * 26; y++) dot(x, top + tall + 28 - y, [207, 138, 58]);
    }
    for (const [hz, s] of [[100, '100'], [300, '300'], [1000, '1k'], [3000, '3k'], [10000, '10k']]) {
      const y = top + tall * (1 - Math.log(hz / p.low) / Math.log(p.high / p.low));
      write(s, 4, Math.round(y) - 2);
      for (let x = side - 5; x < side; x++) dot(x, y, [239, 227, 203]);
    }
    const every = [0.05, 0.1, 0.25, 0.5, 1, 2, 5].find(e => long / e < 9) ?? 10;
    for (let t = 0; t < long; t += every) { const x = side + t / long * (w - side); write(`${+t.toFixed(2)}s`, Math.round(x) + 2, top + tall + 34); for (let y = 0; y < 5; y++) dot(x, top + tall + 30 + y, [239, 227, 203]); }
    write('AB'[n] ?? '', 4, top + tall + 14);
  });
  const rows = Buffer.alloc(h * (w * 3 + 1));
  for (let y = 0; y < h; y++) px.copy(rows, y * (w * 3 + 1) + 1, y * w * 3, (y + 1) * w * 3);
  const part = (name, data) => { const b = Buffer.concat([Buffer.from(name), data]), n = Buffer.alloc(4), c = Buffer.alloc(4); n.writeUInt32BE(data.length); c.writeUInt32BE(crc(b)); return Buffer.concat([n, b, c]); };
  const head = Buffer.alloc(13); head.writeUInt32BE(w); head.writeUInt32BE(h, 4); head.set([8, 2, 0, 0, 0], 8);
  return Buffer.concat([Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]), part('IHDR', head), part('IDAT', deflateSync(rows)), part('IEND', Buffer.alloc(0))]);
}
